// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The screenshots source on Linux: the screenshots the owner takes, from the
//! folder they save to, each sent to their journal at the minute it was taken.
//! Only an image the desktop's own screenshot tool marked comes in (`proof`).

mod engine;
mod folder;
pub(crate) mod proof;

pub use engine::{Mode, Span};

use crate::upload::{CapturedAssociation, UploadClient, UploadResult};
use engine::{Delivery, Engine, Outcome, TakenFrom};
use serde::{Deserialize, Serialize};
use solstone_folder_sync::worker::Journal as Transport;
use solstone_folder_sync::worker::{
    self as folder_worker, CapabilityCache, CheckSchedule, Event, Wake,
};
use solstone_folder_sync::worker::{BoxFuture, Capability};
use solstone_vault::SystemClock;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch};

pub const SOURCE: &str = "screenshots";
pub const CAPABILITY: &str = "screenshots";
/// The window binary converts a type the journal refuses. It exits with this
/// when the file can't be decoded.
pub const CONVERT_ARG: &str = "--convert-screenshot";
const LOOK_EVERY: Duration = Duration::from_secs(5);
const IDLE_WAIT: Duration = Duration::from_secs(3600);
const CAPABILITY_RETRY: Duration = Duration::from_secs(60);
const CONVERT_DEADLINE: Duration = Duration::from_secs(120);
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(5);

/// What the app says about the source to its window and its CLI.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct ScreenshotsDocument {
    pub v: u32,
    pub mode: Mode,
    /// It was on before, so the chooser says S17.
    pub returning: bool,
    /// The folder's full path (S22).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// The folder as S4 shows it: `Pictures › Screenshots`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_label: Option<String>,
    /// The folder's own name, the last part of the label (D3, D9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder_name: Option<String>,
    /// The owner chose it, rather than the app finding it.
    pub folder_chosen: bool,
    /// It was there, and isn't now.
    pub folder_gone: bool,
    /// Repeated scans couldn't read the confirmed folder.
    #[serde(default)]
    pub folder_unreadable: bool,
    /// The chooser's frozen count, for this span.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<Count>,
    pub count_failed: bool,
    /// `[done, total]` while what the owner chose is still going in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<[u64; 2]>,
    pub waiting: u64,
    pub cant_come_in: u64,
    pub cant_read: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_checked_ms: Option<i64>,
    /// Whether the paired journal lists the capability; `None` before it's known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub journal_lists: Option<bool>,
    /// The computer is paused.
    pub paused: bool,
    /// A choice the owner made here isn't saved yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub choice_unsaved: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Count {
    pub span: Span,
    pub n: u64,
}

impl ScreenshotsDocument {
    fn encoded(&self) -> String {
        serde_json::to_string(self).expect("a status document always serializes")
    }
}

pub fn decode_document(text: &str) -> Option<ScreenshotsDocument> {
    serde_json::from_str(text)
        .ok()
        .filter(|doc: &ScreenshotsDocument| doc.v == 1)
}

/// Whether screenshots are turned on or mid-setup on disk (`<state_dir>/screenshots/ledger.json`).
/// Used while the daemon is not answering so configured tiles keep their place.
#[must_use]
pub fn configured_on_disk(state_dir: &Path) -> bool {
    #[derive(Deserialize)]
    struct PersistedLedger {
        #[serde(default)]
        mode: Mode,
    }
    std::fs::read(state_dir.join("screenshots").join("ledger.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<PersistedLedger>(&bytes).ok())
        .is_some_and(|ledger| matches!(ledger.mode, Mode::On | Mode::Choosing))
}

/// The state word the tile and page show.
#[must_use]
pub fn word(doc: &ScreenshotsDocument) -> crate::shell_model::StateWord {
    use crate::shell_model::StateWord;
    match doc.mode {
        Mode::NotSetUp | Mode::Choosing => StateWord::ReadyToSetUp,
        Mode::Off => StateWord::Off,
        Mode::On if doc.folder_gone || doc.folder_unreadable => StateWord::NeedsAttention,
        Mode::On if doc.paused => StateWord::Paused,
        Mode::On => StateWord::On,
    }
}

/// The tile's sub-line. `None` where the shared line (off) or nothing shows.
#[must_use]
pub fn tile_line(doc: &ScreenshotsDocument) -> Option<String> {
    use crate::copy::screenshots as copy;
    match doc.mode {
        Mode::NotSetUp | Mode::Choosing => doc.folder.is_some().then(|| copy::s11().to_owned()),
        Mode::Off => None,
        Mode::On if doc.folder_gone => Some(
            doc.folder_name
                .as_deref()
                .map_or_else(|| copy::d9_generic().to_owned(), copy::d9),
        ),
        Mode::On if doc.folder_unreadable => Some(
            doc.folder_name
                .as_deref()
                .map_or_else(|| copy::unreadable_generic().to_owned(), copy::unreadable),
        ),
        Mode::On if doc.paused => Some(copy::s16_computer().to_owned()),
        Mode::On => match doc.progress {
            Some([done, total]) => Some(copy::s5(&group(done), &group(total))),
            None => doc.folder_label.as_deref().map(copy::s4),
        },
    }
}

/// A count with the locale's grouping (`2,618`).
#[must_use]
pub fn group(count: u64) -> String {
    crate::shell_model::grouped(count)
}

/// The folder as the page and tile name it: relative to home, with ` › `.
fn folder_label(folder: &Path, home: &Path) -> String {
    let shown = folder.strip_prefix(home).unwrap_or(folder);
    let parts = shown
        .components()
        .filter_map(|part| match part {
            std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>();
    if parts.is_empty() {
        folder.display().to_string()
    } else {
        parts.join(" › ")
    }
}

/// One screenshot, staged for sending.
pub(crate) struct Upload {
    pub day: String,
    pub segment: String,
    pub file: PathBuf,
    pub meta: crate::upload::ScreenshotMeta,
}

struct LinkTransport {
    client: Arc<UploadClient>,
    asked: Mutex<Option<CapturedAssociation>>,
}

impl Transport for LinkTransport {
    type Upload = Upload;
    type Reply = Option<Outcome>;

    fn capability(&self) -> BoxFuture<'_, Capability> {
        Box::pin(async move {
            *self.asked.lock().unwrap_or_else(|p| p.into_inner()) =
                Some(self.client.capture_association());
            let Some(capability) = self.client.capability() else {
                return Capability::Unknown;
            };
            match capability.system_capabilities().await {
                Ok(listed) if listed.iter().any(|name| name == CAPABILITY) => Capability::Supported,
                Ok(_) => Capability::NotListed,
                Err(_) => Capability::Unknown,
            }
        })
    }

    fn deliver<'a>(&'a self, upload: &'a Upload) -> BoxFuture<'a, Option<Outcome>> {
        Box::pin(async move {
            if !self.client.has_capability() || self.client.is_revoked() {
                return None;
            }
            let result = self
                .client
                .upload_screenshot(&upload.day, &upload.segment, &upload.file, &upload.meta)
                .await;
            Some(outcome_for(&result))
        })
    }

    fn pairing_unchanged(&self) -> BoxFuture<'_, bool> {
        Box::pin(async move {
            self.asked
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .as_ref()
                .is_some_and(|asked| self.client.association_is_current(asked))
        })
    }
}

/// What the contract says to do with each answer.
pub(crate) fn outcome_for(result: &UploadResult) -> Outcome {
    if result.stale_capability {
        return Outcome::Hold;
    }
    if result.success {
        // `ok`, `collision` and `duplicate`: in the journal, never sent again.
        return Outcome::Delivered;
    }
    match (result.status_code, result.reason_code.as_deref()) {
        (_, Some("screenshot_invalid" | "multipart_part_too_large")) => Outcome::CantComeIn,
        // A refused upload; and the 64 MiB part limit, checked before sending.
        (Some(400 | 413), _) => Outcome::CantComeIn,
        // `screenshot_ahead`, `retryable`, `failed`, and the shared pairing answers.
        _ => Outcome::Hold,
    }
}

enum Command {
    TurnOn,
    TurnOff,
    ChooseFolder(PathBuf),
    Count(Span),
    Confirm(Span),
    Retry,
}

/// The running source, as the rest of the app talks to it.
#[derive(Clone, Default)]
pub struct ScreenshotsHandle {
    inner: Option<Arc<HandleInner>>,
}

struct HandleInner {
    commands: mpsc::Sender<(Command, oneshot::Sender<ScreenshotsDocument>)>,
    status: Arc<Mutex<ScreenshotsDocument>>,
    sealed_waiting: Arc<std::sync::atomic::AtomicU64>,
    holds_back: Arc<std::sync::atomic::AtomicBool>,
    has_refused: Arc<std::sync::atomic::AtomicBool>,
    wake: Arc<Wake>,
    stop: Arc<tokio::sync::Notify>,
}

impl ScreenshotsHandle {
    /// Something is kept here that [`Self::sealed_waiting`] leaves out.
    #[must_use]
    pub fn holds_back(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|inner| inner.holds_back.load(std::sync::atomic::Ordering::Acquire))
    }

    /// Refused or unreadable screenshots remain on this computer.
    #[must_use]
    pub fn has_refused(&self) -> bool {
        self.inner
            .as_ref()
            .is_some_and(|inner| inner.has_refused.load(std::sync::atomic::Ordering::Acquire))
    }

    #[must_use]
    pub fn sealed_waiting(&self) -> u64 {
        self.inner.as_ref().map_or(0, |inner| {
            inner
                .sealed_waiting
                .load(std::sync::atomic::Ordering::Acquire)
        })
    }

    #[cfg(test)]
    pub(crate) fn with_document(document: ScreenshotsDocument) -> Self {
        let (commands, _rx) = mpsc::channel(1);
        let sealed = if document.mode == Mode::On
            && document.journal_lists != Some(false)
            && !document.folder_gone
            && !document.folder_unreadable
        {
            document.waiting
        } else {
            0
        };
        let held = (document.mode == Mode::Choosing && document.returning)
            || (matches!(document.mode, Mode::On | Mode::Choosing)
                && sealed == 0
                && document.waiting > 0);
        let refused =
            document.mode != Mode::Off && (document.cant_come_in > 0 || document.cant_read > 0);
        Self {
            inner: Some(Arc::new(HandleInner {
                commands,
                status: Arc::new(Mutex::new(document)),
                sealed_waiting: Arc::new(std::sync::atomic::AtomicU64::new(sealed)),
                holds_back: Arc::new(std::sync::atomic::AtomicBool::new(held)),
                has_refused: Arc::new(std::sync::atomic::AtomicBool::new(refused)),
                wake: Arc::new(Wake::default()),
                stop: Arc::new(tokio::sync::Notify::new()),
            })),
        }
    }

    pub fn state_json(&self) -> String {
        self.inner
            .as_ref()
            .map(|inner| {
                inner
                    .status
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .clone()
            })
            .unwrap_or_else(|| ScreenshotsDocument {
                v: 1,
                ..ScreenshotsDocument::default()
            })
            .encoded()
    }

    async fn call(&self, command: Command) -> String {
        let Some(inner) = &self.inner else {
            return self.state_json();
        };
        let (reply, answer) = oneshot::channel();
        if inner.commands.send((command, reply)).await.is_err() {
            return self.state_json();
        }
        match answer.await {
            Ok(document) => document.encoded(),
            Err(_) => self.state_json(),
        }
    }

    pub async fn turn_on(&self) -> String {
        self.call(Command::TurnOn).await
    }

    pub async fn turn_off(&self) -> String {
        self.call(Command::TurnOff).await
    }

    pub async fn choose_folder(&self, path: String) -> String {
        self.call(Command::ChooseFolder(PathBuf::from(path))).await
    }

    /// Count for the chooser. An unknown span counts the preselected one.
    pub async fn count(&self, span: String) -> String {
        self.call(Command::Count(
            Span::parse(&span).unwrap_or(Span::Last30Days),
        ))
        .await
    }

    pub async fn confirm(&self, span: String) -> String {
        match Span::parse(&span) {
            Some(span) => self.call(Command::Confirm(span)).await,
            None => self.state_json(),
        }
    }

    pub async fn retry(&self) -> String {
        self.call(Command::Retry).await
    }

    /// The owner paired a journal: ask how far back again. Returns at once.
    pub fn restart_setup(&self) {
        let Some(inner) = &self.inner else { return };
        inner.wake.restart();
    }

    pub(crate) async fn shutdown(&self, task: tokio::task::JoinHandle<()>) {
        let Some(inner) = &self.inner else { return };
        inner.stop.notify_one();
        let _ = tokio::time::timeout(SHUTDOWN_TIMEOUT, task).await;
    }
}

/// Start the source's background task.
pub(crate) fn start(
    runtime: &tokio::runtime::Runtime,
    dir: PathBuf,
    client: Arc<UploadClient>,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
    state_dir: PathBuf,
) -> (ScreenshotsHandle, Option<tokio::task::JoinHandle<()>>) {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return (ScreenshotsHandle::default(), None);
    };
    let transport = LinkTransport {
        client,
        asked: Mutex::new(None),
    };
    let places = folder::Places::from_env(home);
    let mut engine = Engine::open(dir.clone(), places, Arc::new(SystemClock));
    engine.set_intake_hook(Arc::new(move |id| {
        crate::source_intake::add_screenshot(&state_dir, id);
    }));
    let (handle, worker) = spawnable(
        engine,
        transport,
        paused,
        dir.join("outbox"),
        Converter::Window,
    );
    let task = runtime.spawn(worker.run());
    (handle, Some(task))
}

/// How a type the journal refuses becomes a PNG.
#[derive(Clone)]
pub(crate) enum Converter {
    /// The window binary beside this one, which carries the desktop's imaging.
    Window,
    #[cfg(test)]
    Fixed(Result<Vec<u8>, ()>),
}

impl Converter {
    fn convert(&self, source: &Path, target: &Path) -> Result<(), ()> {
        match self {
            Self::Window => {
                let window = crate::service::current_executable()
                    .ok()
                    .and_then(|exe| exe.parent().map(|dir| dir.join("solstone-linux-window")))
                    .ok_or(())?;
                let mut command = std::process::Command::new(window);
                command.arg(CONVERT_ARG).arg(source).arg(target);
                match crate::bounded_process::run(&mut command, Some(CONVERT_DEADLINE), 16 * 1024) {
                    Ok(output) if output.status.success() && target.is_file() => Ok(()),
                    Ok(output) => {
                        tracing::warn!(
                            code = ?output.status.code(),
                            "A screenshot couldn't be converted"
                        );
                        Err(())
                    }
                    Err(error) => {
                        tracing::warn!(%error, "A screenshot couldn't be converted");
                        Err(())
                    }
                }
            }
            #[cfg(test)]
            Self::Fixed(result) => {
                let bytes = result.clone()?;
                std::fs::write(target, bytes).map_err(|_| ())
            }
        }
    }
}

fn spawnable<T: Transport<Upload = Upload, Reply = Option<Outcome>>>(
    engine: Engine,
    transport: T,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
    outbox: PathBuf,
    converter: Converter,
) -> (ScreenshotsHandle, Worker<T>) {
    let (commands, receiver) = mpsc::channel(8);
    let status = Arc::new(Mutex::new(ScreenshotsDocument {
        v: 1,
        ..ScreenshotsDocument::default()
    }));
    let sealed_waiting = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let holds_back = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let has_refused = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let wake = Arc::new(Wake::default());
    let stop = Arc::new(tokio::sync::Notify::new());
    let handle = ScreenshotsHandle {
        inner: Some(Arc::new(HandleInner {
            commands,
            status: Arc::clone(&status),
            sealed_waiting: Arc::clone(&sealed_waiting),
            holds_back: Arc::clone(&holds_back),
            has_refused: Arc::clone(&has_refused),
            wake: Arc::clone(&wake),
            stop: Arc::clone(&stop),
        })),
    };
    let worker = Worker {
        engine: Some(engine),
        transport,
        status,
        sealed_waiting,
        holds_back,
        has_refused,
        paused,
        commands: receiver,
        wake,
        stop,
        outbox,
        converter,
        capability: CapabilityCache::default(),
        count_failed: false,
        choice_unsaved: false,
        next_look: CheckSchedule::default(),
        #[cfg(test)]
        turn_count: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
    };
    (handle, worker)
}

struct Worker<T: Transport<Upload = Upload, Reply = Option<Outcome>>> {
    engine: Option<Engine>,
    transport: T,
    status: Arc<Mutex<ScreenshotsDocument>>,
    sealed_waiting: Arc<std::sync::atomic::AtomicU64>,
    holds_back: Arc<std::sync::atomic::AtomicBool>,
    has_refused: Arc<std::sync::atomic::AtomicBool>,
    paused: watch::Receiver<crate::observer::StateSnapshot>,
    commands: mpsc::Receiver<(Command, oneshot::Sender<ScreenshotsDocument>)>,
    wake: Arc<Wake>,
    stop: Arc<tokio::sync::Notify>,
    outbox: PathBuf,
    converter: Converter,
    capability: CapabilityCache,
    count_failed: bool,
    choice_unsaved: bool,
    next_look: CheckSchedule,
    #[cfg(test)]
    turn_count: Arc<std::sync::atomic::AtomicUsize>,
}

impl<T: Transport<Upload = Upload, Reply = Option<Outcome>>> Worker<T> {
    #[cfg(test)]
    fn turn_count(&self) -> Arc<std::sync::atomic::AtomicUsize> {
        Arc::clone(&self.turn_count)
    }
    async fn with_engine<R: Send + 'static>(
        &mut self,
        call: impl FnOnce(&mut Engine) -> R + Send + 'static,
    ) -> Option<R> {
        match folder_worker::with_state(&mut self.engine, call).await {
            Ok(result) => result,
            Err(error) => {
                tracing::error!(%error, "The screenshots source stopped");
                None
            }
        }
    }

    fn paused(&self) -> bool {
        self.paused.borrow().paused
    }

    async fn run(mut self) {
        let paused = self.paused();
        self.with_engine(move |engine| engine.set_paused(paused))
            .await;
        self.publish();
        loop {
            if self.engine.is_none() {
                break;
            }
            if self.wake.take_restart() {
                self.with_engine(Engine::restart_setup).await;
                self.capability.clear();
            }
            while let Ok((command, reply)) = self.commands.try_recv() {
                self.handle(command, reply).await;
            }
            self.save_what_is_owed().await;
            let busy = self.step().await;
            self.publish();
            if self.engine.is_none() {
                break;
            }
            #[cfg(test)]
            self.turn_count
                .fetch_add(1, std::sync::atomic::Ordering::Release);
            let wait = if busy {
                Duration::ZERO
            } else if self.engine.as_ref().is_some_and(Engine::save_failed) {
                LOOK_EVERY
            } else if !self.engine.as_ref().is_some_and(Engine::is_on) {
                IDLE_WAIT
            } else {
                self.next_look.remaining()
            };
            tokio::select! {
                () = self.stop.notified() => break,
                changed = self.paused.changed() => {
                    if changed.is_ok() {
                        let paused = self.paused();
                        self.with_engine(move |engine| engine.set_paused(paused)).await;
                    }
                }
                event = folder_worker::wait(&mut self.commands, &self.wake, wait) => match event {
                    Event::Command((command, reply)) => self.handle(command, reply).await,
                    Event::Closed => break,
                    Event::Wake => {}
                },
            }
        }
        self.finish().await;
    }

    /// A choice made while a send was running still counts.
    async fn finish(&mut self) {
        while let Ok((command, reply)) = self.commands.try_recv() {
            if matches!(
                command,
                Command::TurnOn | Command::TurnOff | Command::ChooseFolder(_)
            ) {
                self.handle(command, reply).await;
            }
        }
        self.save_what_is_owed().await;
    }

    fn document_with_folder(&self, folder: Option<&Path>) -> ScreenshotsDocument {
        let Some(engine) = &self.engine else {
            return ScreenshotsDocument {
                v: 1,
                ..ScreenshotsDocument::default()
            };
        };
        let ledger = engine.ledger();
        let folder_gone = engine.folder_gone_for(folder);
        let folder_unreadable = engine.folder_unreadable_for(folder);
        ScreenshotsDocument {
            v: 1,
            mode: ledger.mode,
            returning: ledger.returning,
            folder_label: folder.map(|folder| folder_label(folder, engine.home())),
            folder_name: folder
                .and_then(Path::file_name)
                .map(|name| name.to_string_lossy().into_owned()),
            folder: folder.map(|folder| folder.display().to_string()),
            folder_chosen: ledger.chosen_folder.is_some(),
            folder_gone: ledger.mode == Mode::On && folder_gone,
            folder_unreadable: ledger.mode == Mode::On && !folder_gone && folder_unreadable,
            count: engine
                .counted()
                .map(|(span, n)| Count { span, n: n as u64 }),
            count_failed: self.count_failed,
            progress: engine
                .progress()
                .map(|(done, total)| [done as u64, total as u64]),
            waiting: engine.waiting() as u64,
            cant_come_in: engine.cant_come_in() as u64,
            cant_read: engine.unreadable() as u64,
            last_checked_ms: ledger.last_checked_ms,
            journal_lists: self.capability.listed(),
            paused: self.paused(),
            choice_unsaved: self.choice_unsaved,
        }
    }

    fn publish(&self) -> ScreenshotsDocument {
        let folder = self.engine.as_ref().and_then(Engine::folder);
        let sealed = self.engine.as_ref().map_or(0, |engine| {
            engine.sealed_waiting_with_folder(self.capability.listed(), folder.as_deref())
        });
        self.sealed_waiting
            .store(sealed, std::sync::atomic::Ordering::Release);
        let held = self.engine.as_ref().is_some_and(|engine| {
            engine.holds_back_with_folder(self.capability.listed(), folder.as_deref())
        });
        self.holds_back
            .store(held, std::sync::atomic::Ordering::Release);
        let refused = self.engine.as_ref().is_some_and(Engine::has_refused);
        self.has_refused
            .store(refused, std::sync::atomic::Ordering::Release);
        let document = self.document_with_folder(folder.as_deref());
        *self.status.lock().unwrap_or_else(|p| p.into_inner()) = document.clone();
        document
    }

    /// Try again to save what couldn't be saved, on or off.
    async fn save_what_is_owed(&mut self) {
        if self.engine.as_ref().is_some_and(Engine::save_failed)
            && let Some(Err(error)) = self.with_engine(Engine::save).await
        {
            tracing::warn!(%error, "Couldn't save the screenshots source");
        }
        self.choice_unsaved &= self.engine.as_ref().is_some_and(Engine::save_failed);
    }

    async fn handle(&mut self, command: Command, reply: oneshot::Sender<ScreenshotsDocument>) {
        let is_choice = !matches!(command, Command::Count(_) | Command::Retry);
        let result = match command {
            Command::TurnOn => self.with_engine(Engine::turn_on).await,
            Command::TurnOff => self.with_engine(Engine::turn_off).await,
            Command::ChooseFolder(path) => {
                self.with_engine(move |engine| engine.choose_folder(path))
                    .await
            }
            Command::Count(span) => {
                let counted = self.with_engine(move |engine| engine.count(span)).await;
                self.count_failed = !matches!(counted, Some(Some(_)));
                Some(Ok(()))
            }
            Command::Confirm(span) => {
                self.count_failed = false;
                let confirmed = self.with_engine(move |engine| engine.confirm(span)).await;
                self.next_look.defer(Duration::ZERO);
                confirmed.map(|result| result.map(|_| ()))
            }
            Command::Retry => self.with_engine(Engine::retry).await,
        };
        if let Some(Err(error)) = result {
            tracing::warn!(%error, "Couldn't save the screenshots source");
            self.choice_unsaved |= is_choice;
        }
        let document = self.publish();
        let _ = reply.send(document);
    }

    /// One turn. True if there's more to send right away.
    async fn step(&mut self) -> bool {
        if !self.engine.as_ref().is_some_and(Engine::is_on) {
            return false;
        }
        if self.next_look.due() {
            self.next_look.defer(LOOK_EVERY);
            if let Some(Err(error)) = self.with_engine(Engine::tick).await {
                tracing::warn!(%error, "Couldn't save the screenshots source");
            }
        }
        if self.paused() || !self.journal_takes_screenshots().await {
            return false;
        }
        self.deliver_one().await
    }

    async fn journal_takes_screenshots(&mut self) -> bool {
        self.capability
            .check(&self.transport, CAPABILITY_RETRY)
            .await
    }

    async fn deliver_one(&mut self) -> bool {
        let Some(delivery) = self.engine.as_ref().and_then(Engine::next_delivery) else {
            return false;
        };
        let outbox = self.outbox.clone();
        let converter = self.converter.clone();
        let staged = tokio::task::spawn_blocking(move || stage(&delivery, &outbox, &converter))
            .await
            .unwrap_or(Staged::Hold);
        let (id, outcome) = match staged {
            Staged::Ready(id, upload) => {
                let outcome = if self.wake.restart_pending() || self.paused() {
                    None
                } else {
                    folder_worker::deliver(&self.transport, &upload, None)
                        .await
                        .flatten()
                };
                let _ = std::fs::remove_file(&upload.file);
                match outcome {
                    Some(outcome) => (id, outcome),
                    None => return false,
                }
            }
            Staged::Done(id, outcome) => (id, outcome),
            Staged::Hold => return false,
        };
        if self.wake.restart_pending() {
            return false;
        }
        let recorded = self
            .with_engine(move |engine| engine.record(&id, outcome))
            .await;
        if let Some(Err(error)) = recorded {
            tracing::warn!(%error, "Couldn't record a screenshot's delivery");
        }
        outcome != Outcome::Hold
    }
}

enum Staged {
    Ready(String, Upload),
    /// Settled without sending.
    Done(String, Outcome),
    Hold,
}

/// Put the screenshot in the outbox as the journal takes it: an accepted type
/// byte for byte, any other converted to PNG. The bytes are checked against what
/// was found, so a file changed since is not sent under its old identity.
fn stage(delivery: &Delivery, outbox: &Path, converter: &Converter) -> Staged {
    let id = delivery.id.clone();
    let Some(extension) = engine::extension_of(&delivery.path) else {
        return Staged::Done(id, Outcome::Gone);
    };
    let original = match solstone_folder_sync::files::read_local(&delivery.path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Staged::Done(id, Outcome::Gone);
        }
        Err(_) => return Staged::Done(id, Outcome::Hold),
    };
    if solstone_folder_sync::files::sha256_hex(&original) != delivery.id {
        return Staged::Done(id, Outcome::Gone);
    }
    if std::fs::create_dir_all(outbox).is_err() {
        return Staged::Hold;
    }
    let accepted = engine::ACCEPTED.contains(&extension.as_str());
    let file = outbox.join(format!(
        "screenshot_screen.{}",
        if accepted { extension.as_str() } else { "png" }
    ));
    let _ = std::fs::remove_file(&file);
    if accepted {
        if crate::private_file::atomic_write_bytes(&file, &original).is_err() {
            return Staged::Hold;
        }
    } else {
        let source = outbox.join(format!("original.{extension}"));
        if crate::private_file::atomic_write_bytes(&source, &original).is_err() {
            return Staged::Hold;
        }
        let converted = converter.convert(&source, &file);
        let _ = std::fs::remove_file(&source);
        if converted.is_err() {
            let _ = std::fs::remove_file(&file);
            return Staged::Done(id, Outcome::CantComeIn);
        }
    }
    let (day, segment, captured_at) = capture_moment(delivery.captured_ms, delivery.offset_s);
    Staged::Ready(
        id,
        Upload {
            day,
            segment,
            file,
            meta: crate::upload::ScreenshotMeta {
                v: 1,
                captured_at,
                taken_from: match delivery.taken_from {
                    TakenFrom::Platform => "platform",
                    TakenFrom::File => "file",
                },
            },
        },
    )
}

/// The envelope's day and `HHMMSS_1`, and `captured_at`, at the capture second in
/// its own offset.
pub(crate) fn capture_moment(captured_ms: i64, offset_s: i32) -> (String, String, String) {
    // An offset of a whole day or more is read as UTC.
    let offset = if offset_s.unsigned_abs() < 86_400 {
        jiff::tz::Offset::from_seconds(offset_s).unwrap_or(jiff::tz::Offset::UTC)
    } else {
        jiff::tz::Offset::UTC
    };
    let instant = jiff::Timestamp::new(captured_ms.div_euclid(1000), 0)
        .unwrap_or(jiff::Timestamp::UNIX_EPOCH);
    let moment = crate::local_time::fixed(instant, offset);
    (
        moment.strftime("%Y%m%d").to_string(),
        moment.strftime("%H%M%S_1").to_string(),
        crate::local_time::rfc3339(&moment, crate::local_time::Precision::Secs, true),
    )
}

#[cfg(test)]
mod tests;
