// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs::File,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
};
use transport::Error;

pub trait Peer: Send + Sync {
    fn current(&self) -> bool;
    fn capability(&self) -> Result<Value, Error>;
    fn post(&self, body: &Value) -> Result<Value, Error>;
    fn changed(&self);
}

pub struct OwnedGrant {
    pub file: File,
    pub length: u64,
    pub relative_name: String,
}

enum Input {
    Files(Vec<OwnedGrant>),
    Folder(crate::discovery::DirectoryGrant),
}

fn key() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed).to_string()
}

impl Input {
    fn kind(&self) -> &'static str {
        if matches!(self, Self::Folder(_)) {
            "folder"
        } else {
            "archives"
        }
    }
    fn tgz(&self) -> bool {
        matches!(self,Self::Files(files) if files.iter().any(|g|worker::is_tgz(&g.relative_name)))
    }
    fn capacity_failure(&self) -> Value {
        json!({"kind":"failed","reason":"limit","can_retry":false,"input_kind":self.kind(),
        "has_tgz":self.tgz(),"received_count":0,"matched_on_receipt":0,"suppressed_at_receipt":0,"left_out_at_receipt":0})
    }
    fn prepare(&self, source: &str) -> Result<Value, Error> {
        match self.preparation(source) {
            Err(Error::Limit) => Ok(self.capacity_failure()),
            other => other,
        }
    }
    fn preparation(&self, source: &str) -> Result<Value, Error> {
        let mut issue = Value::Null;
        let mut items = vec![];
        let mut size = 0u64;
        let mut numbers = BTreeSet::new();
        let mut series = None;
        match self {
            Self::Files(files) => {
                if files.is_empty() {
                    return Err(Error::Scan(ScanError::Incomplete));
                }
                if files.len() > 1024 {
                    return Err(Error::Limit);
                }
                for file in files {
                    let part = worker::part(&file.relative_name, ())?;
                    let tgz = worker::is_tgz(&file.relative_name);
                    if part.number > 1024 {
                        return Err(Error::Limit);
                    }
                    if !numbers.insert(part.number)
                        || part.number == 0
                        || (files.len() > 1 && part.series.is_empty())
                        || series
                            .replace((&file.relative_name, tgz))
                            .is_some_and(|(old, t)| {
                                t != tgz
                                    || worker::part(old, ()).is_ok_and(|p| p.series != part.series)
                            })
                    {
                        issue = json!({"kind":"mixed_series"});
                    }
                    size = size.checked_add(file.length).ok_or(Error::Limit)?;
                    items.push(json!({"id":key(),"display_name":file.relative_name,"size_bytes":file.length,"part_number":part.number,"is_tgz":tgz}));
                }
                if issue.is_null() {
                    let gaps = (1..=*numbers.last().unwrap())
                        .filter(|n| !numbers.contains(n))
                        .collect::<Vec<_>>();
                    if !gaps.is_empty() {
                        issue = json!({"kind":"missing_parts","missing_numbers":gaps})
                    }
                }
            }
            Self::Folder(path) => {
                let name = path
                    .path()
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or(Error::Unsupported)?;
                items.push(json!({"id":key(),"display_name":name,"size_bytes":null,"part_number":null,"is_tgz":false}));
            }
        }
        Ok(
            json!({"kind":"preparing","source":source,"input_kind":self.kind(),"items":items,"total_bytes":matches!(self,Self::Files(_)).then_some(size),"has_tgz":self.tgz(),"unknown_total_parts":matches!(self,Self::Files(_)),"blocking_issue":issue,"can_start_scan":issue.is_null()}),
        )
    }
    fn process(&self, host: &dyn Host) -> Result<(), Error> {
        match self {
            Self::Folder(path) => run_directory(path, host),
            Self::Files(files) => {
                let grants = files
                    .iter()
                    .map(|g| Grant {
                        file: &g.file,
                        length: g.length,
                        relative_name: &g.relative_name,
                    })
                    .collect::<Vec<_>>();
                run(&grants, host)
            }
        }
    }
}

#[derive(Default)]
struct View {
    phase: Value,
    completion: Option<Value>,
    candidates: usize,
    counts: Counts,
    /// What shows is the import whose place is saved, and not a pick or a scan that may be
    /// of something else. Only then does ending it let go of that place.
    owns_place: bool,
    /// The owner ended that import, so it is over however its last request turns out.
    ended: bool,
}

impl View {
    /// What shows with nothing picked or running: the import whose place is saved, if any.
    fn at_rest(store: &Checkpoint) -> Self {
        let phase = match store.load() {
            Ok(Value::Null) => json!({"kind":"idle"}),
            Ok(_) => {
                json!({"kind":"interrupted","stage_before_interrupt":"transferring","reason":"app_restarted","auto_resumes_when_online":false,"can_resume_in_place":false,"can_relocate":true})
            }
            Err(_) => {
                json!({"kind":"failed","reason":"other","can_retry":false,"received_count":null})
            }
        };
        Self {
            owns_place: phase["kind"] != "idle",
            phase,
            ..Self::default()
        }
    }
}

struct Shared {
    peer: Arc<dyn Peer>,
    store: Checkpoint,
    view: Mutex<View>,
    stop: AtomicBool,
    closed: AtomicBool,
}

impl Shared {
    /// The owner's cancel. An import's place goes at once, because the app may quit before
    /// the request it is waiting on returns.
    fn cancel(&self, v: &mut View) {
        self.stop.store(true, Ordering::Release);
        if v.owns_place {
            v.ended = true;
            let _ = self.store.clear();
        }
    }
}

pub struct Controller {
    shared: Arc<Shared>,
    current: Mutex<Current>,
}
#[derive(Default)]
struct Current {
    input: Option<Arc<Input>>,
    worker: Option<JoinHandle<()>>,
}

impl Controller {
    pub fn new(dir: &Path, peer: Arc<dyn Peer>) -> Self {
        let store = Checkpoint::new(dir);
        let shared = Shared {
            peer,
            view: Mutex::new(View::at_rest(&store)),
            store,
            stop: AtomicBool::new(false),
            closed: AtomicBool::new(false),
        };
        Self {
            shared: Arc::new(shared),
            current: Mutex::new(Current::default()),
        }
    }
    pub fn storage_ready(&self) -> bool {
        self.shared.store.available()
    }
    pub fn state(&self) -> Value {
        self.shared.view.lock().unwrap().phase.clone()
    }
    fn update(
        &self,
        change: impl FnOnce(&mut Current, &mut View) -> Result<(), Error>,
    ) -> Result<(), Error> {
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(Error::Unavailable);
        }
        let mut current = self.current.try_lock().map_err(|_| Error::Conflict)?;
        if self.shared.closed.load(Ordering::Acquire) {
            return Err(Error::Unavailable);
        }
        let mut view = self.shared.view.lock().unwrap();
        change(&mut current, &mut view)?;
        drop(view);
        drop(current);
        self.shared.peer.changed();
        Ok(())
    }
    fn replace(&self, input: Input, source: &str) -> Result<(), Error> {
        if !matches!(source, "manual" | "drop" | "discovery") {
            return Err(Error::InvalidReply);
        }
        let phase = input.prepare(source)?;
        self.update(|c, v| {
            c.idle()?;
            c.input = (phase["kind"] == "preparing").then(|| Arc::new(input));
            *v = View {
                phase,
                ..View::default()
            };
            Ok(())
        })
    }
    /// A refused choice invalidates the entire unconfirmed set, including
    /// parts from an earlier successful picker. A cancelled dialog never calls this.
    pub fn reject_pick(&self, action: &str, over_limit: bool) -> Result<(), Error> {
        let (kind, issue) = match action {
            "pick_folder" => ("folder", "unsupported_location"),
            "pick_archives" | "pick_export" | "add_more_parts" | "relocate_export" => (
                "archives",
                if over_limit {
                    "picker_limit"
                } else {
                    "unreadable_input"
                },
            ),
            _ => return Err(Error::InvalidReply),
        };
        self.update(|c, v| {
            c.idle()?;
            c.input = None;
            *v = View {
                phase: json!({"kind":"preparing","source":"manual","input_kind":kind,
                    "items":[],"total_bytes":null,"has_tgz":false,"unknown_total_parts":false,
                    "blocking_issue":{"kind":issue},"can_start_scan":false}),
                ..View::default()
            };
            Ok(())
        })
    }

    /// Prepare exactly one native picker result without starting a scan.
    pub fn pick(&self, action: &str, paths: &[PathBuf]) -> Result<(), Error> {
        if paths.is_empty() {
            return Ok(());
        }
        if paths.len() > 128 {
            return self.reject_pick(action, true);
        }
        if action == "pick_folder" {
            let [path] = paths else {
                return self.reject_pick(action, false);
            };
            if std::env::home_dir().is_none_or(|home| home.starts_with(path)) {
                return self.reject_pick(action, false);
            }
            let Ok(grant) = crate::discovery::DirectoryGrant::open(path) else {
                return self.reject_pick(action, false);
            };
            return match self.prepare_directory(grant, "manual") {
                Err(Error::Changed | Error::Unsupported) => self.reject_pick(action, false),
                result => result,
            };
        }
        if !matches!(
            action,
            "pick_archives" | "pick_export" | "add_more_parts" | "relocate_export"
        ) {
            return Err(Error::InvalidReply);
        }
        let mut files = Vec::with_capacity(paths.len());
        for path in paths {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                return self.reject_pick(action, false);
            };
            let Ok(file) = crate::discovery::open_archive(path) else {
                return self.reject_pick(action, false);
            };
            let Ok(meta) = file.metadata() else {
                return self.reject_pick(action, false);
            };
            files.push(OwnedGrant {
                file,
                length: meta.len(),
                relative_name: name.into(),
            });
        }
        let result = if action == "add_more_parts" {
            self.add(files)
        } else {
            self.prepare(files, "manual")
        };
        match result {
            Err(Error::Unsupported | Error::Scan(_)) => self.reject_pick(action, false),
            other => other,
        }
    }
    pub fn prepare(&self, files: Vec<OwnedGrant>, source: &str) -> Result<(), Error> {
        self.replace(Input::Files(files), source)
    }
    pub fn prepare_directory(
        &self,
        root: crate::discovery::DirectoryGrant,
        source: &str,
    ) -> Result<(), Error> {
        if !root.current() {
            return Err(Error::Changed);
        }
        self.replace(Input::Folder(root), source)
    }
    pub fn add(&self, files: Vec<OwnedGrant>) -> Result<(), Error> {
        self.update(|c, v| {
            let source = v.phase["source"].as_str().ok_or(Error::Conflict)?;
            let input = c.files()?;
            let Input::Files(existing) = input else {
                return Err(Error::Conflict);
            };
            let previous = existing.len();
            existing.extend(files);
            match input.prepare(source) {
                Ok(phase) => {
                    if phase["kind"] == "failed" {
                        c.input = None;
                    }
                    v.phase = phase
                }
                Err(e) => {
                    if let Input::Files(f) = input {
                        f.truncate(previous)
                    }
                    return Err(e);
                }
            }
            Ok(())
        })
    }
    pub fn action(&self, action: &str, id: &str) -> Result<(), Error> {
        self.update(|c, v| {
            let phase = v.phase["kind"].as_str().unwrap_or("");
            match action {
                "remove_input_item" if phase == "preparing" => {
                    let i = v.phase["items"]
                        .as_array()
                        .and_then(|a| a.iter().position(|item| item["id"] == id))
                        .ok_or(Error::Conflict)?;
                    let input = c.files()?;
                    if let Input::Files(files) = input
                        && files.len() > 1
                    {
                        files.remove(i);
                        v.phase =
                            input.prepare(v.phase["source"].as_str().ok_or(Error::Conflict)?)?;
                    } else {
                        c.input = None;
                        *v = View::at_rest(&self.shared.store);
                    }
                }
                "cancel_run"
                    if matches!(phase, "scanning" | "ready_to_review" | "transferring") =>
                {
                    self.shared.cancel(v);
                }
                "dismiss_run"
                    if matches!(
                        phase,
                        "completed" | "cancelled" | "failed" | "interrupted" | "preparing"
                    ) =>
                {
                    c.idle()?;
                    if v.owns_place {
                        self.shared.store.clear()?;
                    }
                    c.input = None;
                    *v = View::at_rest(&self.shared.store);
                }
                "start_scan" if phase == "preparing" && v.phase["can_start_scan"] == true => {
                    self.start(c, v)?
                }
                "rescan_to_resume" if matches!(phase, "interrupted" | "cancelled") => {
                    self.start(c, v)?
                }
                "retry_run" if phase == "failed" && v.phase["can_retry"] == true => {
                    self.start(c, v)?
                }
                _ => return Err(Error::Conflict),
            }
            Ok(())
        })
    }

    fn start(&self, c: &mut Current, v: &mut View) -> Result<(), Error> {
        c.idle()?;
        let input = c.input.clone().ok_or(Error::Conflict)?;
        let shared = self.shared.clone();
        shared.stop.store(false, Ordering::Release);
        let start = json!({"kind":"scanning","stage":"reading_local","input_kind":input.kind(),"has_tgz":input.tgz(),"parts_done":0,"parts_total":v.phase["items"].as_array().map_or(0,Vec::len),"items_checked":0,"photos_found":0,"can_cancel":true});
        let worker = thread::Builder::new()
            .name("photo-import".into())
            .spawn(move || {
                let worker = Worker {
                    state: &shared,
                    input: &input,
                    id: key(),
                };
                let result = input.process(&worker);
                worker.finish(result);
            })
            .map_err(|_| Error::Unavailable)?;
        c.worker = Some(worker);
        *v = View {
            phase: start,
            ..View::default()
        };
        Ok(())
    }

    fn stop(&self) -> Result<(), Error> {
        self.shared.closed.store(true, Ordering::Release);
        let mut c = self.current.lock().unwrap();
        self.shared.stop.store(true, Ordering::Release);
        let worker = c.worker.take();
        c.input = None;
        drop(c);
        if let Some(worker) = worker {
            worker.join().map_err(|_| Error::Unavailable)?;
        }
        self.shared.view.lock().unwrap().phase = json!({"kind":"idle"});
        Ok(())
    }
    pub fn clear(&self) -> Result<(), Error> {
        let result = self.stop();
        result.and(self.shared.store.clear())
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

impl Current {
    fn idle(&mut self) -> Result<(), Error> {
        if self.worker.as_ref().is_some_and(|w| !w.is_finished()) {
            return Err(Error::Conflict);
        }
        if let Some(w) = self.worker.take() {
            w.join().map_err(|_| Error::Unavailable)?
        }
        Ok(())
    }
    fn files(&mut self) -> Result<&mut Input, Error> {
        self.idle()?;
        self.input
            .as_mut()
            .and_then(Arc::get_mut)
            .ok_or(Error::Conflict)
    }
}

struct Worker<'a> {
    state: &'a Shared,
    input: &'a Input,
    id: String,
}

impl Worker<'_> {
    fn present(&self, msg: &Value) -> Result<Value, Error> {
        let s = &msg["state"];
        let mut v = self.state.view.lock().unwrap();
        if let Some(local) = s.get("local") {
            v.counts = serde_json::from_value(local.clone()).map_err(|_| Error::InvalidReply)?;
        }
        if let Some(n) = s["scanned_total"].as_u64() {
            v.candidates = n as usize
        }
        let phase = match s["kind"].as_str() {
            Some("scanning") => {
                let mut scan = v.phase.clone();
                scan["stage"] = s["stage"].clone();
                if let Some(n) = s.get("parts_total") {
                    scan["parts_total"] = n.clone();
                }
                if let Some(n) = s.get("photos_found") {
                    scan["items_checked"] = json!(
                        v.counts
                            .checked(n.as_u64().ok_or(Error::InvalidReply)? as usize)
                    );
                    scan["photos_found"] = n.clone();
                    scan["parts_done"] = scan["parts_total"].clone();
                }
                scan["unsupported_format_skipped"] = json!(v.counts.unsupported);
                scan["unreadable_skipped"] = json!(v.counts.unreadable);
                scan
            }
            Some("ready_to_review") => json!({
                "kind":"ready_to_review","review_id":s["review_id"],"input_kind":self.input.kind(),
                "has_tgz":self.input.tgz(),"can_cancel":true,"import_id":s["import_id"],
                "received_count":s["received"],"matched_on_receipt":s["linked"],"suppressed_at_receipt":s["suppressed_at_receipt"],
                "left_out_at_receipt":s["left_out"]
            }),
            Some(kind @ ("sending" | "completed")) => json!({
                "kind":if kind=="sending"{"transferring"}else{"completed"},
                "run_id":self.id,"has_tgz":self.input.tgz(),"chosen_total":s["selected_count"],
                "received_count":s["received"],"matched_on_receipt":s["linked"],"suppressed_at_receipt":s["suppressed_at_receipt"],
                "pending_to_deliver":s["pending_to_deliver"],"left_out_at_receipt":s["left_out"],"can_cancel":kind=="sending",
                "skipped_unreadable":v.counts.unreadable,"skipped_unsupported_format":v.counts.unsupported,
                "locally_collapsed_copies":v.counts.duplicates,"scanned_total":v.counts.checked(v.candidates),
                "left_out_total":v.candidates.saturating_sub(s["selected_count"].as_u64().unwrap_or_default() as usize),
                "import_id":s["import_id"]
            }),
            _ => return Err(Error::InvalidReply),
        };
        if phase["kind"] == "completed" {
            v.completion = Some(phase);
            return Ok(Value::Null);
        }
        // A scan of anything but the saved import never gets this far. One the owner has
        // already cancelled is still a cancelled scan.
        if phase["kind"] != "scanning" && !self.state.stop.load(Ordering::Acquire) {
            v.owns_place = true;
        }
        v.phase = phase;
        drop(v);
        self.state.peer.changed();
        Ok(Value::Null)
    }

    fn finish(&self, result: Result<(), Error>) {
        let mut v = self.state.view.lock().unwrap();
        let result = result.map_err(|e| if v.ended { Error::Cancelled } else { e });
        let last = &v.phase;
        let stage = match last["kind"].as_str() {
            Some("ready_to_review") => "selection",
            Some("transferring") => "transferring",
            _ => "scanning",
        };
        let mut phase = match result {
            Ok(()) => v
                .completion
                .take()
                .unwrap_or_else(|| json!({"kind":"failed","reason":"other","can_retry":false})),
            Err(Error::Cancelled) => json!({"kind":"cancelled","stage_before_cancel":stage}),
            Err(Error::Limit) => self.input.capacity_failure(),
            Err(e)
                if (stage == "transferring" && !matches!(e, Error::Scan(_)))
                    || matches!(
                        e,
                        Error::Expired | Error::Unavailable | Error::Changed | Error::Conflict
                    ) =>
            {
                let reason = match e {
                    Error::Changed => "source_changed",
                    Error::Unavailable => "journal_offline",
                    _ => "journal_error",
                };
                json!({
                    "kind":"interrupted", "reason":reason,
                    "stage_before_interrupt":if stage=="transferring"{stage}else{"scanning"},
                    "chosen_total":last["chosen_total"], "remaining_count":last["pending_to_deliver"],
                    "auto_resumes_when_online":false, "can_resume_in_place":e!=Error::Changed, "can_relocate":true
                })
            }
            Err(e) => {
                let reason = match e {
                    Error::Unsupported => "journal_unsupported",
                    Error::Scan(ScanError::NoPhotos) => "no_photos",
                    Error::Scan(_) => "unreadable_archive",
                    Error::InvalidReply => "selection_failed",
                    _ => "other",
                };
                json!({"kind":"failed","reason":reason,"can_retry":false})
            }
        };
        if phase["kind"] == "failed" {
            phase["input_kind"] = json!(self.input.kind());
        }
        if result.is_err() {
            for key in [
                "received_count",
                "matched_on_receipt",
                "suppressed_at_receipt",
                "left_out_at_receipt",
            ] {
                phase[key] = v.phase.get(key).cloned().unwrap_or_else(|| {
                    if matches!(self.state.store.load(), Ok(Value::Null)) {
                        json!(0)
                    } else {
                        Value::Null
                    }
                });
            }
            phase["import_id"] = v.phase["import_id"].clone();
        }
        // A failure, or a scan said not to have finished, is only closed. The import it was
        // part of is still paused.
        v.owns_place &= phase["kind"] == "interrupted"
            && (phase["stage_before_interrupt"] != "scanning"
                || phase["reason"] != "journal_offline");
        v.phase = phase;
        if result == Err(Error::Cancelled) {
            // The owner ended the import itself, here or in the journal, so it doesn't come
            // back as paused, even if its place was being saved just then. Cancelling a scan,
            // quitting or losing this journal ends nothing.
            if v.ended {
                let _ = self.state.store.clear();
            }
            let left = View::at_rest(&self.state.store);
            if left.owns_place {
                *v = left;
            }
        }
        drop(v);
        if !self.state.closed.load(Ordering::Acquire) {
            self.state.peer.changed()
        }
    }
}

impl Host for Worker<'_> {
    fn cancelled(&self) -> bool {
        self.state.stop.load(Ordering::Acquire) || !self.state.peer.current()
    }
    fn request(&self, msg: Value) -> Result<Value, Error> {
        let peer = &self.state.peer;
        if !peer.current() {
            return Err(Error::Unavailable);
        }
        match msg["op"].as_str() {
            Some("prepare") => {
                let capability = peer.capability()?;
                if self.cancelled() {
                    return Err(Error::Cancelled);
                }
                Ok(json!({"capability":capability,"resume":self.state.store.load()?}))
            }
            Some("post") => {
                let body = &msg["body"];
                if body["action"]["op"] != "cancel" && self.cancelled() {
                    return Err(Error::Cancelled);
                }
                let reply = peer.post(body)?;
                if !peer.current() {
                    return Err(Error::Unavailable);
                }
                // The owner's cancel in the journal is the same as one here.
                if reply["review"] == "cancelled" {
                    self.state.cancel(&mut self.state.view.lock().unwrap());
                }
                Ok(reply)
            }
            Some("checkpoint") => {
                if self.cancelled() && !msg["value"].is_null() {
                    return Err(Error::Cancelled);
                }
                self.state.store.save(&msg["value"])?;
                Ok(Value::Null)
            }
            Some("progress") => self.present(&msg),
            _ => Err(Error::InvalidReply),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::picture;
    use super::*;
    use std::{sync::mpsc, time::Duration};
    struct Stub;
    impl Peer for Stub {
        fn current(&self) -> bool {
            true
        }
        fn capability(&self) -> Result<Value, Error> {
            unreachable!()
        }
        fn post(&self, _: &Value) -> Result<Value, Error> {
            unreachable!()
        }
        fn changed(&self) {}
    }
    /// A journal that waits at one step for the test to go on.
    struct Paced {
        stop_at: Mutex<&'static str>,
        reached: Mutex<mpsc::Sender<()>>,
        go_on: Mutex<mpsc::Receiver<()>>,
        reviews: AtomicU64,
        resumed: AtomicBool,
        cancels_review: AtomicBool,
        /// The step whose answer never comes back.
        loses: Mutex<&'static str>,
        current: AtomicBool,
    }
    impl Paced {
        fn step(&self, op: &str) {
            if *self.stop_at.lock().unwrap() == op {
                self.reached.lock().unwrap().send(()).unwrap();
                let go_on = self.go_on.lock().unwrap();
                go_on.recv_timeout(Duration::from_secs(10)).unwrap();
            }
        }
    }
    impl Peer for Paced {
        fn current(&self) -> bool {
            self.current.load(Ordering::Acquire)
        }
        fn capability(&self) -> Result<Value, Error> {
            self.step("capability");
            Ok(json!({"version":2,"mode":"in_place","review":"dashboard"}))
        }
        fn post(&self, body: &Value) -> Result<Value, Error> {
            let op = body["action"]["op"].as_str().unwrap();
            self.step(op);
            if *self.loses.lock().unwrap() == op {
                return Err(Error::Unavailable);
            }
            Ok(match op {
                "start" => {
                    self.resumed
                        .store(!body["run"].is_null(), Ordering::Release);
                    let review = self.reviews.fetch_add(1, Ordering::AcqRel);
                    json!({"review_id":format!("{review:064x}"),"run":"a".repeat(64)})
                }
                "batch" => json!({"next":1}),
                "cancel" => json!({"cancelled":true}),
                "status" if self.cancels_review.load(Ordering::Acquire) => {
                    json!({"review":"cancelled"})
                }
                "copy" => json!({"ordinal":0,"result":"received"}),
                _ => {
                    let is_done = op == "finish";
                    let is_named = is_done || op == "claim" || self.resumed.load(Ordering::Acquire);
                    json!({"review":"approved","selected":1,"days":1,
                        "pending":if is_done { vec![] } else { vec![0] },
                        "import_id":is_named.then_some("20260101_120000"),"complete":is_done,
                        "received":usize::from(is_done),"linked":0,"left_out":0,"suppressed":0})
                }
            })
        }
        fn changed(&self) {}
    }

    /// The app started again with one import paused partway, and its export still there.
    struct Paused {
        dir: tempfile::TempDir,
        peer: Arc<Paced>,
        controller: Controller,
        reached: mpsc::Receiver<()>,
        go_on: mpsc::Sender<()>,
    }
    impl Paused {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let photo =
                |red| crate::tests::sample_zip("Takeout/Google Photos/a.jpg", &picture(red));
            for (name, data) in [
                ("paused.zip", photo(19)),
                ("other.zip", photo(200)),
                ("damaged.zip", b"damaged".to_vec()),
            ] {
                std::fs::write(dir.path().join(name), data).unwrap();
            }
            std::fs::create_dir(dir.path().join("private")).unwrap();
            let (at, reached) = mpsc::channel();
            let (go_on, wait) = mpsc::channel();
            let peer = Arc::new(Paced {
                stop_at: Mutex::new(""),
                reached: Mutex::new(at),
                go_on: Mutex::new(wait),
                reviews: AtomicU64::new(0),
                resumed: AtomicBool::new(false),
                cancels_review: AtomicBool::new(false),
                loses: Mutex::new("copy"),
                current: AtomicBool::new(true),
            });
            let controller = Controller::new(&dir.path().join("private"), peer.clone());
            let mut paused = Self {
                dir,
                peer,
                controller,
                reached,
                go_on,
            };
            paused.scan("paused.zip");
            assert_eq!(paused.settled()["stage_before_interrupt"], "transferring");
            paused.lose("");
            paused.restart();
            assert!(paused.is_paused());
            paused
        }
        fn restart(&mut self) {
            self.controller = Controller::new(&self.dir.path().join("private"), self.peer.clone());
        }
        fn pick(&self, name: &str) {
            let file = File::open(self.dir.path().join(name)).unwrap();
            let length = file.metadata().unwrap().len();
            let relative_name = name.into();
            let grant = OwnedGrant {
                file,
                length,
                relative_name,
            };
            self.controller.prepare(vec![grant], "manual").unwrap();
        }
        fn lose(&self, step: &'static str) {
            *self.peer.loses.lock().unwrap() = step;
        }
        fn act(&self, action: &str) {
            self.controller.action(action, "").unwrap();
        }
        fn scan(&self, name: &str) {
            self.pick(name);
            self.act("start_scan");
        }
        fn scan_to(&self, name: &str, step: &'static str) {
            *self.peer.stop_at.lock().unwrap() = step;
            self.scan(name);
            self.reached.recv_timeout(Duration::from_secs(10)).unwrap();
            *self.peer.stop_at.lock().unwrap() = "";
        }
        /// Scan, and do something while the journal is at `step`.
        fn scan_until(&self, name: &str, step: &'static str, then: impl FnOnce()) -> Value {
            self.scan_to(name, step);
            then();
            self.go_on.send(()).unwrap();
            self.settled()
        }
        /// Quit while a request waits, which then returns.
        fn quit(&self) {
            let (controller, shared) = (&self.controller, &self.controller.shared);
            thread::scope(|scope| {
                scope.spawn(|| controller.stop().unwrap());
                while !shared.closed.load(Ordering::Acquire) || !shared.stop.load(Ordering::Acquire)
                {
                    thread::yield_now();
                }
                self.go_on.send(()).unwrap();
            });
        }
        /// Lose the journal at a step of the import. The card says the scan didn't finish,
        /// and has only "dismiss" to close it.
        fn lose_at(&self, step: &'static str) {
            self.lose(step);
            self.scan("paused.zip");
            let shown = self.settled();
            assert_eq!(shown["stage_before_interrupt"], "scanning", "{shown}");
            assert_eq!(shown["reason"], "journal_offline", "{shown}");
            assert!(!self.place().is_null());
            self.lose("");
            self.act("dismiss_run");
        }
        /// What shows once the scan or import is over.
        fn settled(&self) -> Value {
            let worker = self.controller.current.lock().unwrap().worker.take();
            worker.unwrap().join().unwrap();
            self.controller.state()
        }
        fn place(&self) -> Value {
            let store = Checkpoint::new(&self.dir.path().join("private"));
            store.load().unwrap()
        }
        /// The paused card shows, as it does when the app starts.
        fn is_paused(&self) -> bool {
            let fresh = Controller::new(&self.dir.path().join("private"), self.peer.clone());
            let shown = self.controller.state();
            !self.place().is_null() && shown["reason"] == "app_restarted" && shown == fresh.state()
        }
    }

    #[test]
    fn a_pick_or_scan_the_owner_ends_leaves_the_paused_import() {
        type End = fn(&Paused);
        let ways: [(&str, End); 12] = [
            ("another export's scan is cancelled", |p| {
                p.scan_until("other.zip", "capability", || p.act("cancel_run"));
            }),
            ("its own scan is cancelled", |p| {
                p.scan_until("paused.zip", "capability", || p.act("cancel_run"));
            }),
            ("its own scan is cancelled as it ends", |p| {
                p.scan_until("paused.zip", "seal", || p.act("cancel_run"));
            }),
            ("a pick is cancelled", |p| {
                p.pick("other.zip");
                p.act("dismiss_run");
            }),
            ("a pick is removed", |p| {
                p.pick("other.zip");
                let id = p.controller.state()["items"][0]["id"].clone();
                let id = id.as_str().unwrap();
                p.controller.action("remove_input_item", id).unwrap();
            }),
            ("a refused pick is closed", |p| {
                p.controller.reject_pick("pick_archives", true).unwrap();
                p.act("dismiss_run");
            }),
            ("another export is scanned to the end", |p| {
                p.scan("other.zip");
                let shown = p.settled();
                assert_eq!(shown["reason"], "source_changed", "{shown}");
                p.act("dismiss_run");
            }),
            ("a failed scan is closed", |p| {
                p.scan("damaged.zip");
                let shown = p.settled();
                assert_eq!(shown["kind"], "failed", "{shown}");
                p.act("dismiss_run");
            }),
            ("the journal goes away while it is scanned", |p| {
                p.scan_until("paused.zip", "capability", || {
                    p.peer.current.store(false, Ordering::Release);
                });
                p.peer.current.store(true, Ordering::Release);
                if !p.is_paused() {
                    p.act("dismiss_run");
                }
            }),
            ("the journal is lost at its review", |p| p.lose_at("status")),
            ("the journal is lost as it resumes", |p| p.lose_at("claim")),
            ("the journal is lost as a new import begins", |p| {
                p.act("dismiss_run");
                assert!(p.place().is_null());
                p.lose_at("claim");
            }),
        ];
        for (way, end) in ways {
            let mut paused = Paused::new();
            end(&paused);
            assert!(paused.is_paused(), "{way}: {}", paused.controller.state());

            // And it can still be finished.
            paused.restart();
            paused.scan("paused.zip");
            assert_eq!(paused.settled()["kind"], "completed", "{way}");
            assert!(paused.place().is_null(), "{way}");
        }
    }

    #[test]
    fn an_import_the_owner_ends_is_gone_after_a_restart_too() {
        type End = fn(&Paused) -> Value;
        let ways: [(&str, &str, End); 7] = [
            ("its paused card", "interrupted", |p| p.controller.state()),
            ("cancelled at its review", "cancelled", |p| {
                p.scan_until("paused.zip", "status", || p.act("cancel_run"))
            }),
            ("cancelled partway", "cancelled", |p| {
                p.scan_until("paused.zip", "copy", || p.act("cancel_run"))
            }),
            ("cancelled at a review that is lost", "cancelled", |p| {
                p.lose("status");
                p.scan_until("paused.zip", "status", || p.act("cancel_run"))
            }),
            ("cancelled at a copy that is lost", "cancelled", |p| {
                p.lose("copy");
                p.scan_until("paused.zip", "copy", || p.act("cancel_run"))
            }),
            ("cancelled in the journal", "cancelled", |p| {
                p.peer.cancels_review.store(true, Ordering::Release);
                p.scan("paused.zip");
                p.settled()
            }),
            ("its card when the journal is lost", "interrupted", |p| {
                p.lose("copy");
                p.scan("paused.zip");
                p.settled()
            }),
        ];
        for (way, kind, end) in ways {
            let mut paused = Paused::new();
            let shown = end(&paused);
            assert_eq!(shown["kind"], kind, "{way}: {shown}");
            assert_eq!(paused.place().is_null(), kind == "cancelled", "{way}");
            paused.act("dismiss_run");
            assert!(paused.place().is_null(), "{way}");
            assert_eq!(paused.controller.state()["kind"], "idle", "{way}");
            paused.restart();
            assert_eq!(paused.controller.state()["kind"], "idle", "{way}");
        }
    }

    #[test]
    fn an_import_stays_paused_when_the_app_quits_or_loses_its_journal() {
        let mut paused = Paused::new();
        // Quitting stops a transfer the same way a cancel does.
        paused.scan_to("paused.zip", "copy");
        paused.quit();
        assert!(!paused.place().is_null());
        paused.restart();
        assert!(paused.is_paused());

        paused.scan_until("paused.zip", "copy", || {
            paused.peer.current.store(false, Ordering::Release);
        });
        assert!(!paused.place().is_null());
        paused.peer.current.store(true, Ordering::Release);
        paused.restart();
        assert!(paused.is_paused());
    }

    #[test]
    fn an_import_the_owner_ends_just_before_quitting_is_gone() {
        for lost in ["", "copy"] {
            let mut paused = Paused::new();
            paused.lose(lost);
            paused.scan_to("paused.zip", "copy");
            paused.act("cancel_run");
            // The system may not wait for the request, so nothing is left to do after it.
            assert!(paused.place().is_null());
            paused.quit();
            assert!(paused.place().is_null());
            paused.restart();
            assert_eq!(paused.controller.state()["kind"], "idle");
        }
    }

    #[test]
    fn an_import_the_owner_ends_while_its_place_is_saved_is_gone() {
        let paused = Paused::new();
        let input = Input::Files(vec![]);
        let worker = Worker {
            state: &paused.controller.shared,
            input: &input,
            id: key(),
        };
        let place = paused.place();
        worker
            .present(&json!({"state":{"kind":"ready_to_review"}}))
            .unwrap();
        paused.act("cancel_run");
        paused.controller.shared.store.save(&place).unwrap();
        worker.finish(Err(Error::Cancelled));
        assert!(paused.place().is_null());
        assert_eq!(paused.controller.state()["kind"], "cancelled");
    }

    #[test]
    fn a_damaged_place_can_be_closed() {
        let mut paused = Paused::new();
        let name = paused.dir.path().join("private/takeout-photos.json");
        std::fs::write(&name, b"{").unwrap();
        paused.restart();
        assert_eq!(paused.controller.state()["reason"], "other");
        // Nothing can be brought in over it, and closing that leads back to it.
        paused.scan("other.zip");
        assert_eq!(paused.settled()["kind"], "failed");
        paused.act("dismiss_run");
        assert_eq!(paused.controller.state()["reason"], "other");
        paused.act("dismiss_run");
        assert_eq!(paused.controller.state()["kind"], "idle");
        assert!(paused.place().is_null());
    }

    #[test]
    fn partial_run_preserves_all_acknowledged_dispositions() {
        let dir = tempfile::tempdir().unwrap();
        let controller = Controller::new(dir.path(), Arc::new(Stub));
        let input = Input::Files(vec![]);
        let worker = Worker {
            state: &controller.shared,
            input: &input,
            id: key(),
        };
        for error in [Error::Cancelled, Error::Unavailable, Error::Limit] {
            worker.present(&json!({"state":{"kind":"sending","selected_count":12,"received":1,"linked":2,"suppressed_at_receipt":3,"left_out":4,"pending_to_deliver":2}})).unwrap();
            worker.finish(Err(error));
            let state = controller.state();
            if error == Error::Limit {
                assert_eq!(state["reason"], "limit");
                assert_eq!(state["can_retry"], false);
            } else if error == Error::Unavailable {
                assert_eq!(state["reason"], "journal_offline");
                assert_eq!(state["can_resume_in_place"], true);
            }
            assert_eq!(state["received_count"], 1);
            assert_eq!(state["matched_on_receipt"], 2);
            assert_eq!(state["suppressed_at_receipt"], 3);
            assert_eq!(state["left_out_at_receipt"], 4);
        }
    }
}
