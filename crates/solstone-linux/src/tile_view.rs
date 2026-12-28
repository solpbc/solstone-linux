// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The tile view: one tile at a time, shown in its own sealed window.
//!
//! Opening has four phases. *Accept* reads whether tiles are on and locked
//! (through the tiles client, never a poller of its own) and checks that a
//! sealed window can start here; card and link opens are answered then.
//! *Prepare* fetches the descriptor and opens a journal session. *Window*
//! starts the sealed window, loading; a dashboard open is answered then.
//! *Load* fetches each asset, checks it against its content address and shows
//! the tile, whose reads the relay then carries, one at a time. Every outcome
//! is shown: before the window as a desktop notice (card, link) or the
//! dashboard's answer, and after it in the window itself.
//!
//! The window is a separate process inside a seal (no network, no buses), and
//! talks only to this one over its stdio. Nothing the tile sends reaches the
//! journal except its reads, and nothing the journal asks of the app (a record
//! link) reaches the tile.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use futures_util::future::BoxFuture;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use solstone_i18n::text;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::sync::{mpsc, watch};

use crate::private_link::{LinkOutcome, PrivateLinkCapability, TilesApiOutcome};
use crate::tiles::{Availability, LockRevision, PinItem, PinOrigin, TilesHandle};
use crate::upload::UploadClient;
use crate::windows::Obstacle;
use solstone_window_runtime::{channel::Role, journal::Host};

/// How long the window has to say `sealed`, and then `opened`.
const HELPER_STEP: Duration = Duration::from_secs(8);
/// One asset's own budget. Assets can be megabytes over the relay.
const ASSET_TIMEOUT: Duration = Duration::from_secs(60);
/// All of a tile's assets, together.
const LOAD_DEADLINE: Duration = Duration::from_secs(180);
/// The tiles status read while a tile is open (decision D4).
const STATUS_EVERY: Duration = crate::tiles::POLL_INTERVAL;

const MAX_RESOURCES: usize = 256;
const MAX_ASSET: u64 = 8 * 1024 * 1024;
const MAX_TOTAL: u64 = 32 * 1024 * 1024;
/// Assets kept between opens. Oldest go first.
const CACHE_CAP: u64 = 64 * 1024 * 1024;
const MAX_HELPER_LINE: usize = 192 * 1024;
const CHUNK: usize = 48 * 1024;
const MAX_TILE_JSON: usize = 64 * 1024;
const MAX_RECORD_PATH: usize = 2048;

// ---------------------------------------------------------------------------
// answers

/// Where an open came from. Card and link opens get desktop notices; the
/// dashboard is behind the journal's own lock already.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Card,
    Link,
    Dashboard,
}

/// What an open answers, as the bridge's `tile.result` carries it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Opened,
    Unsupported(Option<&'static str>),
    Unavailable(&'static str),
}

impl Answer {
    #[must_use]
    pub fn json(&self) -> String {
        let value = match self {
            Self::Opened => serde_json::json!({ "status": "opened" }),
            Self::Unsupported(None) => serde_json::json!({ "status": "unsupported" }),
            Self::Unsupported(Some(reason)) => {
                serde_json::json!({ "status": "unsupported", "reason": reason })
            }
            Self::Unavailable(reason) => {
                serde_json::json!({ "status": "unavailable", "reason": reason })
            }
        };
        value.to_string()
    }
}

/// Whether an open's answer means the app took it. A plain `unsupported` leaves a link to
/// the window's invalid-link notice. With `platform_gate` the link is good, and the app
/// has already said that tiles can't open on this computer.
#[must_use]
pub fn answer_is_handled(answer: &str) -> bool {
    let Ok(answer) = serde_json::from_str::<serde_json::Value>(answer) else {
        return false;
    };
    match answer["status"].as_str() {
        Some("unsupported") => answer["reason"] == "platform_gate",
        status => status.is_some(),
    }
}

/// The owner-facing lines the view shows. Each is one catalog string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Notice {
    Offline,
    /// Why, when it is known.
    CantOpenHere(Option<String>),
    Busy,
    Closed,
}

impl Notice {
    fn text(self) -> String {
        match self {
            Self::Offline => text!("linux.tile.notice.offline"),
            Self::CantOpenHere(Some(why)) => return why,
            Self::CantOpenHere(None) => text!("linux.tile.notice.cantopenhere"),
            Self::Busy => text!("linux.tile.notice.busy"),
            Self::Closed => text!("linux.tile.notice.closed"),
        }
        .to_owned()
    }
}

// ---------------------------------------------------------------------------
// the outside world, as the view needs it

pub(crate) type RecordDestination = Box<dyn Fn() -> Option<String> + Send>;

/// The desktop the view acts on: notices and the journal window.
pub(crate) trait Desk: Send + Sync {
    fn notify(&self, notice: Notice);
    /// Open the journal window at a path already checked by this module.
    fn open_journal(&self, path: String);
    /// Resolve only when earlier pairing commands have run.
    fn open_record(&self, destination: RecordDestination);
}

/// Starts the sealed window. The real one runs `solstone-linux-tile`.
pub(crate) trait Launcher: Send + Sync {
    /// Whether a sealed window can start here (the launcher's `--check`).
    fn check(&self) -> BoxFuture<'_, Result<(), Obstacle>>;
    fn spawn(&self) -> io::Result<HelperIo>;
}

/// A started window's channel. Dropping it ends the window.
pub(crate) struct HelperIo {
    pub(crate) input: Pin<Box<dyn AsyncWrite + Send>>,
    pub(crate) output: Pin<Box<dyn AsyncBufRead + Send>>,
    pub(crate) child: Option<HelperProcess>,
}

pub(crate) enum HelperProcess {
    Local(tokio::process::Child),
    Service(Arc<Host>),
}

enum Target {
    Local(u32),
    Service(Arc<Host>),
}

impl HelperProcess {
    fn target(&self) -> Option<Target> {
        match self {
            Self::Local(child) => child.id().map(Target::Local),
            Self::Service(host) => Some(Target::Service(Arc::clone(host))),
        }
    }

    pub(crate) fn stop(&mut self) {
        match self {
            Self::Local(child) => {
                let _ = child.start_kill();
            }
            Self::Service(host) => {
                let _ = host.kill();
            }
        }
    }

    pub(crate) async fn wait(&mut self) -> io::Result<()> {
        match self {
            Self::Local(child) => child.wait().await.map(|_| ()),
            // systemd reaps the service. It is never this process's child.
            Self::Service(_) => Ok(()),
        }
    }
}

impl Drop for HelperProcess {
    fn drop(&mut self) {
        // Also covers late completion of a cancelled blocking transfer.
        if let Self::Service(host) = self {
            let _ = host.kill();
        }
    }
}

pub(crate) struct SystemLauncher;

impl SystemLauncher {
    fn program() -> io::Result<PathBuf> {
        let executable = crate::service::current_executable()?;
        let parent = executable.parent().ok_or(io::ErrorKind::InvalidInput)?;
        Ok(parent.join("solstone-linux-tile"))
    }

    fn build_command(
        program: PathBuf,
        display_env: Vec<(&'static str, String)>,
    ) -> tokio::process::Command {
        let mut command = tokio::process::Command::new(program);
        // Started by the running app, which may predate the desktop's display.
        command
            .envs(display_env)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        command
    }

    fn command() -> io::Result<tokio::process::Command> {
        Ok(Self::build_command(
            Self::program()?,
            crate::desktop_session::display_environment_for_children(),
        ))
    }

    pub(crate) fn spawn_command(mut command: tokio::process::Command) -> io::Result<HelperIo> {
        if let Some(wrapper) =
            crate::windows::service_for(command.as_std(), Role::Tile, HELPER_STEP)?
        {
            let (host, stream) =
                solstone_window_runtime::display::tile(&wrapper, command.as_std())?;
            Self::service_io(host, stream)
        } else {
            let mut child = command.spawn()?;
            let input = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
            let output = child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
            Ok(HelperIo {
                input: Box::pin(input),
                output: Box::pin(BufReader::new(output)),
                child: Some(HelperProcess::Local(child)),
            })
        }
    }

    fn service_io(host: Host, stream: std::os::unix::net::UnixStream) -> io::Result<HelperIo> {
        let child = HelperProcess::Service(Arc::new(host));
        stream.set_nonblocking(true)?;
        let (output, input) = tokio::net::UnixStream::from_std(stream)?.into_split();
        Ok(HelperIo {
            input: Box::pin(input),
            output: Box::pin(BufReader::new(output)),
            child: Some(child),
        })
    }

    pub(crate) async fn command_with_env_async<F>(env: F) -> io::Result<tokio::process::Command>
    where
        F: FnOnce() -> Vec<(&'static str, String)> + Send + 'static,
    {
        let (program, display_env) =
            tokio::task::spawn_blocking(move || Ok::<_, io::Error>((Self::program()?, env())))
                .await
                .map_err(io::Error::other)??;
        Ok(Self::build_command(program, display_env))
    }
}

async fn spawn_launcher(launcher: Arc<dyn Launcher>) -> io::Result<HelperIo> {
    tokio::task::spawn_blocking(move || launcher.spawn())
        .await
        .map_err(io::Error::other)?
}

impl Launcher for SystemLauncher {
    fn check(&self) -> BoxFuture<'_, Result<(), Obstacle>> {
        Box::pin(async {
            tokio::task::spawn_blocking(crate::windows::can_try_tile)
                .await
                .unwrap_or_else(|_| Err(Obstacle::default()))
        })
    }

    fn spawn(&self) -> io::Result<HelperIo> {
        Self::spawn_command(Self::command()?)
    }
}

/// Say it in a desktop notification, for a window that has nowhere to say it.
pub(crate) fn notify(body: String) {
    tokio::spawn(async move {
        if let Err(error) = notify_rust::Notification::new()
            .appname(text!("linux.metadata.name"))
            .summary(text!("linux.metadata.name"))
            .body(&body)
            .show_async()
            .await
        {
            tracing::debug!(%error, "could not show a notice");
        }
    });
}

struct SystemDesk {
    window: crate::window_control::WindowControlHandler,
}

impl Desk for SystemDesk {
    fn notify(&self, notice: Notice) {
        notify(notice.text());
    }

    fn open_record(&self, destination: RecordDestination) {
        let window = self.window.clone();
        tokio::spawn(async move {
            window.open_tile_record(destination).await;
        });
    }

    fn open_journal(&self, path: String) {
        let window = self.window.clone();
        tokio::spawn(async move {
            window.open_journal_at_tile_path(&path).await;
        });
    }
}

// ---------------------------------------------------------------------------
// the handle

/// The view's handle, held by the D-Bus service. The default is a view that
/// can't open anything (tests, and a build without the service).
#[derive(Clone, Default)]
pub struct TileViewHandle {
    inner: Option<Arc<Inner>>,
}

struct Inner {
    tiles: TilesHandle,
    upload: Arc<UploadClient>,
    state_dir: PathBuf,
    launcher: Arc<dyn Launcher>,
    desk: Arc<dyn Desk>,
    generation: AtomicU64,
    /// Moves on every lock or away, so an open accepted across one stops.
    lock_epoch: AtomicU64,
    /// Nobody is at this desktop (screen locked or session not in front).
    away: AtomicBool,
    /// LOCKED_IDLE, except where a test sets its own.
    locked_idle: Mutex<Duration>,
    status_every: Duration,
    slot: Mutex<Option<Slot>>,
}

struct Slot {
    generation: u64,
    tile_id: String,
    control: mpsc::UnboundedSender<Control>,
    /// The tile ended inside its window (a line shows in its place). Opening
    /// it again starts afresh instead of bringing that window forward.
    ended: Arc<AtomicBool>,
    /// The running window, so a close ends it at once, whatever the relay is
    /// waiting on.
    window: Arc<WindowKill>,
    /// The open's answer, once there is one. A second dashboard open of the
    /// same tile waits on it too.
    outcome: Arc<watch::Sender<Option<Answer>>>,
}

/// The window's process id while it is running and not yet reaped, so a kill
/// can never reach a reused pid. `killed` tells a close the daemon made from
/// a window that went on its own.
#[derive(Default)]
struct WindowKill {
    target: Mutex<Option<Target>>,
    killed: AtomicBool,
}

impl WindowKill {
    fn set(&self, target: Option<Target>) {
        *self.target.lock().unwrap_or_else(|p| p.into_inner()) = target;
    }

    fn killed(&self) -> bool {
        self.killed.load(Ordering::SeqCst)
    }

    /// End the window now, whatever the relay is waiting on.
    fn kill(&self) {
        self.killed.store(true, Ordering::SeqCst);
        let guard = self.target.lock().unwrap_or_else(|p| p.into_inner());
        match guard.as_ref() {
            Some(Target::Service(host)) => {
                let _ = host.kill();
            }
            Some(Target::Local(id)) => {
                if let Some(pid) = rustix::process::Pid::from_raw(*id as i32) {
                    let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
                }
            }
            None => {}
        }
    }
}

#[derive(Debug)]
enum Control {
    /// Close the tile and its window.
    Close,
    /// Bring the window forward.
    Present,
}

/// The longest a dashboard open waits for its answer, from the call: Accept,
/// Prepare and the window coming up. Under the journal window's 70 s call
/// timeout for `TileOpen`.
const DASHBOARD_WAIT: Duration = Duration::from_secs(60);

/// Behind the dashboard's lock, a tile with no owner input for this long
/// closes, as the dashboard itself would lock (`timeout_seconds || 60`). The
/// journal window never passes this app the lock's own timeout, so this is
/// the dashboard's fallback.
const LOCKED_IDLE: Duration = Duration::from_secs(60);

impl TileViewHandle {
    #[must_use]
    pub fn new(
        tiles: TilesHandle,
        upload: Arc<UploadClient>,
        state_dir: PathBuf,
        window: crate::window_control::WindowControlHandler,
    ) -> Self {
        Self::with_parts(
            tiles,
            upload,
            state_dir,
            Arc::new(SystemLauncher),
            Arc::new(SystemDesk { window }),
        )
    }

    pub(crate) fn with_parts(
        tiles: TilesHandle,
        upload: Arc<UploadClient>,
        state_dir: PathBuf,
        launcher: Arc<dyn Launcher>,
        desk: Arc<dyn Desk>,
    ) -> Self {
        Self {
            inner: Some(Arc::new(Inner {
                tiles,
                upload,
                state_dir,
                launcher,
                desk,
                generation: AtomicU64::new(0),
                lock_epoch: AtomicU64::new(0),
                away: AtomicBool::new(false),
                locked_idle: Mutex::new(LOCKED_IDLE),
                status_every: STATUS_EVERY,
                slot: Mutex::new(None),
            })),
        }
    }

    /// Open a tile. Card and link opens answer once accepted; a dashboard
    /// open answers once the window is up (or failed before it), so its
    /// `opened` is always true. Every later outcome shows in the window.
    pub async fn open(&self, tile_id: &str, entry: Entry) -> Answer {
        let Some(inner) = &self.inner else {
            return Answer::Unsupported(None);
        };
        Arc::clone(inner).accept(tile_id, entry).await
    }

    /// Close the open tile, if any: the dashboard locked, or nobody is at the
    /// desk. An open still on its way stops too.
    pub fn close(&self) {
        if let Some(inner) = &self.inner {
            inner.lock_close();
        }
    }

    /// Close the open tile whenever nobody is at this desktop.
    pub fn watch_away(
        &self,
        mut states: tokio::sync::watch::Receiver<crate::observer::StateSnapshot>,
    ) {
        let handle = self.clone();
        let set_away = move |away: bool| {
            if let Some(inner) = &handle.inner {
                inner.away.store(away, Ordering::SeqCst);
            }
            if away {
                handle.close();
            }
        };
        set_away(states.borrow_and_update().away);
        tokio::spawn(async move {
            while states.changed().await.is_ok() {
                let away = states.borrow_and_update().away;
                set_away(away);
            }
        });
    }

    #[cfg(all(test, feature = "full-tests"))]
    fn set_locked_idle(&self, idle: Duration) {
        if let Some(inner) = &self.inner {
            *inner.locked_idle.lock().unwrap() = idle;
        }
    }

    #[cfg(all(test, feature = "full-tests"))]
    fn is_open(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|i| i.slot.lock().unwrap_or_else(|p| p.into_inner()).is_some())
    }
}

// ---------------------------------------------------------------------------
// accept

/// Whether this lock revision lets an entry open. `off` is the journal saying
/// there is no lock. A value is a lock the dashboard entry is already behind.
/// `null` (unreadable) and absent are locked.
fn lock_allows(entry: Entry, lock: &LockRevision) -> bool {
    match lock {
        LockRevision::Value(serde_json::Value::String(rev)) if rev == "off" => true,
        LockRevision::Value(serde_json::Value::String(rev)) => {
            entry == Entry::Dashboard && !rev.is_empty()
        }
        _ => false,
    }
}

fn lock_is_off(lock: &LockRevision) -> bool {
    matches!(lock, LockRevision::Value(serde_json::Value::String(rev)) if rev == "off")
}

impl Inner {
    async fn accept(self: Arc<Self>, tile_id: &str, entry: Entry) -> Answer {
        let deadline = tokio::time::Instant::now() + DASHBOARD_WAIT;
        if !crate::tiles::valid_tile_id(tile_id) {
            return Answer::Unavailable("not_available");
        }
        let epoch = self.lock_epoch.load(Ordering::SeqCst);
        if self.away.load(Ordering::SeqCst) {
            // Nobody at this desktop: no tile opens behind its lock.
            return Answer::Unavailable("locked");
        }
        // The same tile again: bring it forward, never throw its state away.
        if let Some((control, outcome)) = self.same_tile(tile_id) {
            let _ = control.send(Control::Present);
            if entry != Entry::Dashboard {
                return Answer::Opened;
            }
            return wait_outcome(outcome.subscribe(), deadline)
                .await
                .unwrap_or(Answer::Unavailable("journal_offline"));
        }
        let notices = entry != Entry::Dashboard;
        // Status only: no pins, no icons, not behind the pins read.
        let assoc = self.upload.capture_association();
        let reading = self.tiles.open_reading().await;
        if !self.upload.association_is_current(&assoc) {
            return Answer::Unavailable("not_available");
        }
        match &reading.availability {
            Availability::Off | Availability::Unavailable => return Answer::Unsupported(None),
            Availability::Unknown => {
                // Unreachable. Only a machine that has seen tiles on for this
                // pairing says so; anywhere else tiles stay dark.
                if !reading.stored_list {
                    return Answer::Unsupported(None);
                }
                if notices {
                    self.desk.notify(Notice::Offline);
                }
                return Answer::Unavailable("journal_offline");
            }
            Availability::Unreadable => return Answer::Unavailable("not_available"),
            Availability::On { .. } => {}
        }
        if !lock_allows(entry, &reading.lock_revision) {
            if entry != Entry::Dashboard {
                self.desk.open_journal("/app/tiles/".to_owned());
            }
            return Answer::Unavailable("locked");
        }
        if let Err(obstacle) = self.launcher.check().await {
            if notices {
                self.desk.notify(Notice::CantOpenHere(obstacle.notice()));
            }
            return Answer::Unsupported(Some("platform_gate"));
        }
        let pin = self.tiles.stored_pin(tile_id);
        // Locked, or nobody at the desk, while this open was being read: the
        // slot is only taken if no close came since `epoch`.
        let Some((generation, outcome)) =
            self.take_slot(tile_id, entry, reading.lock_revision, pin, epoch, assoc)
        else {
            return Answer::Unavailable("locked");
        };
        if entry != Entry::Dashboard {
            return Answer::Opened;
        }
        match wait_outcome(outcome, deadline).await {
            Some(answer) => answer,
            None => {
                // Out of time: the open stops, and the call says so.
                let answer = Answer::Unavailable("journal_offline");
                self.close_generation(generation, answer);
                answer
            }
        }
    }

    fn same_tile(&self, tile_id: &str) -> Option<(mpsc::UnboundedSender<Control>, Outcome)> {
        let slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
        slot.as_ref()
            .filter(|s| {
                // A failed open can still hold its receiver while the
                // dashboard caller already has the answer. Nothing to present.
                s.tile_id == tile_id
                    && !s.control.is_closed()
                    && !s.ended.load(Ordering::SeqCst)
                    && matches!(*s.outcome.borrow(), None | Some(Answer::Opened))
            })
            .map(|s| (s.control.clone(), Arc::clone(&s.outcome)))
    }

    fn take_slot(
        self: &Arc<Self>,
        tile_id: &str,
        entry: Entry,
        lock: LockRevision,
        pin: Option<PinItem>,
        epoch: u64,
        assoc: crate::upload::CapturedAssociation,
    ) -> Option<(u64, watch::Receiver<Option<Answer>>)> {
        let (control, controls) = mpsc::unbounded_channel();
        let ended = Arc::new(AtomicBool::new(false));
        let window = Arc::new(WindowKill::default());
        let (outcome, answers) = watch::channel(None);
        let outcome = Arc::new(outcome);
        let (generation, previous) = {
            // A close bumps the epoch under this same lock, so it either comes
            // first (and this open stops) or finds this slot and ends it.
            let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
            if self.lock_epoch.load(Ordering::SeqCst) != epoch
                || !self.upload.association_is_current(&assoc)
            {
                return None;
            }
            let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
            let previous = slot.replace(Slot {
                generation,
                tile_id: tile_id.to_owned(),
                control: control.clone(),
                ended: Arc::clone(&ended),
                window: Arc::clone(&window),
                outcome: Arc::clone(&outcome),
            });
            (generation, previous)
        };
        if let Some(previous) = previous {
            previous.end(Answer::Unavailable("not_available"));
        }
        let me = Arc::clone(self);
        let open = Open {
            assoc,
            generation,
            tile_id: tile_id.to_owned(),
            entry,
            lock,
            pin,
            ended,
            window,
            outcome,
            wake: control,
        };
        tokio::spawn(async move {
            me.show(open, controls).await;
            me.release(generation);
        });
        Some((generation, answers))
    }

    fn current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }

    fn release(&self, generation: u64) {
        let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
        if slot.as_ref().is_some_and(|s| s.generation == generation) {
            *slot = None;
        }
    }

    /// The dashboard locked, or nobody is at the desk: no open accepted
    /// before now may start, and the open one ends.
    fn lock_close(&self) {
        let taken = {
            let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
            self.lock_epoch.fetch_add(1, Ordering::SeqCst);
            slot.take()
        };
        if let Some(slot) = taken {
            self.generation.fetch_add(1, Ordering::SeqCst);
            slot.end(Answer::Unavailable("locked"));
        }
    }

    fn close_generation(&self, generation: u64, answer: Answer) {
        // Checked and taken under one lock, so a newer open is never closed.
        let taken = {
            let mut slot = self.slot.lock().unwrap_or_else(|p| p.into_inner());
            if slot.as_ref().is_some_and(|s| s.generation == generation) {
                slot.take()
            } else {
                None
            }
        };
        if let Some(slot) = taken {
            // A newer open never reuses this generation.
            self.generation.fetch_add(1, Ordering::SeqCst);
            slot.end(answer);
        }
    }
}

impl Slot {
    /// End this open: a pending dashboard call gets `answer`, the window goes
    /// at once, and the relay is told.
    fn end(self, answer: Answer) {
        settle(&self.outcome, answer);
        self.window.kill();
        let _ = self.control.send(Control::Close);
    }
}

/// Where an open's answer is kept.
type Outcome = Arc<watch::Sender<Option<Answer>>>;

/// Give an open its answer, if it has none yet. The first answer stands.
fn settle(outcome: &watch::Sender<Option<Answer>>, answer: Answer) -> bool {
    outcome.send_if_modified(|current| {
        if current.is_none() {
            *current = Some(answer);
            true
        } else {
            false
        }
    })
}

/// A dashboard open's answer; `None` when it can't come before `deadline`.
async fn wait_outcome(
    mut outcome: watch::Receiver<Option<Answer>>,
    deadline: tokio::time::Instant,
) -> Option<Answer> {
    let waited = tokio::time::timeout_at(deadline, outcome.wait_for(Option::is_some))
        .await
        .map(|r| r.map(|answer| *answer));
    match waited {
        Ok(Ok(answer)) => Some(answer.unwrap_or(Answer::Unavailable("not_available"))),
        // The open ended without a word: nothing opened.
        Ok(Err(_)) => Some((*outcome.borrow()).unwrap_or(Answer::Unavailable("not_available"))),
        Err(_) => None,
    }
}

/// One accepted open, as Show runs it.
struct Open {
    assoc: crate::upload::CapturedAssociation,
    generation: u64,
    tile_id: String,
    entry: Entry,
    lock: LockRevision,
    pin: Option<PinItem>,
    ended: Arc<AtomicBool>,
    window: Arc<WindowKill>,
    outcome: Arc<watch::Sender<Option<Answer>>>,
    /// The relay's own control channel, for the window's reader to wake it.
    wake: mpsc::UnboundedSender<Control>,
}

// ---------------------------------------------------------------------------
// the package

#[derive(Debug, Deserialize)]
struct Descriptor {
    tile_id: String,
    manifest_cid: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    short_name: Option<String>,
    resources: Vec<DescriptorResource>,
}

#[derive(Debug, Deserialize)]
struct DescriptorResource {
    path: String,
    cid: String,
    size: u64,
    content_type: String,
    #[serde(default)]
    headers: Option<BTreeMap<String, serde_json::Value>>,
}

/// A package checked for shape and bounds, before any byte is fetched.
#[derive(Debug)]
struct Package {
    manifest_cid: String,
    name: String,
    origin: Option<PinOrigin>,
    resources: Vec<Resource>,
}

#[derive(Debug)]
struct Resource {
    path: String,
    cid: String,
    digest: [u8; 32],
    size: u64,
    mime: String,
    csp: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum PackageError {
    Shape,
    Bounds,
}

fn parse_package(tile_id: &str, body: &[u8]) -> Result<Package, PackageError> {
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| PackageError::Shape)?;
    // The origin is only the bar's subtitle: a shape we don't know never
    // stops the tile from opening.
    let origin = value
        .get("origin")
        .cloned()
        .and_then(|o| serde_json::from_value::<PinOrigin>(o).ok())
        .filter(|o| !matches!(o, PinOrigin::Other));
    let descriptor: Descriptor = serde_json::from_value(value).map_err(|_| PackageError::Shape)?;
    if descriptor.tile_id != tile_id || !crate::tiles::valid_cid(&descriptor.manifest_cid) {
        return Err(PackageError::Shape);
    }
    if descriptor.resources.is_empty() || descriptor.resources.len() > MAX_RESOURCES {
        return Err(PackageError::Bounds);
    }
    let mut total = 0u64;
    let mut paths = BTreeSet::new();
    let mut resources = Vec::with_capacity(descriptor.resources.len());
    for r in descriptor.resources {
        if r.size > MAX_ASSET {
            return Err(PackageError::Bounds);
        }
        total += r.size;
        if total > MAX_TOTAL {
            return Err(PackageError::Bounds);
        }
        // Raw-codec CIDs only: the bytes are the asset.
        let digest = crate::tiles::raw_cid_digest(&r.cid).ok_or(PackageError::Shape)?;
        if !paths.insert(r.path.clone())
            || r.path.len() > 1024
            || !valid_resource_path(&r.path)
            || r.content_type.is_empty()
            || r.content_type.len() > 256
            || !r.content_type.bytes().all(|b| (0x20..0x7f).contains(&b))
        {
            return Err(PackageError::Shape);
        }
        resources.push(Resource {
            csp: csp_from_headers(r.headers.as_ref()),
            path: r.path,
            cid: r.cid,
            digest,
            size: r.size,
            mime: r.content_type,
        });
    }
    let name = clean_name(
        descriptor
            .short_name
            .as_deref()
            .filter(|s| !clean_name(s).is_empty())
            .unwrap_or(&descriptor.name),
    );
    if name.is_empty() {
        // The bar always names the tile.
        return Err(PackageError::Shape);
    }
    Ok(Package {
        manifest_cid: descriptor.manifest_cid,
        name,
        origin,
        resources,
    })
}

/// The asset's own `Content-Security-Policy`, matched case-insensitively. The
/// window's host can only tighten its policy with it; every other header is
/// dropped, since the host sets its own.
fn csp_from_headers(headers: Option<&BTreeMap<String, serde_json::Value>>) -> Option<String> {
    headers?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-security-policy"))
        .and_then(|(_, v)| v.as_str())
        .filter(|v| valid_csp(v))
        .map(str::to_owned)
}

/// The window's own rule for an asset path: absolute, plain characters, no
/// empty, `.` or `..` segment, and never the host's reserved prefix. A
/// package the window would refuse is refused before any byte is fetched.
fn valid_resource_path(path: &str) -> bool {
    if path == "/" {
        return true;
    }
    path.starts_with('/')
        && !path.starts_with("/.well-known/web-tiles/")
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b'~'))
        && path[1..]
            .split('/')
            .all(|seg| !seg.is_empty() && seg != "." && seg != "..")
}

/// The window's own rule for an asset's CSP: printable ASCII, and no
/// reporting directive.
fn valid_csp(csp: &str) -> bool {
    !csp.is_empty()
        && csp.len() <= 8192
        && csp.bytes().all(|b| (0x20..0x7f).contains(&b))
        && !csp
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .any(|t| t.eq_ignore_ascii_case("report-uri") || t.eq_ignore_ascii_case("report-to"))
}

/// Characters that change how text around them reads without showing
/// themselves: bidi controls, zero-width marks and the like.
/// Unicode's default-ignorable code points (which render as nothing, or
/// steer the text around them) and the interlinear annotation marks.
fn is_format_char(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}' | '\u{17B4}'..='\u{17B5}'
        | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
        | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}' | '\u{1BCA0}'..='\u{1BCA3}'
        | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}')
}

fn clean_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control() && !is_format_char(*c))
        .take(128)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The bar's subtitle, in the card's own words.
fn origin_line(origin: &PinOrigin) -> String {
    use solstone_i18n::message;
    match origin {
        PinOrigin::Agent { label } => message!("linux.home.tile.origin.agent", "agent" => label),
        PinOrigin::OwnerFile => text!("linux.home.tile.origin.file").to_owned(),
        PinOrigin::AtprotoRecord {
            handle_hint: Some(handle),
        } => message!("linux.home.tile.origin.record", "handle" => handle),
        PinOrigin::AtprotoRecord { handle_hint: None } | PinOrigin::Other => {
            text!("linux.home.tile.origin.record.nohandle").to_owned()
        }
    }
}

// ---------------------------------------------------------------------------
// the asset cache

fn cache_path(state_dir: &Path, cid: &str) -> Option<PathBuf> {
    crate::tiles::valid_cid(cid).then(|| crate::tiles::blobs_dir(state_dir).join(cid))
}

/// The cached bytes for this asset, only if they still match its address. A
/// file that doesn't is removed.
fn cached_asset(state_dir: &Path, resource: &Resource) -> Option<Vec<u8>> {
    use std::io::Read;
    let path = cache_path(state_dir, &resource.cid)?;
    let mut file = crate::private_file::open_regular_readonly(&path).ok()?;
    let mut bytes = Vec::new();
    file.by_ref()
        .take(resource.size + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() as u64 != resource.size || Sha256::digest(&bytes).as_slice() != resource.digest {
        let _ = std::fs::remove_file(&path);
        return None;
    }
    let _ = file.set_modified(SystemTime::now());
    Some(bytes)
}

fn keep_asset(state_dir: &Path, cid: &str, bytes: &[u8]) {
    let Some(path) = cache_path(state_dir, cid) else {
        return;
    };
    if crate::tiles::ensure_blobs_dir(state_dir)
        && let Err(error) = crate::private_file::atomic_write_bytes(&path, bytes)
    {
        tracing::debug!(%error, "could not keep a tile asset");
    }
}

/// Keep the cache under its cap, oldest first, never touching `keep`.
fn prune_cache(state_dir: &Path, keep: &BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(crate::tiles::blobs_dir(state_dir)) else {
        return;
    };
    let mut files: Vec<(SystemTime, u64, PathBuf, String)> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let meta = e.metadata().ok()?;
            meta.is_file().then(|| {
                (
                    meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
                    meta.len(),
                    e.path(),
                    name,
                )
            })
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort_by_key(|f| f.0);
    for (_, len, path, name) in files {
        if total <= CACHE_CAP {
            break;
        }
        if keep.contains(&name) {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

// ---------------------------------------------------------------------------
// show: prepare, window, load

/// Why an open stopped before its window. Card and link see a notice; the
/// dashboard sees the status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stop {
    /// Superseded, closed, or the pairing changed: nothing to say.
    Gone,
    Offline,
    Busy,
    NotAvailable,
    CantOpenHere,
}

impl Stop {
    fn answer(self) -> Answer {
        match self {
            Self::Gone | Self::NotAvailable => Answer::Unavailable("not_available"),
            Self::Offline => Answer::Unavailable("journal_offline"),
            Self::Busy => Answer::Unavailable("busy"),
            Self::CantOpenHere => Answer::Unsupported(Some("platform_gate")),
        }
    }

    fn notice(self) -> Option<Notice> {
        match self {
            Self::Gone => None,
            Self::Offline => Some(Notice::Offline),
            Self::Busy => Some(Notice::Busy),
            Self::NotAvailable => Some(Notice::Closed),
            Self::CantOpenHere => Some(Notice::CantOpenHere(Some(
                crate::windows::Obstacle::tile_notice(),
            ))),
        }
    }
}

fn api_stop(outcome: &TilesApiOutcome) -> Stop {
    match outcome {
        TilesApiOutcome::Transport => Stop::Offline,
        TilesApiOutcome::Rejected { status: 429, .. } => Stop::Busy,
        _ => Stop::NotAvailable,
    }
}

struct Session {
    id: String,
    manifest_cid: String,
    ready: serde_json::Value,
}

fn parse_session(body: &[u8]) -> Option<Session> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let id = value.get("session_id")?.as_str()?;
    let manifest_cid = value.get("manifest_cid")?.as_str()?;
    if !crate::private_link::valid_tile_session_id(id) || !crate::tiles::valid_cid(manifest_cid) {
        return None;
    }
    Some(Session {
        id: id.to_owned(),
        manifest_cid: manifest_cid.to_owned(),
        ready: value
            .get("ready")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    })
}

/// Wait for `work`, unless a close comes first. A present before there is a
/// window has nothing to bring forward.
async fn unless_closed<T>(
    controls: &mut mpsc::UnboundedReceiver<Control>,
    work: impl std::future::Future<Output = T>,
) -> Option<T> {
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            control = controls.recv() => match control {
                Some(Control::Present) => {}
                Some(Control::Close) | None => return None,
            },
            done = &mut work => return Some(done),
        }
    }
}

impl Inner {
    async fn show(self: &Arc<Self>, open: Open, mut controls: mpsc::UnboundedReceiver<Control>) {
        let notices = open.entry != Entry::Dashboard;
        let live = || {
            self.current(open.generation)
                && self.upload.association_is_current(&open.assoc)
                && !self.upload.is_revoked()
        };
        // Before the window: the dashboard gets the status, card and link a
        // notice. An open already ended by a close says nothing more.
        let stop = |stop: Stop| {
            if stop != Stop::Gone {
                tracing::info!(?stop, "a tile didn't open");
            }
            if settle(&open.outcome, stop.answer())
                && notices
                && let Some(notice) = stop.notice()
            {
                self.desk.notify(notice);
            }
        };

        // Prepare: the descriptor and the session, before any window.
        let Prepared {
            cap,
            package,
            session,
        } = match self.prepare(&open, &mut controls, &live).await {
            Ok(prepared) => prepared,
            Err(failure) => return stop(failure),
        };
        let mut relay = Relay {
            inner: Arc::clone(self),
            tile_id: open.tile_id.clone(),
            lock: open.lock.clone(),
            manifest_cid: package.manifest_cid.clone(),
            cap,
            session: Some(session.id.clone()),
            assoc: open.assoc.clone(),
            ended: Arc::clone(&open.ended),
            idle_out: false,
        };

        // Window: up and loading.
        let mut window = match self.start_window(&open, controls, &package).await {
            Ok(window) => window,
            Err((failure, window)) => {
                stop(failure);
                if let Some(window) = window {
                    window.end().await;
                }
                relay.close_session().await;
                return;
            }
        };
        if !settle(&open.outcome, Answer::Opened) || !live() {
            // Closed while the window came up.
            relay.finish(window).await;
            return;
        }

        // Load: every later outcome shows in the window.
        match self
            .load(&mut window, &relay, &package, &session, &live)
            .await
        {
            Loaded::Shown => {}
            Loaded::Failed(notice) => {
                tracing::info!(?notice, "a tile didn't load");
                relay.end_in_window(&mut window, Some(notice)).await;
            }
            Loaded::Closed => {
                relay.finish(window).await;
                return;
            }
        }
        relay.run(window).await;
    }

    async fn prepare(
        &self,
        open: &Open,
        controls: &mut mpsc::UnboundedReceiver<Control>,
        live: &(dyn Fn() -> bool + Sync),
    ) -> Result<Prepared, Stop> {
        if !live() {
            return Err(Stop::Gone);
        }
        let cap = open.assoc.capability.clone().ok_or(Stop::Offline)?;
        let mut package = unless_closed(controls, self.fetch_package(&cap, &open.tile_id))
            .await
            .ok_or(Stop::Gone)??;
        if !live() {
            return Err(Stop::Gone);
        }
        // Never cancelled midway, so no session is left open behind us.
        let mut session = open_session(&cap, &open.tile_id).await?;
        if session.manifest_cid != package.manifest_cid {
            // The journal moved to a newer package meanwhile: take it, once.
            let refetched = if live() {
                unless_closed(controls, self.fetch_package(&cap, &open.tile_id)).await
            } else {
                None
            };
            match refetched {
                Some(Ok(newer)) if newer.manifest_cid == session.manifest_cid => package = newer,
                Some(Ok(_)) => {
                    close_later(&cap, session.id);
                    return Err(Stop::NotAvailable);
                }
                Some(Err(failure)) => {
                    close_later(&cap, session.id);
                    return Err(failure);
                }
                None => {
                    close_later(&cap, session.id);
                    return Err(Stop::Gone);
                }
            }
        }
        if package.origin.is_none() {
            package.origin = open
                .pin
                .as_ref()
                .map(|p| p.origin.clone())
                .filter(|o| !matches!(o, PinOrigin::Other));
        }
        if !live() {
            close_later(&cap, session.id);
            return Err(Stop::Gone);
        }
        session.ready = bounded_ready(session.ready);
        Ok(Prepared {
            cap,
            package,
            session,
        })
    }

    async fn fetch_package(
        &self,
        cap: &PrivateLinkCapability,
        tile_id: &str,
    ) -> Result<Package, Stop> {
        match cap.tiles_package_get(tile_id).await {
            TilesApiOutcome::Ok { body } => parse_package(tile_id, &body).map_err(|e| {
                tracing::info!(?e, "a tile package didn't pass its checks");
                Stop::NotAvailable
            }),
            other => {
                tracing::info!(reason = other.reason(), "a tile package wasn't available");
                Err(api_stop(&other))
            }
        }
    }

    /// Start the window and show it loading. On failure, the window (if
    /// one started) is handed back to be ended.
    async fn start_window(
        self: &Arc<Self>,
        open: &Open,
        controls: mpsc::UnboundedReceiver<Control>,
        package: &Package,
    ) -> Result<Window, (Stop, Option<Window>)> {
        let deadline = tokio::time::Instant::now() + HELPER_STEP;
        let Ok(Ok(io)) =
            tokio::time::timeout_at(deadline, spawn_launcher(Arc::clone(&self.launcher))).await
        else {
            return Err((Stop::CantOpenHere, None));
        };
        let mut window = Window::start(self, open, io, controls, open.wake.clone());
        match window.first_line(deadline).await {
            None => return Err((Stop::Gone, Some(window))),
            Some(Some(line)) if line == "sealed" => {}
            Some(other) => {
                tracing::info!(?other, "the tile window didn't start sealed");
                // Not the owner's to hear about twice.
                window.crashed = false;
                return Err((Stop::CantOpenHere, Some(window)));
            }
        }
        let Some(manifest) = crate::tiles::cid_bytes_hex(&package.manifest_cid) else {
            return Err((Stop::NotAvailable, Some(window)));
        };
        for (key, value) in [
            ("reload", text!("linux.tile.reload")),
            ("reload_tile", text!("linux.tile.reloadtile")),
            ("manage", text!("linux.tile.manage")),
            ("unpin", text!("linux.tile.unpin")),
            ("more", text!("linux.tile.moreoptions")),
        ] {
            window.send(format!("text {key} {}", b64_encode(value.as_bytes())));
        }
        let origin = package.origin.as_ref().map(origin_line).unwrap_or_default();
        window.send(format!(
            "title {} {} {manifest}",
            b64_encode(package.name.as_bytes()),
            b64_encode(origin.as_bytes())
        ));
        Ok(window)
    }

    async fn load(
        &self,
        window: &mut Window,
        relay: &Relay,
        package: &Package,
        session: &Session,
        live: &(dyn Fn() -> bool + Sync),
    ) -> Loaded {
        let fetched = window
            .while_open(tokio::time::timeout(
                LOAD_DEADLINE,
                self.fetch_assets(relay, package),
            ))
            .await;
        // Verified partial downloads are reusable too. Account for them
        // even when the window closed or a later resource timed out.
        prune_cache(&self.state_dir, &package.cids());
        if !live() {
            return Loaded::Closed;
        }
        let assets = match fetched {
            None => return Loaded::Closed,
            Some(Err(_)) => return Loaded::Failed(Notice::Offline),
            Some(Ok(Err(notice))) => return Loaded::Failed(notice),
            Some(Ok(Ok(assets))) => assets,
        };
        // The lock may have moved while the assets came.
        // D4 only keeps an already admitted view while unreachable.
        let status = window.while_open(relay.cap.request_tiles_status()).await;
        if !live() {
            return Loaded::Closed;
        }
        match status {
            None => return Loaded::Closed,
            Some(None) => return Loaded::Failed(Notice::Offline),
            Some(Some(reading))
                if !matches!(reading.availability, Availability::On { .. })
                    || reading.lock_revision != relay.lock =>
            {
                // Locked or turned off meanwhile: the window goes, unshown.
                window.kill.kill();
                return Loaded::Closed;
            }
            Some(_) => {}
        }
        for (resource, bytes) in package.resources.iter().zip(&assets) {
            let Some(cid) = crate::tiles::cid_bytes_hex(&resource.cid) else {
                return Loaded::Failed(Notice::Closed);
            };
            let csp = resource
                .csp
                .as_deref()
                .map_or_else(|| "-".to_owned(), |c| b64_encode(c.as_bytes()));
            window.send(format!(
                "res {} {} {cid} {csp} {}",
                b64_encode(resource.path.as_bytes()),
                b64_encode(resource.mime.as_bytes()),
                bytes.len()
            ));
            for chunk in bytes.chunks(CHUNK) {
                window.send(format!("chunk {}", b64_encode(chunk)));
            }
        }
        drop(assets);
        window.send("show".to_owned());
        match window.wait_opened().await {
            Opened::Yes => {}
            Opened::Closed => return Loaded::Closed,
            Opened::No => return Loaded::Failed(Notice::Closed),
        }
        let ready = serde_json::to_vec(&session.ready).unwrap_or_default();
        window.set_ready(&ready);
        Loaded::Shown
    }

    async fn fetch_assets(&self, relay: &Relay, package: &Package) -> Result<Vec<Vec<u8>>, Notice> {
        let mut assets = Vec::with_capacity(package.resources.len());
        for resource in &package.resources {
            if let Some(bytes) = cached_asset(&self.state_dir, resource) {
                assets.push(bytes);
                continue;
            }
            let outcome = relay
                .cap
                .tiles_asset_get(&resource.cid, resource.size as usize, ASSET_TIMEOUT)
                .await;
            let bytes = match outcome {
                LinkOutcome::Success { status, body } if status.is_success() => body,
                LinkOutcome::TransportUnavailable => return Err(Notice::Offline),
                _ => return Err(Notice::Closed),
            };
            if bytes.len() as u64 != resource.size
                || Sha256::digest(&bytes).as_slice() != resource.digest
            {
                tracing::info!("a tile asset didn't match its address");
                return Err(Notice::Closed);
            }
            // Kept as it arrives: a later open resumes here.
            self.upload
                .with_sources_current(&relay.assoc, || {
                    keep_asset(&self.state_dir, &resource.cid, &bytes);
                })
                .ok_or(Notice::Closed)?;
            assets.push(bytes);
        }
        Ok(assets)
    }
}

async fn open_session(cap: &PrivateLinkCapability, tile_id: &str) -> Result<Session, Stop> {
    match cap.tiles_session_open(tile_id).await {
        TilesApiOutcome::Ok { body } => match parse_session(&body) {
            Some(session) => Ok(session),
            None => {
                // A session may exist that we can't name; it idles out.
                tracing::info!("a tile session answer didn't parse");
                Err(Stop::NotAvailable)
            }
        },
        other => {
            tracing::info!(reason = other.reason(), "a tile session didn't open");
            Err(api_stop(&other))
        }
    }
}

/// Close a session without holding up the answer.
fn close_later(cap: &PrivateLinkCapability, session: String) {
    let cap = cap.clone();
    tokio::spawn(async move {
        let _ = cap.tiles_session_close(&session).await;
    });
}

/// `ready` as the tile may see it: at most 64 KiB, else nothing.
fn bounded_ready(ready: serde_json::Value) -> serde_json::Value {
    match serde_json::to_vec(&ready) {
        Ok(bytes) if bytes.len() <= MAX_TILE_JSON => ready,
        _ => serde_json::Value::Null,
    }
}

struct Prepared {
    cap: PrivateLinkCapability,
    package: Package,
    session: Session,
}

enum Loaded {
    Shown,
    /// The tile can't show: this line shows in its place.
    Failed(Notice),
    /// Closed, locked or superseded meanwhile: the window goes.
    Closed,
}

enum Opened {
    Yes,
    No,
    Closed,
}

impl Package {
    fn cids(&self) -> BTreeSet<String> {
        self.resources.iter().map(|r| r.cid.clone()).collect()
    }
}

// ---------------------------------------------------------------------------
// the window's channel

/// One line from the window, or the end of its output.
#[derive(Debug, PartialEq, Eq)]
enum Line {
    Text(String),
    /// The window's output ended: it exited, or broke the channel (`broken`:
    /// a line too long or not text).
    End {
        broken: bool,
    },
}

/// A running window: its lines arrive through a reader task and its input
/// leaves through a writer task, so neither side ever waits on a pipe.
struct Window {
    inner: Arc<Inner>,
    tile_id: String,
    lines: mpsc::UnboundedReceiver<Line>,
    writer: mpsc::UnboundedSender<String>,
    controls: mpsc::UnboundedReceiver<Control>,
    kill: Arc<WindowKill>,
    child: Option<HelperProcess>,
    /// Reads from a host the owner reloaded away: their ids are below this.
    stale_below: Arc<AtomicU64>,
    /// The owner closed the window (it said `closed`).
    owner_closed: bool,
    /// The window ended on its own without saying `closed`.
    crashed: bool,
    /// Set as soon as the window is gone, so a new open of the same tile
    /// starts over instead of bringing a window forward that isn't there.
    ended: Arc<AtomicBool>,
    /// When the owner last pressed a key, clicked, scrolled or touched in
    /// the window (it says `input`, at most twice a second).
    last_input: Arc<Mutex<tokio::time::Instant>>,
}

/// What the window said while the daemon waited on something else.
enum Interrupt {
    /// Close, lock, away, a new open, or the window went.
    Gone,
}

impl Window {
    fn start(
        inner: &Arc<Inner>,
        open: &Open,
        io: HelperIo,
        controls: mpsc::UnboundedReceiver<Control>,
        wake: mpsc::UnboundedSender<Control>,
    ) -> Self {
        let HelperIo {
            mut input,
            mut output,
            child,
        } = io;
        open.window
            .set(child.as_ref().and_then(HelperProcess::target));
        if open.window.killed() {
            // Closed while it started.
            open.window.kill();
        }
        let (writer, mut outgoing) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            while let Some(line) = outgoing.recv().await {
                let sent = async {
                    input.write_all(line.as_bytes()).await?;
                    input.write_all(b"\n").await?;
                    // Batch whatever else is queued before flushing.
                    while let Ok(more) = outgoing.try_recv() {
                        input.write_all(more.as_bytes()).await?;
                        input.write_all(b"\n").await?;
                    }
                    input.flush().await
                };
                if sent.await.is_err() {
                    break;
                }
            }
        });
        let (lines_tx, lines) = mpsc::unbounded_channel();
        let stale_below = Arc::new(AtomicU64::new(0));
        let stale = Arc::clone(&stale_below);
        let last_input = Arc::new(Mutex::new(tokio::time::Instant::now()));
        let input_seen = Arc::clone(&last_input);
        let ended = Arc::clone(&open.ended);
        tokio::spawn(async move {
            let mut last_read = 0u64;
            let mut sealed = false;
            loop {
                let line = read_bounded_line(&mut output, MAX_HELPER_LINE).await;
                let (line, end) = match line {
                    Ok(Some(text)) if !sealed => {
                        sealed = text == "sealed";
                        (Line::Text(text), !sealed)
                    }
                    Ok(Some(text)) if text == "input" => {
                        // Only the time matters; the actor never sees it.
                        *input_seen.lock().unwrap_or_else(|p| p.into_inner()) =
                            tokio::time::Instant::now();
                        continue;
                    }
                    Ok(Some(text)) => {
                        let mut fields = text.split(' ');
                        match (fields.next(), fields.next()) {
                            (Some("data"), Some(id)) => {
                                if let Ok(id) = id.parse::<u64>() {
                                    last_read = last_read.max(id);
                                }
                            }
                            // Every read sent so far belongs to the old host.
                            (Some("reload"), None) => {
                                stale.store(last_read.saturating_add(1), Ordering::SeqCst);
                            }
                            _ => {}
                        }
                        let closed = text.starts_with("closed");
                        (Line::Text(text), closed)
                    }
                    Ok(None) => (Line::End { broken: false }, true),
                    Err(_) => (Line::End { broken: true }, true),
                };
                let finished = matches!(line, Line::End { .. });
                if end {
                    // Marked here, not when the actor gets to it: a reopen in
                    // the meantime starts a new window instead of this one.
                    ended.store(true, Ordering::SeqCst);
                }
                if lines_tx.send(line).is_err() {
                    break;
                }
                if end {
                    // Wake the actor even when it is mid-read.
                    let _ = wake.send(Control::Close);
                }
                if finished {
                    break;
                }
            }
        });
        Self {
            inner: Arc::clone(inner),
            tile_id: open.tile_id.clone(),
            lines,
            writer,
            controls,
            kill: Arc::clone(&open.window),
            child,
            stale_below,
            owner_closed: false,
            crashed: false,
            ended: Arc::clone(&open.ended),
            last_input,
        }
    }

    /// Start the no-input clock over: the tile has just shown.
    fn touch(&self) {
        *self.last_input.lock().unwrap_or_else(|p| p.into_inner()) = tokio::time::Instant::now();
    }

    /// When the tile closes for want of input, behind the lock.
    fn idle_deadline(&self) -> tokio::time::Instant {
        let idle = *self
            .inner
            .locked_idle
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *self.last_input.lock().unwrap_or_else(|p| p.into_inner()) + idle
    }

    fn idle_out(&self) -> bool {
        idle_expired(self.idle_deadline(), tokio::time::Instant::now())
    }

    fn send(&self, line: String) {
        let _ = self.writer.send(line);
    }

    fn notice(&self, notice: Notice) {
        self.send(format!("notice {}", b64_encode(notice.text().as_bytes())));
    }

    fn set_ready(&self, ready: &[u8]) {
        self.send(format!("ready {}", b64_encode(ready)));
    }

    /// The window's first word. `None` when a close came first.
    async fn first_line(&mut self, until: tokio::time::Instant) -> Option<Option<String>> {
        let deadline = tokio::time::sleep_until(until);
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                biased;
                control = self.controls.recv() => match control {
                    Some(Control::Present) => {}
                    // The reader's own wake comes with a line; read it.
                    Some(Control::Close) if !self.kill.killed() => {}
                    Some(Control::Close) | None => return None,
                },
                line = self.lines.recv() => return Some(match line {
                    Some(Line::Text(text)) => Some(text),
                    _ => None,
                }),
                () = &mut deadline => return Some(None),
            }
        }
    }

    /// One line from the window, handled here when it is the bar's. `false`
    /// when the window has gone.
    async fn take_line(&mut self, line: Option<Line>) -> Result<Option<String>, Interrupt> {
        match line {
            Some(Line::Text(text)) => match text.as_str() {
                "bar manage" => {
                    self.inner.desk.open_journal("/app/tiles/".to_owned());
                    Ok(None)
                }
                "bar unpin" => {
                    let result = self.inner.tiles.unpin_result(&self.tile_id).await;
                    tracing::info!(?result, "remove from home, from the tile window");
                    Ok(None)
                }
                "reload" => Ok(None),
                _ if text.starts_with("closed ") || text == "closed" => {
                    tracing::info!(counters = %text, "tile window closed");
                    self.owner_closed = true;
                    self.ended.store(true, Ordering::SeqCst);
                    Err(Interrupt::Gone)
                }
                _ => Ok(Some(text)),
            },
            line @ (Some(Line::End { .. }) | None) => {
                if matches!(line, Some(Line::End { broken: true })) {
                    tracing::info!("the tile window broke its channel");
                }
                if !self.owner_closed && !self.kill.killed() {
                    self.crashed = true;
                }
                self.ended.store(true, Ordering::SeqCst);
                Err(Interrupt::Gone)
            }
        }
    }

    /// Wait for `work` while the window stays up. `None` when it closes,
    /// is locked or superseded, or the window goes, first.
    async fn while_open<T>(&mut self, work: impl std::future::Future<Output = T>) -> Option<T> {
        tokio::pin!(work);
        loop {
            tokio::select! {
                biased;
                control = self.controls.recv() => match control {
                    Some(Control::Present) => self.send("present".to_owned()),
                    // A wake from the reader: the line itself comes next.
                    Some(Control::Close) if !self.kill.killed() => {}
                    Some(Control::Close) | None => return None,
                },
                line = self.lines.recv() => match self.take_line(line).await {
                    Ok(None) => {}
                    // Nothing else is expected before the tile shows.
                    Ok(Some(text)) => {
                        tracing::info!(verb = text.split(' ').next(), "tile window spoke out of turn");
                        self.crashed = !self.kill.killed();
                        return None;
                    }
                    Err(Interrupt::Gone) => return None,
                },
                done = &mut work => return Some(done),
            }
        }
    }

    async fn wait_opened(&mut self) -> Opened {
        let deadline = tokio::time::sleep(HELPER_STEP);
        tokio::pin!(deadline);
        loop {
            tokio::select! {
                biased;
                control = self.controls.recv() => match control {
                    Some(Control::Present) => self.send("present".to_owned()),
                    Some(Control::Close) if !self.kill.killed() => {}
                    Some(Control::Close) | None => return Opened::Closed,
                },
                line = self.lines.recv() => match self.take_line(line).await {
                    Ok(None) => {}
                    Ok(Some(text)) if text == "opened" => return Opened::Yes,
                    Ok(Some(text)) => {
                        tracing::info!(verb = text.split(' ').next(), "the tile didn't open in its window");
                        return Opened::No;
                    }
                    Err(Interrupt::Gone) => return Opened::Closed,
                },
                () = &mut deadline => return Opened::No,
            }
        }
    }

    /// End the window now. A window that went on its own, unasked, gets the
    /// closed-tile notice on the desktop: nothing ends silently.
    async fn end(mut self) {
        self.ended.store(true, Ordering::SeqCst);
        self.send("close".to_owned());
        self.kill.set(None);
        if let Some(mut child) = self.child.take() {
            child.stop();
            let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
        }
        if self.crashed && !self.kill.killed() {
            self.inner.desk.notify(Notice::Closed);
        }
    }

    /// The reads still to do, with a stale one (from before a reload) dropped.
    fn is_stale(&self, id: u64) -> bool {
        id < self.stale_below.load(Ordering::SeqCst)
    }
}

/// One line, at most `max` bytes. `None` at the end of the stream.
pub(crate) async fn read_bounded_line<R: AsyncBufRead + Unpin + ?Sized>(
    reader: &mut R,
    max: usize,
) -> io::Result<Option<String>> {
    let mut line = Vec::new();
    loop {
        let available = reader.fill_buf().await?;
        if available.is_empty() {
            return if line.is_empty() {
                Ok(None)
            } else {
                Err(io::ErrorKind::UnexpectedEof.into())
            };
        }
        let (taken, done) = match available.iter().position(|&b| b == b'\n') {
            Some(at) => (at + 1, true),
            None => (available.len(), false),
        };
        if line.len() + taken > max + 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        line.extend_from_slice(&available[..taken]);
        reader.consume(taken);
        if done {
            line.pop();
            return String::from_utf8(line)
                .map(Some)
                .map_err(|_| io::ErrorKind::InvalidData.into());
        }
    }
}

// ---------------------------------------------------------------------------
// the relay

struct Relay {
    inner: Arc<Inner>,
    tile_id: String,
    lock: LockRevision,
    /// The package the window shows.
    manifest_cid: String,
    cap: PrivateLinkCapability,
    /// The journal session; `None` once the tile has ended.
    session: Option<String>,
    assoc: crate::upload::CapturedAssociation,
    ended: Arc<AtomicBool>,
    /// The tile went without input behind the lock while a read waited.
    idle_out: bool,
}

/// What the relay does with one `data` read's answer.
#[derive(Debug, PartialEq, Eq)]
enum ReadAnswer {
    Reply(Vec<u8>),
    Error(&'static str),
    /// The journal no longer knows the session: decide by D5.
    SessionGone,
}

/// One `data` answer from the journal, as the tile may see it. `host_action`
/// never reaches the tile; a record link it names is returned separately.
fn read_answer(outcome: &TilesApiOutcome) -> (ReadAnswer, Option<String>) {
    match outcome {
        TilesApiOutcome::Ok { body } => {
            let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
                return (ReadAnswer::Error("denied"), None);
            };
            let record = value
                .get("host_action")
                .filter(|a| a.get("kind").and_then(|k| k.as_str()) == Some("open_record"))
                .and_then(|a| a.get("dashboard_path"))
                .and_then(|p| p.as_str())
                .filter(|p| valid_tile_record_path(p))
                .map(str::to_owned);
            let Some(reply) = value.get("tile_reply") else {
                return (ReadAnswer::Error("denied"), None);
            };
            match serde_json::to_vec(reply) {
                Ok(bytes) if bytes.len() <= MAX_TILE_JSON => (ReadAnswer::Reply(bytes), record),
                _ => (ReadAnswer::Error("denied"), None),
            }
        }
        TilesApiOutcome::Rejected {
            status: 404,
            reason_code,
        } if reason_code.as_deref() == Some("session_not_found") => (ReadAnswer::SessionGone, None),
        TilesApiOutcome::Rejected { .. }
        | TilesApiOutcome::Transport
        | TilesApiOutcome::Forbidden => (ReadAnswer::Error("unavailable"), None),
        TilesApiOutcome::TooLarge | TilesApiOutcome::Invalid => (ReadAnswer::Error("denied"), None),
    }
}

/// What D5 decides when the journal forgets a session.
#[derive(Debug, PartialEq, Eq)]
enum Expiry {
    /// The idle time ran out on an unchanged, unlocked tile: open a new session.
    Reopen,
    /// The lock or tiles changed: close without a word.
    CloseSilently,
    /// The tile changed or is gone, or the journal can't be reached.
    CloseWith(Notice),
}

fn judge_expiry(
    opened_under: &LockRevision,
    opened_manifest: &str,
    status: Option<&crate::tiles::StatusReading>,
    package: &TilesApiOutcome,
    tile_id: &str,
) -> Expiry {
    let Some(status) = status else {
        // Unreachable: the lock can't be checked, so no new session.
        return Expiry::CloseWith(Notice::Offline);
    };
    if !matches!(status.availability, Availability::On { .. })
        || status.lock_revision != *opened_under
    {
        return Expiry::CloseSilently;
    }
    if !lock_is_off(opened_under) {
        // Opened behind the dashboard's lock: Linux never reopens it, since
        // with the journal window closed nothing else would bound it (D5).
        return Expiry::CloseSilently;
    }
    match package {
        TilesApiOutcome::Ok { body } => match parse_package(tile_id, body) {
            Ok(p) if p.manifest_cid == opened_manifest => Expiry::Reopen,
            _ => Expiry::CloseWith(Notice::Closed),
        },
        TilesApiOutcome::Transport => Expiry::CloseWith(Notice::Offline),
        _ => Expiry::CloseWith(Notice::Closed),
    }
}

/// Whether a tile behind the lock has gone without input past its deadline.
fn idle_expired(deadline: tokio::time::Instant, now: tokio::time::Instant) -> bool {
    now >= deadline
}

/// What a periodic status + `/package` check decides for an open tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PollVerdict {
    Keep,
    LockClose,
    Changed,
}

fn package_check_verdict(
    outcome: &TilesApiOutcome,
    tile_id: &str,
    manifest_cid: &str,
) -> PollVerdict {
    match outcome {
        TilesApiOutcome::Forbidden => PollVerdict::LockClose,
        TilesApiOutcome::Rejected {
            status: 404,
            reason_code,
        } if reason_code.as_deref() == Some("tile_not_found") => PollVerdict::Changed,
        TilesApiOutcome::Rejected {
            status: 409,
            reason_code,
        } if reason_code.as_deref() == Some("invalid_state") => PollVerdict::Changed,
        TilesApiOutcome::Ok { body } => {
            let Ok(value) = serde_json::from_slice::<serde_json::Value>(body) else {
                return PollVerdict::Keep;
            };
            let Some(found_id) = value.get("tile_id").and_then(serde_json::Value::as_str) else {
                return PollVerdict::Keep;
            };
            let Some(found_cid) = value
                .get("manifest_cid")
                .and_then(serde_json::Value::as_str)
            else {
                return PollVerdict::Keep;
            };
            if found_id == tile_id
                && crate::tiles::valid_cid(found_cid)
                && found_cid != manifest_cid
            {
                PollVerdict::Changed
            } else {
                PollVerdict::Keep
            }
        }
        _ => PollVerdict::Keep,
    }
}

/// Extract the numeric request id from a well-formed `data <id> <payload>` line.
fn parse_data_id(text: &str) -> Option<u64> {
    let mut fields = text.split(' ');
    match (fields.next(), fields.next(), fields.next(), fields.next()) {
        (Some("data"), Some(id), Some(_), None) => id.parse::<u64>().ok(),
        _ => None,
    }
}

/// How one read went, for the actor.
enum Read {
    Done(Result<Vec<u8>, &'static str>),
    /// Dropped: a close came first.
    Dropped,
}

impl Relay {
    /// The actor: one window message at a time, until the tile closes.
    async fn run(mut self, mut window: Window) {
        let mut ticks = tokio::time::interval(self.inner.status_every);
        ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        ticks.tick().await;
        window.touch();
        let locked = !lock_is_off(&self.lock);
        let mut poll_task: Option<tokio::task::JoinHandle<PollVerdict>> = None;
        let mut deferred_lines = std::collections::VecDeque::<(u64, String)>::new();
        loop {
            let idle = tokio::time::sleep_until(window.idle_deadline());
            let can_drain_deferred = poll_task.is_none()
                && self.session.is_some()
                && !deferred_lines.is_empty()
                && !self.ended.load(Ordering::SeqCst);
            let keep = tokio::select! {
                biased;
                // A continually ready helper queue must not starve revocation.
                // Run the status + package check as a single background task so
                // Present, Close, window shutdown, and LOCKED_IDLE stay responsive,
                // while deferring incoming live data reads until the verdict returns.
                _ = ticks.tick() => {
                    if self.session.is_some() && poll_task.is_none() {
                        poll_task = Some(tokio::spawn(Self::poll_once(
                            self.cap.clone(),
                            self.tile_id.clone(),
                            self.lock.clone(),
                            self.manifest_cid.clone(),
                        )));
                    }
                    true
                }
                verdict = async {
                    match poll_task.as_mut() {
                        Some(handle) => handle.await.unwrap_or_else(|err| {
                            tracing::warn!(%err, "tile status poll task failed; closing tile");
                            PollVerdict::LockClose
                        }),
                        None => std::future::pending().await,
                    }
                }, if poll_task.is_some() => {
                    poll_task = None;
                    match verdict {
                        PollVerdict::Keep => true,
                        PollVerdict::LockClose => {
                            deferred_lines.clear();
                            false
                        }
                        PollVerdict::Changed => {
                            deferred_lines.clear();
                            // Stay in the loop so the sealed window stays visible
                            // with Notice::Closed until the owner closes it.
                            self.end_in_window(&mut window, Some(Notice::Closed)).await;
                            true
                        }
                    }
                }
                control = window.controls.recv() => match control {
                    Some(Control::Present) => {
                        // Picked again: that counts as the owner's input.
                        window.touch();
                        window.send("present".to_owned());
                        true
                    }
                    // A wake from the reader comes with its line; read on.
                    Some(Control::Close) => !window.kill.killed(),
                    None => false,
                },
                // Drain at most one deferred data read per iteration, after due ticks,
                // poll verdicts, and controls, and before newly arriving lines (FIFO).
                () = std::future::ready(()), if can_drain_deferred => {
                    let (_, text) = deferred_lines.pop_front().expect("checked non-empty");
                    let keep = self.on_line(&mut window, &text).await;
                    if self.session.is_none() || self.ended.load(Ordering::SeqCst) {
                        deferred_lines.clear();
                    }
                    keep
                }
                line = window.lines.recv() => match window.take_line(line).await {
                    Ok(None) => {
                        deferred_lines.retain(|(id, _)| !window.is_stale(*id));
                        true
                    }
                    Ok(Some(text))
                        if self.session.is_some()
                            && self.ended.load(Ordering::SeqCst)
                            && parse_data_id(&text).is_some() =>
                    {
                        // Ignore queued data reads ahead of the pending owner-close line.
                        true
                    }
                    Ok(Some(text)) if poll_task.is_some() => {
                        if let Some(id) = parse_data_id(&text) {
                            if !window.is_stale(id) {
                                deferred_lines.retain(|(queued_id, _)| !window.is_stale(*queued_id));
                                if deferred_lines.len() < 128 {
                                    deferred_lines.push_back((id, text));
                                } else {
                                    window.send(format!("reply {id} err unavailable"));
                                }
                            }
                            true
                        } else {
                            // Handle opened, failed, and malformed lines immediately.
                            let keep = self.on_line(&mut window, &text).await;
                            if self.session.is_none() || self.ended.load(Ordering::SeqCst) {
                                if let Some(handle) = poll_task.take() {
                                    handle.abort();
                                }
                                deferred_lines.clear();
                            }
                            keep
                        }
                    }
                    Ok(Some(text)) => {
                        let keep = self.on_line(&mut window, &text).await;
                        if self.session.is_none() || self.ended.load(Ordering::SeqCst) {
                            deferred_lines.clear();
                        }
                        keep
                    }
                    Err(Interrupt::Gone) => false,
                },
                // Behind the lock, nobody touched the tile for LOCKED_IDLE.
                () = idle, if locked => !window.idle_out(),
            };
            if self.idle_out || (locked && window.idle_out()) {
                tracing::info!("tile closed: no input behind the dashboard lock");
                break;
            }
            // A window ended by the daemon goes now, whether or not its
            // process has closed its output yet.
            if !keep
                || window.kill.killed()
                || !self.inner.upload.association_is_current(&self.assoc)
            {
                break;
            }
        }
        if let Some(handle) = poll_task.take() {
            handle.abort();
        }
        self.finish(window).await;
    }

    async fn finish(mut self, window: Window) {
        window.end().await;
        self.close_session().await;
    }

    /// The status + package check while a tile is open (D4). An unreachable
    /// journal keeps the tile: its reads already answer `unavailable`.
    async fn poll_once(
        cap: PrivateLinkCapability,
        tile_id: String,
        lock: LockRevision,
        manifest_cid: String,
    ) -> PollVerdict {
        match cap.tiles_status(crate::tiles::STATUS_REUSE).await {
            None => PollVerdict::Keep,
            Some(reading) => {
                if !matches!(reading.availability, Availability::On { .. })
                    || reading.lock_revision != lock
                {
                    return PollVerdict::LockClose;
                }
                let outcome = cap.tiles_package_get(&tile_id).await;
                package_check_verdict(&outcome, &tile_id, &manifest_cid)
            }
        }
    }

    async fn close_session(&mut self) {
        if let Some(id) = self.session.take() {
            let _ = self.cap.tiles_session_close(&id).await;
        }
    }

    /// One line from the window, not the bar's. `false` ends the tile.
    async fn on_line(&mut self, window: &mut Window, line: &str) -> bool {
        let mut fields = line.split(' ');
        match (fields.next(), fields.next(), fields.next(), fields.next()) {
            (Some("data"), Some(id), Some(payload), None) => {
                let Ok(id) = id.parse::<u64>() else {
                    return false;
                };
                if window.is_stale(id) {
                    // Its host is gone and already answered it `closed`.
                    return true;
                }
                let line = match self.read(window, id, payload).await {
                    Read::Dropped => return !window.kill.killed(),
                    Read::Done(Ok(reply)) => format!("reply {id} ok {}", b64_encode(&reply)),
                    Read::Done(Err(code)) => format!("reply {id} err {code}"),
                };
                window.send(line);
                true
            }
            // A late `opened` after a reload.
            (Some("opened"), None, ..) => true,
            (Some("failed"), ..) => {
                // The reloaded tile didn't come back: say so in its place.
                tracing::info!("the tile window failed after a reload");
                self.end_in_window(window, Some(Notice::Closed)).await;
                true
            }
            _ => {
                tracing::info!("tile window sent something unexpected");
                window.crashed = !window.kill.killed();
                false
            }
        }
    }

    /// Relay one read. The tile's bytes go to the journal unchanged. A plain
    /// read is dropped when a close comes first; a D5 reopen is let finish, so
    /// the session it opens is closed with the tile.
    async fn read(&mut self, window: &mut Window, id: u64, payload: &str) -> Read {
        let Some(body) = b64_decode(payload).filter(|b| b.len() <= MAX_TILE_JSON) else {
            return Read::Done(Err("denied"));
        };
        let Some(session) = self.session.clone() else {
            return Read::Done(Err("closed"));
        };
        let locked = !lock_is_off(&self.lock);
        let outcome = {
            let plain = self.cap.tiles_session_data(&session, body.clone());
            tokio::pin!(plain);
            loop {
                let idle = tokio::time::sleep_until(window.idle_deadline());
                tokio::select! {
                    biased;
                    control = window.controls.recv() => match control {
                        Some(Control::Present) => {
                            window.touch();
                            window.send("present".to_owned());
                        }
                        // A close, or the reader's wake (the window went).
                        Some(Control::Close) | None => return Read::Dropped,
                    },
                    outcome = &mut plain => break outcome,
                    () = idle, if locked => {
                        if window.idle_out() {
                            self.idle_out = true;
                            return Read::Dropped;
                        }
                    }
                }
            }
        };
        let (answer, record) = match read_answer(&outcome) {
            (ReadAnswer::SessionGone, _) => self.after_expiry(window, id, body).await,
            other => other,
        };
        if self.cancelled(window, id) {
            return Read::Dropped;
        }
        if let Some(path) = record {
            // The supervisor may queue this behind a pairing change. Never
            // give it an unconditional path from a retired request.
            let inner = Arc::downgrade(&self.inner);
            let assoc = self.assoc.clone();
            let ended = Arc::clone(&self.ended);
            let kill = Arc::clone(&window.kill);
            let stale = Arc::clone(&window.stale_below);
            let input = Arc::clone(&window.last_input);
            self.inner.desk.open_record(Box::new(move || {
                let inner = inner.upgrade()?;
                if locked {
                    let idle = *inner.locked_idle.lock().unwrap_or_else(|p| p.into_inner());
                    let last = *input.lock().unwrap_or_else(|p| p.into_inner());
                    if idle_expired(last + idle, tokio::time::Instant::now()) {
                        return None;
                    }
                }
                if ended.load(Ordering::SeqCst)
                    || kill.killed()
                    || id < stale.load(Ordering::SeqCst)
                    || inner.upload.is_revoked()
                {
                    return None;
                }
                inner.upload.with_sources_current(&assoc, || path.clone())
            }));
        }
        Read::Done(match answer {
            ReadAnswer::Reply(bytes) => Ok(bytes),
            ReadAnswer::Error(code) => Err(code),
            ReadAnswer::SessionGone => Err("closed"),
        })
    }

    fn cancelled(&self, window: &Window, id: u64) -> bool {
        window.kill.killed()
            || window.is_stale(id)
            || (self.session.is_some() && self.ended.load(Ordering::SeqCst))
            || (!lock_is_off(&self.lock) && window.idle_out())
            || self.inner.upload.is_revoked()
            || !self.inner.upload.association_is_current(&self.assoc)
    }

    /// D5: the journal forgot this tile's session. Reopen once if only the
    /// idle time ran out; otherwise end the tile.
    async fn after_expiry(
        &mut self,
        window: &mut Window,
        id: u64,
        body: Vec<u8>,
    ) -> (ReadAnswer, Option<String>) {
        // The journal already forgot it: nothing to close.
        self.session = None;
        let status = self.cap.request_tiles_status().await;
        let package = self.cap.tiles_package_get(&self.tile_id).await;
        let expiry = judge_expiry(
            &self.lock,
            &self.manifest_cid,
            status.as_ref(),
            &package,
            &self.tile_id,
        );
        let ending = match expiry {
            Expiry::Reopen => match self.cap.tiles_session_open(&self.tile_id).await {
                TilesApiOutcome::Ok { body: opened } => match parse_session(&opened) {
                    Some(session) => {
                        let same = session.manifest_cid == self.manifest_cid;
                        self.session = Some(session.id.clone());
                        if !same {
                            Some(Notice::Closed)
                        } else {
                            match self.cap.request_tiles_status().await {
                                None => Some(Notice::Offline),
                                Some(reading)
                                    if !matches!(reading.availability, Availability::On { .. })
                                        || reading.lock_revision != self.lock =>
                                {
                                    None
                                }
                                Some(_) => {
                                    // A reload keeps the new session but retires the old request.
                                    if self.cancelled(window, id) {
                                        return (ReadAnswer::SessionGone, None);
                                    }
                                    let result = read_answer(
                                        &self.cap.tiles_session_data(&session.id, body).await,
                                    );
                                    if result.0 != ReadAnswer::SessionGone {
                                        return result;
                                    }
                                    self.session = None;
                                    Some(Notice::Closed)
                                }
                            }
                        }
                    }
                    None => Some(Notice::Closed),
                },
                TilesApiOutcome::Transport => Some(Notice::Offline),
                TilesApiOutcome::Rejected { status: 429, .. } => Some(Notice::Busy),
                _ => Some(Notice::Closed),
            },
            Expiry::CloseSilently => None,
            Expiry::CloseWith(notice) => Some(notice),
        };
        self.end_in_window(window, ending).await;
        (ReadAnswer::SessionGone, None)
    }

    /// End the tile: its session closes now. With a line, the window keeps it
    /// in the tile's place until the owner closes it; without, the window goes.
    async fn end_in_window(&mut self, window: &mut Window, notice: Option<Notice>) {
        self.ended.store(true, Ordering::SeqCst);
        self.close_session().await;
        match notice {
            Some(notice) => window.notice(notice),
            None => window.kill.kill(),
        }
    }
}

// ---------------------------------------------------------------------------
// record links

/// A journal path a tile's read may open: `/app/` plus a plain path, with an
/// optional query and fragment. Never a scheme, `//`, `..`, `\` or a control byte.
#[must_use]
pub fn valid_tile_record_path(path: &str) -> bool {
    if path.is_empty() || path.len() > MAX_RECORD_PATH || !path.starts_with("/app/") {
        return false;
    }
    if path
        .bytes()
        .any(|b| b.is_ascii_control() || b == b'\\' || b == b' ' || !b.is_ascii())
    {
        return false;
    }
    let (before_fragment, fragment) = match path.split_once('#') {
        Some((a, f)) => (a, Some(f)),
        None => (path, None),
    };
    let (route, query) = match before_fragment.split_once('?') {
        Some((a, q)) => (a, Some(q)),
        None => (before_fragment, None),
    };
    let route_ok = route
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'.' | b'~' | b'-'))
        && !route.contains("//")
        && !route.split('/').any(|seg| seg == ".." || seg == ".");
    let tail_ok = |t: Option<&str>| {
        t.is_none_or(|t| {
            !t.contains("//") && !t.contains("..") && !t.contains(':') && !t.contains('#')
        })
    };
    route_ok && tail_ok(query) && tail_ok(fragment)
}

// ---------------------------------------------------------------------------
// base64, as GLib reads and writes it (standard alphabet, padded)

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(crate) fn b64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub(crate) fn b64_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let value = |c: u8| B64.iter().position(|&x| x == c).map(|v| v as u32);
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (index, quad) in bytes.chunks(4).enumerate() {
        let last = index == bytes.len() / 4 - 1;
        let pads = quad.iter().rev().take_while(|&&c| c == b'=').count();
        if pads > 2 || (pads > 0 && !last) {
            return None;
        }
        let mut n = 0u32;
        for &c in &quad[..4 - pads] {
            n = (n << 6) | value(c)?;
        }
        n <<= 6 * pads as u32;
        let decoded = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&decoded[..3 - pads]);
    }
    Some(out)
}

#[cfg(test)]
mod tests;
