// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use gtk::{gio, glib, prelude::*};
use solstone_i18n::{message, text};
use solstone_linux::{
    dbus_client::ControlClient,
    import::{ImportDocument, ImportRow, RecentReceipt, RecentReceiptOutcome, RemoveConfirmation},
    shell_model::{self, discovery_model},
    source_intake::IntakeFile,
    sources_catalog::CatalogStagedReview,
    window_control::MarkRenderDocument,
};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

use crate::deck::{
    MarkKind, apply_mark_kind, fact_row, labeled_button, labeled_group_box, mark_widget,
};
use crate::ui::ButtonRow;

const RECENT_DISPLAY_LIMIT: usize = 5;

type JournalOpenedCallback = Rc<RefCell<Option<Rc<dyn Fn()>>>>;
pub type DiscoveryActionCallback = Rc<dyn Fn(&str, Option<String>)>;
type DiscoveryActionHandler = Rc<RefCell<Option<DiscoveryActionCallback>>>;
type ImportModelCache = Rc<RefCell<Option<(String, String, bool, u64)>>>;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscoveryViewInput {
    pub state: Option<discovery_model::ImportDiscoveryState>,
    pub pairing_status: Option<discovery_model::DiscoveryPairingStatus>,
    pub local_mark: Option<MarkRenderDocument>,
    pub busy: bool,
    pub transport_error: Option<String>,
    pub cancelled_notice: bool,
    pub stopped_folder: Option<String>,
}

pub(crate) fn import_remove_action_label() -> &'static str {
    text!("linux.window.remove")
}

#[derive(Clone)]
pub struct ImportPage {
    pub widget: gtk::Box,
    choose: gtk::Button,
    more_box: gtk::Box,
    addition: gtk::Label,
    intake_refused: gtk::Box,
    notice: gtk::Box,
    error: gtk::Label,
    reopen_store: gtk::Button,
    review_card: gtk::Box,
    review_rows: gtk::Box,
    device_section: gtk::Box,
    queue_hold: gtk::Label,
    rows: gtk::Box,
    pub takeout_photos_slot: gtk::Box,
    discovery_card: gtk::Box,
    pub takeout_photos_idle_slot: gtk::Box,
    recent_section: gtk::Box,
    recent_rows: gtk::Box,
    recent_empty: gtk::Label,
    all_history: gtk::Button,
    facts_box: gtk::Box,
    so_far_row: gtk::Box,
    so_far: gtk::Label,
    last_row: gtk::Box,
    last: gtk::Label,
    store_down: Rc<Cell<bool>>,
    last_offline: Rc<Cell<bool>>,
    extra_staged: Rc<RefCell<Vec<CatalogStagedReview>>>,
    on_journal_opened: JournalOpenedCallback,
    on_discovery_action: DiscoveryActionHandler,
    model: ImportModelCache,
    discovery_input: Rc<RefCell<DiscoveryViewInput>>,
    discovery_fingerprint: Rc<RefCell<Option<String>>>,
    discovery_open_expanders: Rc<RefCell<HashSet<String>>>,
    discovery_switch_confirm: Rc<RefCell<Option<String>>>,
    discovery_optin_dismissed: Rc<RefCell<Option<String>>>,
    chooser: Rc<RefCell<Option<gtk::FileChooserNative>>>,
}

fn label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    crate::format::wrap_label(&label);
    label.set_xalign(0.0);
    label.set_halign(gtk::Align::Start);
    label.add_css_class("sol-quiet");
    label
}

fn name_label(text: &str) -> gtk::Label {
    let label = label(text);
    label.add_css_class("sol-ink");
    label.add_css_class("sol-import-name");
    label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    label
}

fn section(text: &str) -> gtk::Label {
    let label = label(text);
    label.add_css_class("sol-section");
    label.add_css_class("sol-faint");
    label.add_css_class("sol-rule");
    label
}

fn ok(
    client: &ControlClient,
    answer: Result<String, solstone_linux::dbus_client::ControlClientError>,
) -> bool {
    crate::dbus_session::note_result(client, answer)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .is_some_and(|v| v["ok"] == true)
}

/// Each file as the text `ImportFiles` takes: its local path, or its address when there is
/// no path or the path isn't UTF-8. An address keeps every byte of the name.
pub fn file_paths(files: impl IntoIterator<Item = gio::File>) -> Vec<String> {
    files
        .into_iter()
        .map(|file| local_folder_path(&file).unwrap_or_else(|| file.uri().into()))
        .collect()
}

/// Strictly extracts a UTF-8 local filesystem path from a GTK folder picker selection.
/// Returns `None` for non-local URIs (e.g. `smb://`, `sftp://`) and non-UTF-8 paths so
/// discovery never dispatches raw URIs or lossy replacement characters to `check_folder`.
#[must_use]
pub fn local_folder_path(file: &gio::File) -> Option<String> {
    file.path().and_then(|p| p.to_str().map(str::to_owned))
}

#[must_use]
fn discovery_card_visible(input: &DiscoveryViewInput, store_down: bool) -> bool {
    !store_down && input.state.is_some()
}

#[must_use]
fn discovery_can_dispatch_action(busy: bool, action: &str) -> bool {
    !busy || action == "cancel"
}

#[must_use]
fn discovery_opt_in_visible(
    is_repeat: bool,
    has_repeat_sibling: bool,
    check: &discovery_model::ImportDiscoveryCheck,
    dismissed_check_id: Option<&str>,
) -> bool {
    !is_repeat
        && !has_repeat_sibling
        && check.can_repeat
        && dismissed_check_id != Some(check.id.as_str())
}

#[must_use]
fn discovery_switch_confirm_visible(
    is_repeat: bool,
    has_repeat_sibling: bool,
    check: &discovery_model::ImportDiscoveryCheck,
    switch_confirm_id: Option<&str>,
) -> bool {
    !is_repeat
        && has_repeat_sibling
        && check.can_repeat
        && switch_confirm_id == Some(check.id.as_str())
}

#[must_use]
fn discovery_fingerprint_key(
    input: &DiscoveryViewInput,
    store_down: bool,
    switch_confirm_id: Option<&str>,
    optin_dismissed_id: Option<&str>,
) -> String {
    format!(
        "{}|{:?}|{:?}|{:?}|{}|{:?}|{}|{:?}|{:?}|{:?}",
        store_down,
        input.state,
        input.pairing_status,
        input.local_mark.as_ref().map(|m| &m.words),
        input.busy,
        input.transport_error,
        input.cancelled_notice,
        input.stopped_folder,
        switch_confirm_id,
        optin_dismissed_id,
    )
}

pub fn drop_paths(value: &glib::Value) -> Option<Vec<String>> {
    if let Ok(list) = value.get::<gtk::gdk::FileList>() {
        return Some(file_paths(list.files()));
    }
    value.get::<gio::File>().ok().map(|file| file_paths([file]))
}

fn minute_bucket() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() / 60)
        .unwrap_or(0)
}

fn is_review_row(row: &ImportRow) -> bool {
    row.review_expired || matches!(row.state.as_str(), "ready to review" | "review expired")
}

fn is_expired_review(row: &ImportRow) -> bool {
    row.review_expired || row.state == "review expired"
}

fn review_detail(row: &ImportRow) -> &'static str {
    if is_expired_review(row) {
        text!("linux.import.reviewexpireddetail")
    } else if row.review_kind.as_deref() == Some("body_confirmation_required") {
        text!("linux.import.reviewdetailhour")
    } else {
        text!("linux.import.reviewdetail")
    }
}

fn review_target_path(row: &ImportRow) -> String {
    match row.import_id.as_deref() {
        Some(id) if solstone_linux::import::valid_import_id(id) => format!("/app/import/{id}"),
        _ => "/app/import/".to_owned(),
    }
}

fn staged_review_target_path(review: &CatalogStagedReview) -> String {
    if solstone_linux::import::valid_import_id(&review.id) {
        format!("/app/import/{}", review.id)
    } else {
        "/app/import/".to_owned()
    }
}

fn recent_target_path(receipt: &RecentReceipt) -> Option<String> {
    receipt
        .import_id
        .as_deref()
        .filter(|id| solstone_linux::import::valid_import_id(id))
        .map(|id| format!("/app/import/{id}"))
}

fn device_row_priority(row: &ImportRow) -> u8 {
    match row.state.as_str() {
        "needs attention" => 0,
        "sending" => 1,
        _ if row.resumable && row.transfer_phase.as_deref() == Some("paused") => 2,
        _ => 3,
    }
}

fn sort_device_rows<'a>(rows: &'a [ImportRow]) -> Vec<&'a ImportRow> {
    let mut device: Vec<&'a ImportRow> = rows.iter().filter(|row| !is_review_row(row)).collect();
    device.sort_by_key(|row| device_row_priority(row));
    device
}

fn queue_hold_line(document: &ImportDocument, offline: bool) -> Option<&str> {
    if let Some(hold) = document.queue_hold.as_deref() {
        Some(hold)
    } else if offline {
        Some(text!("linux.import.waitingreconnect"))
    } else {
        None
    }
}

fn transfer_progress_fraction(row: &ImportRow) -> Option<f64> {
    if !row.resumable || row.bytes_total == 0 || row.state == "needs attention" {
        return None;
    }
    if !matches!(
        row.transfer_phase.as_deref(),
        Some("sending" | "paused" | "checking" | "resuming")
    ) {
        return None;
    }
    let clamped = row.bytes_sent.min(row.bytes_total) as f64;
    Some((clamped / row.bytes_total as f64).clamp(0.0, 1.0))
}

fn transfer_progress_percent(bytes_sent: u64, bytes_total: u64) -> u64 {
    if bytes_total == 0 {
        return 0;
    }
    let clamped = bytes_sent.min(bytes_total) as u128;
    ((clamped * 100) / bytes_total as u128).min(100) as u64
}

fn device_row_detail(row: &ImportRow) -> Option<String> {
    if row.state == "needs attention" {
        if row.missing {
            return Some(text!("linux.import.fileunreadable").to_owned());
        }
        return match row.reason_code.as_deref() {
            Some("insufficient_journal_space") => {
                let total = shell_model::format_transfer_bytes(row.size_bytes.max(row.bytes_total));
                Some(message!("linux.import.nospacejournal", "total" => total))
            }
            Some("whole_file_checksum_mismatch" | "chunk_checksum_mismatch") => {
                Some(text!("linux.import.integritymismatch").to_owned())
            }
            Some("upload_not_found") => Some(text!("linux.import.uploadexpired").to_owned()),
            _ => row
                .reason
                .as_deref()
                .map(|r| solstone_linux::import::display_import_status(r).to_owned()),
        };
    }
    if row.resumable && row.bytes_total > 0 {
        let sent = shell_model::format_transfer_bytes(row.bytes_sent.min(row.bytes_total));
        let total = shell_model::format_transfer_bytes(row.bytes_total);
        match row.transfer_phase.as_deref() {
            Some("checking") => return Some(text!("linux.import.checkingdetail").to_owned()),
            Some("resuming") => {
                return Some(message!(
                    "linux.import.resumingfrom",
                    "sent" => sent,
                    "total" => total
                ));
            }
            Some("paused") => {
                return Some(message!(
                    "linux.import.pauseddetail",
                    "sent" => sent,
                    "total" => total
                ));
            }
            Some("sending") => {
                let percent = transfer_progress_percent(row.bytes_sent, row.bytes_total);
                return Some(message!(
                    "linux.import.progresspercent",
                    "sent" => sent,
                    "total" => total,
                    "percent" => percent.to_string()
                ));
            }
            _ => {}
        }
    }
    match row.state.as_str() {
        "sending" => Some(text!("linux.import.sendingellipsis").to_owned()),
        "waiting" => Some(text!("linux.import.waitingdetail").to_owned()),
        _ => row
            .reason
            .as_deref()
            .map(|r| solstone_linux::import::display_import_status(r).to_owned()),
    }
}

fn recent_mark_kind(outcome: RecentReceiptOutcome) -> MarkKind {
    match outcome {
        RecentReceiptOutcome::Arrived => MarkKind::Arrived,
        RecentReceiptOutcome::Completed => MarkKind::Good,
        RecentReceiptOutcome::Failed => MarkKind::Diamond,
    }
}

fn recent_subtitle_class(outcome: RecentReceiptOutcome) -> &'static str {
    match outcome {
        RecentReceiptOutcome::Arrived | RecentReceiptOutcome::Completed => "sol-faint",
        RecentReceiptOutcome::Failed => "sol-attn",
    }
}

fn recent_subtitle(outcome: RecentReceiptOutcome, when: &str) -> String {
    match outcome {
        RecentReceiptOutcome::Arrived => {
            if when.is_empty() {
                text!("linux.import.delivered").to_owned()
            } else {
                message!("linux.import.inyourjournalrel", "when" => when)
            }
        }
        RecentReceiptOutcome::Completed => {
            if when.is_empty() {
                text!("linux.import.recent.complete").to_owned()
            } else {
                message!("linux.import.recent.complete.rel", "when" => when)
            }
        }
        RecentReceiptOutcome::Failed => {
            if when.is_empty() {
                text!("linux.import.recent.failed").to_owned()
            } else {
                message!("linux.import.recent.failed.rel", "when" => when)
            }
        }
    }
}

fn recent_accessible_label(receipt: &RecentReceipt, rel: &str, openable: bool) -> String {
    let when = if rel.is_empty() {
        text!("linux.about.now")
    } else {
        rel
    };
    shell_model::import_recent_row_outcome_a11y(&receipt.filename, when, receipt.outcome, openable)
}

pub(crate) fn import_facts(file: &IntakeFile) -> (Option<String>, Option<String>) {
    let total = shell_model::imports_so_far(file);
    let (started, last_raw) = match file {
        IntakeFile::Rows(rows) => (
            rows.imports.started.as_deref(),
            rows.imports.last.as_deref(),
        ),
        IntakeFile::Missing | IntakeFile::Refused => (None, None),
    };
    let last = shell_model::source_last_now(file, last_raw);
    (
        shell_model::page_total_now(&total, started),
        shell_model::last_text(&last).map(str::to_owned),
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ImportPaneLayout {
    show_more_imports: bool,
    show_review_card: bool,
    show_device_section: bool,
    show_recent_section: bool,
    show_all_history: bool,
    review_count: usize,
    device_count: usize,
}

fn pane_layout(
    document: &ImportDocument,
    extra_staged: &[CatalogStagedReview],
) -> ImportPaneLayout {
    if document.store_error {
        return ImportPaneLayout {
            show_more_imports: false,
            show_review_card: false,
            show_device_section: false,
            show_recent_section: false,
            show_all_history: false,
            review_count: 0,
            device_count: 0,
        };
    }
    let local_review_count = document.rows.iter().filter(|r| is_review_row(r)).count();
    let extra_review_count = shell_model::merge_staged_reviews(&document.rows, extra_staged).len();
    let review_count = local_review_count + extra_review_count;
    let device_count = document.rows.len().saturating_sub(local_review_count);
    ImportPaneLayout {
        show_more_imports: document.paired_confirmed,
        show_review_card: review_count > 0,
        show_device_section: device_count > 0,
        show_recent_section: document.paired_confirmed || !document.recent_receipts.is_empty(),
        show_all_history: document.paired_confirmed,
        review_count,
        device_count,
    }
}

impl ImportPage {
    pub fn new() -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Vertical, 10);

        let choose = gtk::Button::with_label(text!("linux.window.choosefiles"));
        choose.add_css_class("sol-action");
        choose.set_halign(gtk::Align::Start);

        let more_box = gtk::Box::new(gtk::Orientation::Vertical, 3);
        let more = gtk::Button::with_label(text!("linux.import.moreimports"));
        more.add_css_class("sol-action");
        more.set_halign(gtk::Align::Start);
        let more_sub = label(text!("linux.import.moreimportssub"));
        more_sub.add_css_class("sol-faint");
        more_sub.add_css_class("sol-more-sub");
        more_box.append(&more);
        more_box.append(&more_sub);
        more_box.set_visible(false);

        let addition = label("");
        addition.add_css_class("sol-faint");
        addition.set_visible(false);
        let intake_refused = gtk::Box::new(gtk::Orientation::Vertical, 4);
        intake_refused.set_visible(false);
        let error = label("");
        error.add_css_class("sol-attn");
        error.set_visible(false);
        let reopen_store = gtk::Button::with_label(text!("linux.copy.tryagain"));
        reopen_store.add_css_class("sol-action");
        reopen_store.set_halign(gtk::Align::Start);
        reopen_store.set_visible(false);
        let notice = gtk::Box::new(gtk::Orientation::Vertical, 6);
        notice.append(&label(text!(
            "linux.window.somethingyouwereaddingdidntfinish"
        )));
        let dismiss = gtk::Button::with_label(text!("linux.window.ok"));
        dismiss.add_css_class("sol-action");
        dismiss.set_halign(gtk::Align::Start);
        notice.append(&dismiss);
        notice.set_visible(false);

        let review_card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        review_card.add_css_class("sol-review-card");
        let review_heading = label(text!("linux.import.waitingforyourreview"));
        review_heading.add_css_class("sol-section");
        review_heading.add_css_class("sol-review-word");
        review_card.append(&review_heading);
        let review_rows = gtk::Box::new(gtk::Orientation::Vertical, 10);
        review_card.append(&review_rows);
        review_card.set_visible(false);

        let device_section = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let device_heading = section(text!("linux.window.onthisdevice"));
        device_section.append(&device_heading);
        let queue_hold = label("");
        queue_hold.add_css_class("sol-faint");
        queue_hold.set_visible(false);
        device_section.append(&queue_hold);
        let rows = gtk::Box::new(gtk::Orientation::Vertical, 10);
        device_section.append(&rows);
        device_section.set_visible(false);

        let takeout_photos_slot = gtk::Box::new(gtk::Orientation::Vertical, 8);
        takeout_photos_slot.set_widget_name("takeout-photos-active-run-slot");
        takeout_photos_slot.set_visible(false);

        let discovery_card = gtk::Box::new(gtk::Orientation::Vertical, 10);
        discovery_card.add_css_class("sol-import-discovery-card");
        discovery_card.set_widget_name("find-exports-discovery-card");

        let takeout_photos_idle_slot = gtk::Box::new(gtk::Orientation::Vertical, 8);
        takeout_photos_idle_slot.set_widget_name("takeout-photos-idle-slot");
        takeout_photos_idle_slot.set_visible(false);

        let recent_section = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let recent_heading = section(text!("linux.window.recent"));
        recent_section.append(&recent_heading);
        let recent_rows = gtk::Box::new(gtk::Orientation::Vertical, 2);
        recent_section.append(&recent_rows);
        let recent_empty = label(text!("linux.window.nothingyet"));
        recent_empty.add_css_class("sol-faint");
        recent_section.append(&recent_empty);
        let all_history = gtk::Button::with_label(text!("linux.import.allhistory"));
        all_history.add_css_class("sol-back");
        all_history.set_has_frame(false);
        all_history.set_halign(gtk::Align::Start);
        all_history.set_margin_top(4);
        all_history.set_visible(false);
        recent_section.append(&all_history);

        let facts_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
        facts_box.set_margin_top(8);
        let (so_far_row, so_far) = fact_row(text!("linux.window.sofar"));
        let (last_row, last) = fact_row(text!("linux.window.lasttakenin"));
        so_far_row.set_visible(false);
        last_row.set_visible(false);
        facts_box.append(&so_far_row);
        facts_box.append(&last_row);
        facts_box.set_visible(false);

        widget.append(&choose);
        widget.append(&more_box);
        widget.append(&addition);
        widget.append(&intake_refused);
        widget.append(&error);
        widget.append(&reopen_store);
        widget.append(&notice);
        widget.append(&review_card);
        widget.append(&device_section);
        widget.append(&takeout_photos_slot);
        widget.append(&discovery_card);
        widget.append(&takeout_photos_idle_slot);
        widget.append(&recent_section);
        widget.append(&facts_box);

        let page = Self {
            widget,
            choose,
            more_box,
            addition,
            intake_refused,
            notice,
            error,
            reopen_store,
            review_card,
            review_rows,
            device_section,
            queue_hold,
            rows,
            takeout_photos_slot,
            discovery_card,
            takeout_photos_idle_slot,
            recent_section,
            recent_rows,
            recent_empty,
            all_history,
            facts_box,
            so_far_row,
            so_far,
            last_row,
            last,
            store_down: Rc::default(),
            last_offline: Rc::default(),
            extra_staged: Rc::default(),
            on_journal_opened: Rc::default(),
            on_discovery_action: Rc::default(),
            model: Rc::default(),
            discovery_input: Rc::default(),
            discovery_fingerprint: Rc::default(),
            discovery_open_expanders: Rc::default(),
            discovery_switch_confirm: Rc::default(),
            discovery_optin_dismissed: Rc::default(),
            chooser: Rc::default(),
        };

        let opener = page.clone();
        more.connect_clicked(move |_| opener.open_journal_path("/app/import/".to_owned()));

        let history_opener = page.clone();
        page.all_history
            .connect_clicked(move |_| history_opener.open_journal_path("/app/import/".to_owned()));

        let picked = page.clone();
        page.choose
            .connect_clicked(move |_| picked.open_file_picker());

        let page_reopen = page.clone();
        page.reopen_store.connect_clicked(move |button| {
            button.set_sensitive(false);
            let page = page_reopen.clone();
            let button = button.clone();
            glib::MainContext::default().spawn_local(async move {
                let success = match crate::dbus_session::session_client().await {
                    Ok(client) => {
                        let success = ok(&client, client.import_reopen_store().await);
                        page.reload(&client).await;
                        success
                    }
                    Err(_) => false,
                };
                if !success {
                    page.fail(solstone_linux::import::store_error());
                } else {
                    page.clear_step();
                }
                button.set_sensitive(true);
            });
        });

        let page_dismiss = page.clone();
        dismiss.connect_clicked(move |_| {
            page_dismiss.clear_step();
            let page = page_dismiss.clone();
            glib::MainContext::default().spawn_local(async move {
                let success = match crate::dbus_session::session_client().await {
                    Ok(client) => {
                        let success = crate::dbus_session::note_result(
                            &client,
                            client.import_dismiss_interrupted().await,
                        )
                        .is_ok();
                        page.reload(&client).await;
                        success
                    }
                    Err(_) => false,
                };
                if !success {
                    page.fail(solstone_linux::import::step_error());
                } else {
                    page.clear_step();
                }
            });
        });

        page
    }

    pub fn set_on_journal_opened(&self, cb: Rc<dyn Fn()>) {
        *self.on_journal_opened.borrow_mut() = Some(cb);
    }

    #[allow(dead_code)]
    pub fn set_on_discovery_action(&self, cb: DiscoveryActionCallback) {
        *self.on_discovery_action.borrow_mut() = Some(cb);
    }

    fn emit_discovery_action(&self, action: &str, id: Option<String>) {
        if !discovery_can_dispatch_action(self.discovery_input.borrow().busy, action) {
            return;
        }
        if let Some(cb) = self.on_discovery_action.borrow().as_ref() {
            cb(action, id);
        }
    }

    pub fn open_discovery_folder_picker(&self) {
        if self.store_down.get()
            || self.discovery_input.borrow().busy
            || self.chooser.borrow().is_some()
        {
            return;
        }
        let Some(window) = self
            .choose
            .root()
            .or_else(|| self.widget.root())
            .and_downcast::<gtk::Window>()
        else {
            return;
        };
        let chooser = gtk::FileChooserNative::new(
            Some(text!("linux.import.discovery.actionchoosefolder")),
            Some(&window),
            gtk::FileChooserAction::SelectFolder,
            Some(text!("linux.import.discovery.actionchoosefolder")),
            Some(text!("linux.window.cancel")),
        );
        let page = self.clone();
        let chooser_for_close = self.chooser.clone();
        chooser.connect_response(move |chooser, response| {
            if response == gtk::ResponseType::Accept
                && let Some(file) = chooser.file()
                && let Some(path) = local_folder_path(&file)
            {
                page.emit_discovery_action("check_folder", Some(path));
            }
            chooser.destroy();
            chooser_for_close.borrow_mut().take();
        });
        chooser.show();
        *self.chooser.borrow_mut() = Some(chooser);
    }

    pub(crate) fn is_discovery_card_visible(&self) -> bool {
        self.discovery_card.is_visible()
    }

    /// Updates the `find exports` discovery card with its own structural fingerprint,
    /// completely independent of `minute_bucket()` ticks so 2s polls and 60s rollovers
    /// never destroy open `gtk::Expander` disclosures or focused inline confirmation controls.
    pub fn refresh_discovery(&self, input: DiscoveryViewInput) {
        let store_down = self.store_down.get();
        let one_time_id = input
            .state
            .as_ref()
            .and_then(|s| s.one_time.as_ref())
            .map(|c| c.id.clone());
        let repeat_id = input
            .state
            .as_ref()
            .and_then(|s| s.repeat_check.as_ref())
            .map(|c| c.id.clone());
        let has_repeat = repeat_id.is_some();

        // Discard view-local transient state immediately when checks disappear (OS lock / close / stop).
        {
            let mut open = self.discovery_open_expanders.borrow_mut();
            if input.state.is_none() || (one_time_id.is_none() && repeat_id.is_none()) {
                open.retain(|k| !k.starts_with("skipped-") && !k.starts_with("dismissed-"));
            } else {
                open.retain(|k| {
                    if let Some(cid) = k
                        .strip_prefix("skipped-")
                        .or_else(|| k.strip_prefix("dismissed-"))
                    {
                        one_time_id.as_deref() == Some(cid) || repeat_id.as_deref() == Some(cid)
                    } else {
                        true
                    }
                });
            }
        }
        {
            let mut sw = self.discovery_switch_confirm.borrow_mut();
            if one_time_id.is_none() || !has_repeat || sw.as_ref() != one_time_id.as_ref() {
                *sw = None;
            }
        }
        {
            let mut opt = self.discovery_optin_dismissed.borrow_mut();
            if one_time_id.is_none() || opt.as_ref() != one_time_id.as_ref() {
                *opt = None;
            }
        }

        let visible = discovery_card_visible(&input, store_down);
        self.discovery_card.set_visible(visible);
        if !visible {
            *self.discovery_fingerprint.borrow_mut() = None;
            *self.discovery_input.borrow_mut() = input;
            clear_box(&self.discovery_card);
            return;
        }

        let fingerprint = discovery_fingerprint_key(
            &input,
            store_down,
            self.discovery_switch_confirm.borrow().as_deref(),
            self.discovery_optin_dismissed.borrow().as_deref(),
        );
        if self.discovery_fingerprint.borrow().as_ref() == Some(&fingerprint) {
            return;
        }
        *self.discovery_fingerprint.borrow_mut() = Some(fingerprint);
        *self.discovery_input.borrow_mut() = input.clone();
        self.rebuild_discovery_card(&input);
    }

    fn rerender_discovery_local(&self) {
        let input = self.discovery_input.borrow().clone();
        *self.discovery_fingerprint.borrow_mut() = None;
        self.refresh_discovery(input);
    }

    fn rebuild_discovery_card(&self, input: &DiscoveryViewInput) {
        let focused_name = self
            .discovery_card
            .root()
            .and_then(|r| r.focus())
            .filter(|w| w.is_ancestor(&self.discovery_card))
            .map(|w| w.widget_name().to_string())
            .filter(|n| !n.is_empty());

        clear_box(&self.discovery_card);

        let heading = section(text!("linux.import.discovery.heading"));
        self.discovery_card.append(&heading);

        if input.cancelled_notice {
            let b = label(text!("linux.import.discovery.cancelled"));
            b.add_css_class("sol-discovery-banner");
            self.discovery_card.append(&b);
        }
        if let Some(folder) = &input.stopped_folder
            && input
                .state
                .as_ref()
                .and_then(|s| s.repeat_check.as_ref())
                .is_none()
        {
            let b = label(&message!("linux.import.discovery.stopped", "folder" => folder));
            b.add_css_class("sol-discovery-banner");
            self.discovery_card.append(&b);
        }
        if let Some(issue) = input.state.as_ref().and_then(|s| s.issue) {
            let fallback_folder = input
                .state
                .as_ref()
                .and_then(|s| {
                    s.one_time
                        .as_ref()
                        .map(|c| c.location.as_str())
                        .or_else(|| s.repeat_check.as_ref().map(|c| c.location.as_str()))
                        .or(s.default_location.as_deref())
                })
                .map(discovery_model::folder_display_name)
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| text!("linux.copy.s22").to_owned());
            let b = label(&discovery_model::issue_message_text(
                issue,
                &fallback_folder,
            ));
            b.add_css_class("sol-discovery-banner");
            b.add_css_class("sol-attn");
            self.discovery_card.append(&b);
        }
        if let Some(err) = &input.transport_error {
            let b = label(err);
            b.add_css_class("sol-discovery-banner");
            b.add_css_class("sol-attn");
            self.discovery_card.append(&b);
        }

        let state = input.state.as_ref();
        let has_checks = state.is_some_and(|s| s.one_time.is_some() || s.repeat_check.is_some());
        use discovery_model::DiscoveryPairingStatus;
        match input.pairing_status {
            None => {
                self.discovery_card
                    .append(&label(text!("linux.import.discovery.issueunavailable")));
                self.discovery_card
                    .append(&crate::welcome::journal_button());
            }
            Some(DiscoveryPairingStatus::Unpaired) => {
                self.discovery_card
                    .append(&label(text!("linux.import.discovery.deferunpaired")));
                self.discovery_card
                    .append(&crate::welcome::primary_journal_actions());
            }
            Some(DiscoveryPairingStatus::MarkUnconfirmed) => {
                self.discovery_card
                    .append(&label(text!("linux.import.discovery.defermark")));
                self.discovery_card
                    .append(&crate::welcome::journal_button());
            }
            Some(DiscoveryPairingStatus::Ready) => {
                if !has_checks
                    && state.and_then(|s| s.capability_issue)
                        == Some(discovery_model::DiscoveryCapabilityIssue::Unsupported)
                {
                    self.discovery_card
                        .append(&label(text!("linux.import.discovery.deferunsupported")));
                } else if !has_checks
                    && state.and_then(|s| s.capability_issue)
                        == Some(discovery_model::DiscoveryCapabilityIssue::Offline)
                {
                    self.discovery_card
                        .append(&label(text!("linux.import.discovery.deferoffline")));
                    let btn = self.discovery_button(
                        text!("linux.import.discovery.actiontryagain"),
                        None,
                        "discovery-cap-retry",
                        false,
                        input.busy,
                    );
                    let page = self.clone();
                    btn.connect_clicked(move |_| page.emit_discovery_action("enter", None));
                    self.discovery_card.append(&btn);
                } else if !has_checks {
                    self.build_discovery_idle(state, input.busy);
                } else if let Some(st) = state {
                    let repeat_folder = st.repeat_check.as_ref().map(|c| {
                        let d = discovery_model::folder_display_name(&c.location);
                        if d.is_empty() { c.location.clone() } else { d }
                    });
                    if let Some(repeat) = &st.repeat_check {
                        self.discovery_card
                            .append(&self.build_discovery_check_block(
                                repeat,
                                true,
                                false,
                                None,
                                st.confirmation.as_ref(),
                                input,
                            ));
                    }
                    if let Some(one_time) = &st.one_time {
                        self.discovery_card
                            .append(&self.build_discovery_check_block(
                                one_time,
                                false,
                                st.repeat_check.is_some(),
                                repeat_folder.as_deref(),
                                st.confirmation.as_ref(),
                                input,
                            ));
                    }
                }
            }
        }

        if let Some(name) = focused_name {
            focus_descendant_by_name(&self.discovery_card, &name);
        }
    }

    fn discovery_button(
        &self,
        title: &str,
        a11y: Option<&str>,
        focus_name: &str,
        primary: bool,
        busy: bool,
    ) -> gtk::Button {
        let btn = if let Some(a11y_label) = a11y {
            labeled_button(title, a11y_label)
        } else {
            gtk::Button::with_label(title)
        };
        btn.add_css_class("sol-action");
        if primary {
            btn.add_css_class("sol-primary");
        }
        btn.set_halign(gtk::Align::Start);
        btn.set_widget_name(focus_name);
        btn.set_sensitive(!busy);
        btn
    }

    fn discovery_expander(
        &self,
        key: &str,
        title: &str,
        child: &impl IsA<gtk::Widget>,
    ) -> gtk::Expander {
        let exp = gtk::Expander::new(Some(title));
        exp.add_css_class("sol-discovery-expander");
        exp.set_widget_name(&format!("discovery-exp-{key}"));
        exp.set_expanded(self.discovery_open_expanders.borrow().contains(key));
        exp.set_child(Some(child));
        let open_set = self.discovery_open_expanders.clone();
        let owned_key = key.to_owned();
        exp.connect_expanded_notify(move |e| {
            let mut set = open_set.borrow_mut();
            if e.is_expanded() {
                set.insert(owned_key.clone());
            } else {
                set.remove(&owned_key);
            }
        });
        exp
    }

    fn build_discovery_idle(
        &self,
        state: Option<&discovery_model::ImportDiscoveryState>,
        busy: bool,
    ) {
        let default_loc = state.and_then(|s| s.default_location.as_deref());
        let unavail = state.and_then(|s| s.default_unavailable_reason);

        let actions = ButtonRow::new();
        if let Some(loc) = default_loc.filter(|s| !s.is_empty()) {
            let folder = discovery_model::folder_display_name(loc);
            let folder = if folder.is_empty() {
                loc.to_owned()
            } else {
                folder
            };
            self.discovery_card.append(&label(&message!(
                "linux.import.discovery.scopedefault",
                "folder" => folder
            )));
            let path_lbl = label(loc);
            path_lbl.add_css_class("sol-faint");
            path_lbl.add_css_class("sol-discovery-path");
            self.discovery_card.append(&path_lbl);

            let check_btn = self.discovery_button(
                &message!("linux.import.discovery.actioncheckdefault", "folder" => folder),
                None,
                "discovery-check-downloads",
                true,
                busy,
            );
            let page = self.clone();
            check_btn.connect_clicked(move |_| page.emit_discovery_action("check_downloads", None));
            actions.append(&check_btn);

            let choose_btn = self.discovery_button(
                text!("linux.import.discovery.actionchooseanother"),
                None,
                "discovery-choose-another",
                false,
                busy,
            );
            let page2 = self.clone();
            choose_btn.connect_clicked(move |_| page2.open_discovery_folder_picker());
            actions.append(&choose_btn);
        } else {
            if unavail == Some(discovery_model::DiscoveryDefaultUnavailableReason::Home) {
                self.discovery_card
                    .append(&label(text!("linux.import.discovery.xdghome")));
            } else {
                self.discovery_card
                    .append(&label(text!("linux.import.discovery.scopemanual")));
            }
            let choose_btn = self.discovery_button(
                text!("linux.import.discovery.actionchoosefolder"),
                None,
                "discovery-choose-folder",
                true,
                busy,
            );
            let page = self.clone();
            choose_btn.connect_clicked(move |_| page.open_discovery_folder_picker());
            actions.append(&choose_btn);
        }
        self.discovery_card.append(&*actions);

        let bullets = gtk::Box::new(gtk::Orientation::Vertical, 4);
        for key in [
            text!("linux.import.discovery.detailsb1"),
            text!("linux.import.discovery.detailsb2"),
            text!("linux.import.discovery.detailsb3"),
            text!("linux.import.discovery.detailsb4"),
        ] {
            let line = label(&format!("• {key}"));
            line.add_css_class("sol-faint");
            bullets.append(&line);
        }
        let exp = self.discovery_expander(
            "what-looks-at",
            text!("linux.import.discovery.detailstoggle"),
            &bullets,
        );
        self.discovery_card.append(&exp);
    }

    fn build_discovery_check_block(
        &self,
        check: &discovery_model::ImportDiscoveryCheck,
        is_repeat: bool,
        has_repeat_sibling: bool,
        repeat_folder: Option<&str>,
        confirmation: Option<&discovery_model::ImportDiscoveryConfirmation>,
        input: &DiscoveryViewInput,
    ) -> gtk::Box {
        let folder = {
            let d = discovery_model::folder_display_name(&check.location);
            if d.is_empty() {
                check.location.clone()
            } else {
                d
            }
        };
        let block = gtk::Box::new(gtk::Orientation::Vertical, 8);
        if !is_repeat && has_repeat_sibling {
            block.add_css_class("sol-discovery-other");
        }

        if check.phase == discovery_model::DiscoveryPhase::Checking {
            let status = name_label(&message!(
                "linux.import.discovery.checkingfolder",
                "folder" => folder
            ));
            let detail = label(text!("linux.import.discovery.checkingdetail"));
            detail.add_css_class("sol-faint");
            let cancel = self.discovery_button(
                text!("linux.import.discovery.actioncancel"),
                None,
                &format!("discovery-cancel-{}", check.id),
                false,
                false,
            );
            let page = self.clone();
            let cid = check.id.clone();
            cancel
                .connect_clicked(move |_| page.emit_discovery_action("cancel", Some(cid.clone())));
            block.append(&status);
            block.append(&detail);
            block.append(&cancel);
            return block;
        }

        if matches!(
            check.phase,
            discovery_model::DiscoveryPhase::Paused | discovery_model::DiscoveryPhase::Unavailable
        ) {
            let is_cloud = check.reasons.iter().any(|r| r == "cloud");
            let actions = ButtonRow::new();
            if is_repeat {
                let headline = if is_cloud {
                    message!("linux.import.discovery.pausedcloudheadline", "folder" => folder)
                } else {
                    message!("linux.import.discovery.pausedaccessheadline", "folder" => folder)
                };
                let body = if is_cloud {
                    message!("linux.import.discovery.pausedcloudbody", "folder" => folder)
                } else {
                    text!("linux.import.discovery.pausedaccessbody").to_owned()
                };
                let h = name_label(&headline);
                h.add_css_class("sol-attn");
                block.append(&h);
                block.append(&label(&body));

                let choose = self.discovery_button(
                    if is_cloud {
                        text!("linux.import.discovery.actionchooselocal")
                    } else {
                        text!("linux.import.discovery.actionchooseanother")
                    },
                    None,
                    &format!("discovery-paused-choose-{}", check.id),
                    true,
                    input.busy,
                );
                let page = self.clone();
                choose.connect_clicked(move |_| page.open_discovery_folder_picker());
                actions.append(&choose);

                if !is_cloud {
                    let retry = self.discovery_button(
                        text!("linux.import.discovery.actiontryagain"),
                        None,
                        &format!("discovery-paused-retry-{}", check.id),
                        false,
                        input.busy,
                    );
                    let page2 = self.clone();
                    retry.connect_clicked(move |_| page2.emit_discovery_action("check_now", None));
                    actions.append(&retry);
                }
                let stop = self.discovery_button(
                    text!("linux.import.discovery.actionturnoff"),
                    None,
                    &format!("discovery-paused-stop-{}", check.id),
                    false,
                    input.busy,
                );
                let page3 = self.clone();
                let stop_id = check.id.clone();
                stop.connect_clicked(move |_| {
                    page3.emit_discovery_action("stop", Some(stop_id.clone()))
                });
                actions.append(&stop);
            } else if is_cloud {
                block.append(&name_label(&message!(
                    "linux.import.discovery.onetimecloudheadline",
                    "folder" => folder
                )));
                block.append(&label(text!("linux.import.discovery.onetimecloudbody")));
                let choose = self.discovery_button(
                    text!("linux.import.discovery.actionchooselocal"),
                    None,
                    &format!("discovery-cloud-choose-{}", check.id),
                    true,
                    input.busy,
                );
                let page = self.clone();
                choose.connect_clicked(move |_| page.open_discovery_folder_picker());
                actions.append(&choose);
                let close = self.discovery_button(
                    text!("linux.import.discovery.actionclose"),
                    None,
                    &format!("discovery-close-{}", check.id),
                    false,
                    input.busy,
                );
                let page2 = self.clone();
                let cid = check.id.clone();
                close.connect_clicked(move |_| {
                    page2.emit_discovery_action("close", Some(cid.clone()))
                });
                actions.append(&close);
            } else {
                block.append(&label(&message!(
                    "linux.import.discovery.onetimeaccess",
                    "folder" => folder
                )));
                let choose = self.discovery_button(
                    text!("linux.import.discovery.actionchooseanother"),
                    None,
                    &format!("discovery-access-choose-{}", check.id),
                    true,
                    input.busy,
                );
                let page = self.clone();
                choose.connect_clicked(move |_| page.open_discovery_folder_picker());
                actions.append(&choose);
                let retry = self.discovery_button(
                    text!("linux.import.discovery.actiontryagain"),
                    None,
                    &format!("discovery-retry-{}", check.id),
                    false,
                    input.busy,
                );
                let page2 = self.clone();
                let cid = check.id.clone();
                retry.connect_clicked(move |_| {
                    page2.emit_discovery_action("retry", Some(cid.clone()))
                });
                actions.append(&retry);
                let close = self.discovery_button(
                    text!("linux.import.discovery.actionclose"),
                    None,
                    &format!("discovery-close-{}", check.id),
                    false,
                    input.busy,
                );
                let page3 = self.clone();
                let cid2 = check.id.clone();
                close.connect_clicked(move |_| {
                    page3.emit_discovery_action("close", Some(cid2.clone()))
                });
                actions.append(&close);
            }
            block.append(&*actions);
            return block;
        }

        // Complete or partial header
        let when = check
            .last_success
            .and_then(|ts| shell_model::relative_unix_now(ts as f64))
            .unwrap_or_else(|| text!("linux.about.now").to_owned());
        let header_actions = ButtonRow::new();
        if is_repeat {
            block.append(&name_label(&message!(
                "linux.import.discovery.repeatactiveidle",
                "folder" => folder
            )));
            let meta = label(
                &if check.phase == discovery_model::DiscoveryPhase::Partial {
                    message!("linux.import.discovery.repeatmetapartial", "when" => when)
                } else {
                    message!("linux.import.discovery.repeatmeta", "when" => when)
                },
            );
            meta.add_css_class("sol-faint");
            block.append(&meta);

            let check_now = self.discovery_button(
                text!("linux.import.discovery.actionchecknow"),
                None,
                &format!("discovery-check-now-{}", check.id),
                false,
                input.busy,
            );
            let p1 = self.clone();
            check_now.connect_clicked(move |_| p1.emit_discovery_action("check_now", None));
            header_actions.append(&check_now);

            let check_other = self.discovery_button(
                text!("linux.import.discovery.actioncheckanother"),
                None,
                &format!("discovery-check-another-{}", check.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            check_other.connect_clicked(move |_| p2.open_discovery_folder_picker());
            header_actions.append(&check_other);

            let turn_off = self.discovery_button(
                text!("linux.import.discovery.actionturnoff"),
                None,
                &format!("discovery-stop-{}", check.id),
                false,
                input.busy,
            );
            let p3 = self.clone();
            let stop_id = check.id.clone();
            turn_off
                .connect_clicked(move |_| p3.emit_discovery_action("stop", Some(stop_id.clone())));
            header_actions.append(&turn_off);
        } else if has_repeat_sibling && let Some(rep_folder) = repeat_folder {
            block.append(&name_label(&message!(
                "linux.import.discovery.otherheader",
                "folder" => folder
            )));
            let sub = label(&message!(
                "linux.import.discovery.othersubnote",
                "repeatfolder" => rep_folder
            ));
            sub.add_css_class("sol-faint");
            block.append(&sub);

            if check.can_repeat
                && self.discovery_switch_confirm.borrow().as_deref() != Some(check.id.as_str())
            {
                let sw_btn = self.discovery_button(
                    &message!("linux.import.discovery.actionswitchrepeat", "folder" => folder),
                    None,
                    &format!("discovery-switch-open-{}", check.id),
                    false,
                    input.busy,
                );
                let p = self.clone();
                let cid = check.id.clone();
                sw_btn.connect_clicked(move |_| {
                    *p.discovery_switch_confirm.borrow_mut() = Some(cid.clone());
                    p.rerender_discovery_local();
                });
                header_actions.append(&sw_btn);
            }
            let close = self.discovery_button(
                text!("linux.import.discovery.actionclose"),
                None,
                &format!("discovery-close-{}", check.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            let cid = check.id.clone();
            close.connect_clicked(move |_| p2.emit_discovery_action("close", Some(cid.clone())));
            header_actions.append(&close);
        } else {
            block.append(&name_label(&message!(
                "linux.import.discovery.checkedheader",
                "folder" => folder,
                "when" => when
            )));
            let other = self.discovery_button(
                text!("linux.import.discovery.actionchooseanother"),
                None,
                &format!("discovery-choose-another-{}", check.id),
                false,
                input.busy,
            );
            let p1 = self.clone();
            other.connect_clicked(move |_| p1.open_discovery_folder_picker());
            header_actions.append(&other);

            let close = self.discovery_button(
                text!("linux.import.discovery.actionclose"),
                None,
                &format!("discovery-close-{}", check.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            let cid = check.id.clone();
            close.connect_clicked(move |_| p2.emit_discovery_action("close", Some(cid.clone())));
            header_actions.append(&close);
        }
        block.append(&*header_actions);

        // Two-step inline switch repeat folder confirmation
        if discovery_switch_confirm_visible(
            is_repeat,
            has_repeat_sibling,
            check,
            self.discovery_switch_confirm.borrow().as_deref(),
        ) && let Some(old_folder) = repeat_folder
        {
            let sw = gtk::Box::new(gtk::Orientation::Vertical, 6);
            sw.add_css_class("sol-discovery-confirm");
            sw.append(&name_label(&message!(
                "linux.import.discovery.switchheading",
                "newfolder" => folder
            )));
            sw.append(&label(&message!(
                "linux.import.discovery.switchbody",
                "oldfolder" => old_folder
            )));
            let sw_actions = ButtonRow::new();
            let go = self.discovery_button(
                text!("linux.import.discovery.switchconfirm"),
                None,
                &format!("discovery-switch-confirm-{}", check.id),
                true,
                input.busy,
            );
            let p1 = self.clone();
            let cid = check.id.clone();
            go.connect_clicked(move |_| {
                *p1.discovery_switch_confirm.borrow_mut() = None;
                p1.emit_discovery_action("enable_repeat", Some(cid.clone()));
            });
            sw_actions.append(&go);

            let keep = self.discovery_button(
                &message!("linux.import.discovery.switchkeep", "oldfolder" => old_folder),
                None,
                &format!("discovery-switch-keep-{}", check.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            keep.connect_clicked(move |_| {
                *p2.discovery_switch_confirm.borrow_mut() = None;
                p2.rerender_discovery_local();
            });
            sw_actions.append(&keep);
            sw.append(&*sw_actions);
            block.append(&sw);
        }

        if check.overlaps_folders {
            let note = label(&if is_repeat {
                message!("linux.import.discovery.overlaprepeat", "folder" => folder)
            } else {
                message!("linux.import.discovery.overlaponetime", "folder" => folder)
            });
            note.add_css_class("sol-faint");
            block.append(&note);
        }

        let (active, dismissed) = discovery_model::group_check_rows(&check.rows);
        let empty_kind = discovery_model::check_empty_kind(check);
        match empty_kind {
            discovery_model::DiscoveryEmptyKind::HasRows => {
                for item in active {
                    match item {
                        discovery_model::GroupedActiveItem::Single(row) => {
                            block.append(&self.build_discovery_row(
                                row,
                                &folder,
                                confirmation,
                                input,
                            ));
                        }
                        discovery_model::GroupedActiveItem::Split(group) => {
                            let gbox = gtk::Box::new(gtk::Orientation::Vertical, 6);
                            gbox.add_css_class("sol-discovery-split");
                            gbox.append(&name_label(&solstone_i18n::cardinal(
                                "linux.import.discovery.splitheading",
                                group.rows.len() as i64,
                                &[],
                            )));
                            let split_note = if group.has_gap {
                                let missing =
                                    discovery_model::format_part_numbers(&group.missing_parts);
                                solstone_i18n::cardinal(
                                    "linux.import.discovery.splitgap",
                                    group.missing_parts.len() as i64,
                                    &[("missing", solstone_i18n::Value::String(&missing))],
                                )
                            } else {
                                let parts =
                                    discovery_model::format_part_numbers(&group.present_parts);
                                solstone_i18n::cardinal(
                                    "linux.import.discovery.splitunknown",
                                    group.present_parts.len() as i64,
                                    &[("parts", solstone_i18n::Value::String(&parts))],
                                )
                            };
                            gbox.append(&label(&split_note));
                            if !group.rows.is_empty()
                                && group.rows.iter().all(|r| {
                                    r.kind == discovery_model::DiscoveryRowKind::TakeoutPhotos
                                })
                            {
                                let count_s = group.rows.len().to_string();
                                let photos_reason = label(&solstone_i18n::cardinal(
                                    "linux.window.takeoutphotos.discovery.reasonphotosgroup",
                                    group.rows.len() as i64,
                                    &[("display", solstone_i18n::Value::String(&count_s))],
                                ));
                                photos_reason.add_css_class("sol-faint");
                                gbox.append(&photos_reason);
                            }
                            let guidance = label(text!("linux.import.discovery.splitguidance"));
                            guidance.add_css_class("sol-faint");
                            gbox.append(&guidance);
                            for r in group.rows {
                                gbox.append(&self.build_discovery_row(
                                    r,
                                    &folder,
                                    confirmation,
                                    input,
                                ));
                            }
                            block.append(&gbox);
                        }
                    }
                }
            }
            discovery_model::DiscoveryEmptyKind::AllDismissed => {
                let empty = label(text!("linux.import.discovery.alldismissed"));
                empty.add_css_class("sol-faint");
                block.append(&empty);
            }
            discovery_model::DiscoveryEmptyKind::EmptyPartial => {
                let empty = label(&message!(
                    "linux.import.discovery.emptypartial",
                    "folder" => folder
                ));
                empty.add_css_class("sol-faint");
                block.append(&empty);
                let retry = self.discovery_button(
                    text!("linux.import.discovery.actioncheckagain"),
                    None,
                    &format!("discovery-retry-empty-{}", check.id),
                    false,
                    input.busy,
                );
                let p = self.clone();
                let cid = check.id.clone();
                retry.connect_clicked(move |_| {
                    if is_repeat {
                        p.emit_discovery_action("check_now", None);
                    } else {
                        p.emit_discovery_action("retry", Some(cid.clone()));
                    }
                });
                block.append(&retry);
            }
            discovery_model::DiscoveryEmptyKind::EmptyClean => {
                let empty = label(&message!(
                    "linux.import.discovery.emptyclean",
                    "folder" => folder
                ));
                empty.add_css_class("sol-faint");
                block.append(&empty);
            }
            discovery_model::DiscoveryEmptyKind::Other => {}
        }

        if let Some(skipped) = discovery_model::skipped_summary_kind(check) {
            let pbox = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let summary = match skipped {
                discovery_model::SkippedSummaryKind::Limit => {
                    message!("linux.import.discovery.skippedlimit", "folder" => folder)
                }
                discovery_model::SkippedSummaryKind::Counted(n) => solstone_i18n::cardinal(
                    "linux.import.discovery.skippedcounted",
                    n as i64,
                    &[("folder", solstone_i18n::Value::String(&folder))],
                ),
            };
            let sl = label(&summary);
            sl.add_css_class("sol-faint");
            pbox.append(&sl);
            let body = label(text!("linux.import.discovery.skippedbody"));
            body.add_css_class("sol-faint");
            pbox.append(&self.discovery_expander(
                &format!("skipped-{}", check.id),
                text!("linux.import.discovery.skippedtoggle"),
                &body,
            ));
            block.append(&pbox);
        }

        if !dismissed.is_empty() {
            let dlist = gtk::Box::new(gtk::Orientation::Vertical, 6);
            for row in &dismissed {
                let drow = gtk::Box::new(gtk::Orientation::Vertical, 4);
                let kind_lbl = label(discovery_model::row_kind_label(row.kind));
                kind_lbl.add_css_class("sol-faint");
                drow.append(&kind_lbl);
                drow.append(&name_label(&row.name));
                let dactions = ButtonRow::new();
                let recover = self.discovery_button(
                    text!("linux.import.discovery.actionshowagain"),
                    Some(&message!("linux.import.discovery.a11yrecover", "name" => &row.name)),
                    &format!("discovery-recover-{}", row.id),
                    false,
                    input.busy,
                );
                let p1 = self.clone();
                let rid = row.id.clone();
                recover.connect_clicked(move |_| {
                    p1.emit_discovery_action("recover", Some(rid.clone()))
                });
                dactions.append(&recover);

                let reveal = self.discovery_button(
                    text!("linux.import.discovery.actionreveal"),
                    Some(&message!("linux.import.discovery.a11yreveal", "name" => &row.name)),
                    &format!("discovery-reveal-dis-{}", row.id),
                    false,
                    input.busy,
                );
                let p2 = self.clone();
                let rid2 = row.id.clone();
                reveal.connect_clicked(move |_| {
                    p2.emit_discovery_action("reveal", Some(rid2.clone()))
                });
                dactions.append(&reveal);
                drow.append(&*dactions);
                dlist.append(&drow);
            }
            block.append(&self.discovery_expander(
                &format!("dismissed-{}", check.id),
                &message!("linux.import.discovery.dismissedtoggle", "count" => dismissed.len().to_string()),
                &dlist,
            ));
        }

        // Separate repeat opt-in card (one-time only, when repeat is off)
        if discovery_opt_in_visible(
            is_repeat,
            has_repeat_sibling,
            check,
            self.discovery_optin_dismissed.borrow().as_deref(),
        ) {
            let opt = gtk::Box::new(gtk::Orientation::Vertical, 6);
            opt.add_css_class("sol-discovery-optin");
            opt.append(&name_label(&message!(
                "linux.import.discovery.repeatoptinheading",
                "folder" => folder
            )));
            opt.append(&label(&if matches!(
                empty_kind,
                discovery_model::DiscoveryEmptyKind::EmptyClean
                    | discovery_model::DiscoveryEmptyKind::EmptyPartial
            ) {
                message!("linux.import.discovery.repeatoptinempty", "folder" => folder)
            } else {
                message!("linux.import.discovery.repeatoptinmatches", "folder" => folder)
            }));
            let oactions = ButtonRow::new();
            let enable = self.discovery_button(
                &message!("linux.import.discovery.repeatoptinenable", "folder" => folder),
                None,
                &format!("discovery-enable-repeat-{}", check.id),
                false,
                input.busy,
            );
            let p1 = self.clone();
            let cid = check.id.clone();
            enable.connect_clicked(move |_| {
                p1.emit_discovery_action("enable_repeat", Some(cid.clone()))
            });
            oactions.append(&enable);

            let not_now = self.discovery_button(
                text!("linux.import.discovery.repeatoptinnotnow"),
                None,
                &format!("discovery-optin-dismiss-{}", check.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            let cid2 = check.id.clone();
            not_now.connect_clicked(move |_| {
                *p2.discovery_optin_dismissed.borrow_mut() = Some(cid2.clone());
                p2.rerender_discovery_local();
            });
            oactions.append(&not_now);
            opt.append(&*oactions);
            block.append(&opt);
        }

        block
    }

    fn build_discovery_row(
        &self,
        row: &discovery_model::ImportDiscoveryRow,
        folder: &str,
        confirmation: Option<&discovery_model::ImportDiscoveryConfirmation>,
        input: &DiscoveryViewInput,
    ) -> gtk::Box {
        let rbox = gtk::Box::new(gtk::Orientation::Vertical, 4);
        rbox.add_css_class("sol-discovery-row");
        let is_confirming = discovery_model::can_render_whole_file_confirmation(row, confirmation);

        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let titles = gtk::Box::new(gtk::Orientation::Vertical, 2);
        titles.set_hexpand(true);
        let kind_text = discovery_model::row_kind_label_for_row(row);
        if !kind_text.is_empty() {
            let kind_lbl = label(kind_text);
            kind_lbl.add_css_class("sol-faint");
            titles.append(&kind_lbl);
        }
        titles.append(&name_label(&row.name));
        head.append(&titles);
        if row.oversize {
            let chip = label(text!("linux.import.discovery.oversizechip"));
            chip.set_wrap(false);
            chip.add_css_class("sol-discovery-chip");
            chip.set_valign(gtk::Align::Start);
            head.append(&chip);
        }
        rbox.append(&head);

        let date_str = row
            .modified
            .and_then(|ts| crate::format::format_unix_date(ts as i64));
        let meta_text = match (row.size, date_str.as_deref()) {
            (Some(sz), Some(dt)) => message!(
                "linux.import.discovery.metasized",
                "folder" => folder,
                "size" => discovery_model::format_binary_size(sz),
                "date" => dt
            ),
            (None, Some(dt)) => message!(
                "linux.import.discovery.metaunsized",
                "folder" => folder,
                "date" => dt
            ),
            (Some(sz), None) => format!("{folder} · {}", discovery_model::format_binary_size(sz)),
            (None, None) => folder.to_owned(),
        };
        let meta = label(&meta_text);
        meta.add_css_class("sol-faint");
        rbox.append(&meta);

        if row.oversize {
            let limit = discovery_model::format_binary_size(
                row.size_limit
                    .unwrap_or(discovery_model::DEFAULT_TRANSFER_LIMIT_BYTES),
            );
            let detail = if let Some(sz) = row.size {
                message!(
                    "linux.import.discovery.oversizedetailsized",
                    "size" => discovery_model::format_binary_size(sz),
                    "limit" => limit
                )
            } else {
                message!("linux.import.discovery.oversizedetailunsized", "limit" => limit)
            };
            let dl = label(&detail);
            dl.add_css_class("sol-faint");
            rbox.append(&dl);
        } else {
            let reason_text = discovery_model::row_reason_text(row);
            if !reason_text.is_empty() {
                let reason = label(reason_text);
                reason.add_css_class("sol-faint");
                rbox.append(&reason);
            }
            if let Some(guarantee_text) = discovery_model::row_guarantee_text(row) {
                let guarantee = label(guarantee_text);
                guarantee.add_css_class("sol-faint");
                rbox.append(&guarantee);
            }
            if !is_confirming && let Some(caveat) = discovery_model::row_mixed_caveat(row) {
                let cv = label(caveat);
                cv.add_css_class("sol-ink");
                rbox.append(&cv);
            }
        }

        if is_confirming && let Some(confirm) = confirmation {
            let cbox = gtk::Box::new(gtk::Orientation::Vertical, 6);
            cbox.add_css_class("sol-discovery-confirm");

            let dest_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            dest_row.set_valign(gtk::Align::Center);
            let dlabel = label(text!("linux.import.discovery.confirmdestination"));
            dlabel.add_css_class("sol-faint");
            dest_row.append(&dlabel);

            if let Some(mark) = &input.local_mark
                && discovery_model::mark_matches_destination(
                    Some(&mark.words),
                    &confirm.destination,
                )
            {
                let chips = crate::mark_card::mark_chips_area();
                crate::mark_card::show_mark_chips(&chips, mark);
                dest_row.append(&chips);
            }
            dest_row.append(&name_label(&confirm.destination));
            cbox.append(&dest_row);

            let cbody = label(&discovery_model::confirmation_body_text(row));
            cbody.add_css_class("sol-ink");
            cbox.append(&cbody);

            let cactions = ButtonRow::new();
            let go = self.discovery_button(
                discovery_model::confirmation_primary_label(row),
                None,
                &format!("discovery-confirm-{}", confirm.id),
                true,
                input.busy,
            );
            let p1 = self.clone();
            let cid = confirm.id.clone();
            go.connect_clicked(move |_| p1.emit_discovery_action("confirm", Some(cid.clone())));
            cactions.append(&go);

            let leave = self.discovery_button(
                text!("linux.import.discovery.confirmbtnleave"),
                None,
                &format!("discovery-leave-{}", row.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            leave.connect_clicked(move |_| p2.emit_discovery_action("leave", None));
            cactions.append(&leave);

            cbox.append(&*cactions);
            rbox.append(&cbox);
        } else {
            let dual_notes = if row.kind == discovery_model::DiscoveryRowKind::TakeoutPhotos
                && discovery_model::row_can_choose(row)
            {
                discovery_model::effective_photos_notes_kind(row)
            } else {
                None
            };
            let primary_row = ButtonRow::new();
            primary_row.set_margin_top(4);
            if discovery_model::row_can_choose(row) {
                let is_photos = matches!(
                    discovery_model::row_action_mode(row),
                    discovery_model::DiscoveryRowActionMode::TakeoutPhotosInPlace { .. }
                );
                let action_name = if is_photos {
                    "prepare_photos"
                } else {
                    "choose"
                };
                let case_b_notes = (!is_photos)
                    .then(|| discovery_model::effective_photos_notes_kind(row))
                    .flatten();
                let btn_label = if is_photos {
                    text!("linux.window.takeoutphotos.discovery.action.scanphotos")
                } else if let Some(notes_kind) = case_b_notes {
                    discovery_model::explicit_notes_action_label(notes_kind)
                } else {
                    text!("linux.import.discovery.actionimport")
                };
                let a11y_label = if is_photos {
                    message!("linux.window.takeoutphotos.discovery.a11y.scanphotos", "name" => &row.name)
                } else if let Some(notes_kind) = case_b_notes {
                    discovery_model::explicit_notes_a11y_label(notes_kind, &row.name)
                } else {
                    message!("linux.import.discovery.a11yimport", "name" => &row.name)
                };
                let choose = self.discovery_button(
                    btn_label,
                    Some(&a11y_label),
                    &format!("discovery-choose-{}", row.id),
                    true,
                    input.busy,
                );
                let p = self.clone();
                let rid = row.id.clone();
                choose.connect_clicked(move |_| {
                    p.emit_discovery_action(action_name, Some(rid.clone()))
                });
                primary_row.append(&choose);

                if let Some(notes_kind) = dual_notes {
                    let notes_a11y =
                        discovery_model::explicit_notes_a11y_label(notes_kind, &row.name);
                    let import_notes = self.discovery_button(
                        discovery_model::explicit_notes_action_label(notes_kind),
                        Some(&notes_a11y),
                        &format!("discovery-choose-notes-{}", row.id),
                        false,
                        input.busy,
                    );
                    let pn = self.clone();
                    let rid_n = row.id.clone();
                    import_notes.connect_clicked(move |_| {
                        pn.emit_discovery_action("choose", Some(rid_n.clone()))
                    });
                    primary_row.append(&import_notes);
                }
            }
            let reveal = self.discovery_button(
                text!("linux.import.discovery.actionreveal"),
                Some(&message!("linux.import.discovery.a11yreveal", "name" => &row.name)),
                &format!("discovery-reveal-{}", row.id),
                false,
                input.busy,
            );
            let p2 = self.clone();
            let rid2 = row.id.clone();
            reveal.connect_clicked(move |_| p2.emit_discovery_action("reveal", Some(rid2.clone())));

            let dismiss = self.discovery_button(
                text!("linux.import.discovery.actiondismiss"),
                Some(&message!("linux.import.discovery.a11ydismiss", "name" => &row.name)),
                &format!("discovery-dismiss-{}", row.id),
                false,
                input.busy,
            );
            let p3 = self.clone();
            let rid3 = row.id.clone();
            dismiss
                .connect_clicked(move |_| p3.emit_discovery_action("dismiss", Some(rid3.clone())));

            if dual_notes.is_some() {
                let stack = gtk::Box::new(gtk::Orientation::Vertical, 6);
                let secondary_row = ButtonRow::new();
                secondary_row.append(&reveal);
                secondary_row.append(&dismiss);
                stack.append(&*primary_row);
                stack.append(&*secondary_row);
                rbox.append(&stack);
            } else {
                primary_row.append(&reveal);
                primary_row.append(&dismiss);
                rbox.append(&*primary_row);
            }
        }

        rbox
    }

    pub fn open_file_picker(&self) {
        if self.store_down.get() || self.chooser.borrow().is_some() {
            return;
        }
        let Some(window) = self
            .choose
            .root()
            .or_else(|| self.widget.root())
            .and_downcast::<gtk::Window>()
        else {
            return;
        };
        let chooser = gtk::FileChooserNative::new(
            Some(text!("linux.window.choosefiles")),
            Some(&window),
            gtk::FileChooserAction::Open,
            Some(text!("linux.window.choosefiles")),
            Some(text!("linux.window.cancel")),
        );
        chooser.set_select_multiple(true);
        let page = self.clone();
        let chooser_for_close = self.chooser.clone();
        chooser.connect_response(move |chooser, response| {
            if response == gtk::ResponseType::Accept {
                let files = chooser.files();
                let paths = file_paths(
                    (0..files.n_items()).filter_map(|i| files.item(i).and_downcast::<gio::File>()),
                );
                page.add(paths);
            }
            chooser.destroy();
            chooser_for_close.borrow_mut().take();
        });
        chooser.show();
        *self.chooser.borrow_mut() = Some(chooser);
    }

    pub fn focus_entry(&self) -> bool {
        if self.choose.is_visible() && self.choose.is_sensitive() {
            self.choose.grab_focus()
        } else {
            false
        }
    }

    fn open_journal_path(&self, path: String) {
        if !self.more_box.get_visible() {
            crate::deck::show_journal();
            return;
        }
        self.clear_step();
        let page = self.clone();
        let token = crate::window_keys::press_token();
        glib::MainContext::default().spawn_local(async move {
            let opened = match crate::dbus_session::session_client().await {
                Ok(client) => crate::dbus_session::note_result(
                    &client,
                    client.open_journal_in_front(Some(&path), &token).await,
                )
                .ok()
                .is_some_and(|reply| crate::copy_map::map_open_journal_outcome(&reply).is_none()),
                Err(_) => false,
            };
            if opened {
                if let Some(cb) = page.on_journal_opened.borrow().as_ref() {
                    cb();
                }
            } else {
                page.fail(solstone_linux::import::step_error());
            }
        });
    }

    fn fail(&self, text: &str) {
        self.error.set_text(if self.store_down.get() {
            solstone_linux::import::store_error()
        } else {
            text
        });
        self.error.set_visible(true);
    }

    fn clear_step(&self) {
        if !self.store_down.get() {
            self.error.set_text("");
            self.error.set_visible(false);
        }
    }

    async fn reload(&self, client: &ControlClient) {
        if let Ok(raw) = crate::dbus_session::note_result(client, client.import_state().await)
            && let Ok(document) = serde_json::from_str::<ImportDocument>(&raw)
        {
            let extra = self.extra_staged.borrow().clone();
            self.refresh_document(&document, &extra, self.last_offline.get());
        }
    }

    pub fn add(&self, paths: Vec<String>) {
        if self.store_down.get() {
            self.fail(solstone_linux::import::store_error());
            return;
        }
        if paths.is_empty() {
            return;
        }
        self.choose.set_sensitive(false);
        self.clear_step();
        let page = self.clone();
        glib::MainContext::default().spawn_local(async move {
            let success = match crate::dbus_session::session_client().await {
                Ok(client) => {
                    let success = ok(&client, client.import_files(paths).await);
                    page.reload(&client).await;
                    success
                }
                Err(_) => false,
            };
            if !success {
                page.fail(solstone_linux::import::step_error());
            }
            if success {
                page.clear_step();
            }
            page.choose.set_sensitive(!page.store_down.get());
        });
    }

    pub fn update_intake(&self, intake: &IntakeFile) {
        let (so_far, last) = import_facts(intake);
        if let Some(text) = &so_far {
            self.so_far.set_text(text);
            self.so_far_row.set_visible(true);
        } else {
            self.so_far_row.set_visible(false);
        }
        if let Some(text) = &last {
            self.last.set_text(text);
            self.last_row.set_visible(true);
        } else {
            self.last_row.set_visible(false);
        }
        self.facts_box
            .set_visible(!self.store_down.get() && (so_far.is_some() || last.is_some()));
    }

    pub fn refresh(
        &self,
        document: &ImportDocument,
        extra_staged: &[CatalogStagedReview],
        offline: bool,
        intake: &IntakeFile,
    ) {
        *self.extra_staged.borrow_mut() = extra_staged.to_vec();
        self.refresh_document(document, extra_staged, offline);
        self.update_intake(intake);
    }

    fn refresh_document(
        &self,
        document: &ImportDocument,
        extra_staged: &[CatalogStagedReview],
        offline: bool,
    ) {
        self.last_offline.set(offline);
        let encoded = serde_json::to_string(document).expect("import document serializes");
        let staged_encoded = serde_json::to_string(extra_staged).expect("staged reviews serialize");
        let cache_key = (encoded, staged_encoded, offline, minute_bucket());
        if self.model.borrow().as_ref() == Some(&cache_key) {
            return;
        }
        *self.model.borrow_mut() = Some(cache_key);

        let layout = pane_layout(document, extra_staged);
        self.choose
            .set_sensitive(!document.adding && !document.store_error);
        self.more_box.set_visible(layout.show_more_imports);

        self.addition
            .set_text(document.addition.as_deref().unwrap_or(""));
        self.addition
            .set_visible(document.addition.is_some() && !document.store_error);
        clear_box(&self.intake_refused);
        for refusal in &document.intake_refused {
            let line = label(&refusal.line());
            line.add_css_class("sol-faint");
            self.intake_refused.append(&line);
        }
        self.intake_refused.set_visible(
            document.addition.is_some()
                && !document.store_error
                && !document.intake_refused.is_empty(),
        );

        let was_down = self.store_down.replace(document.store_error);
        if was_down && !document.store_error {
            self.clear_step();
        }
        self.notice
            .set_visible(document.interrupted && !document.store_error);
        self.reopen_store.set_visible(document.store_error);

        if document.store_error {
            self.fail(solstone_linux::import::store_error());
        }

        // 1. waiting for your review
        self.review_card.set_visible(layout.show_review_card);
        clear_box(&self.review_rows);
        if layout.show_review_card {
            if !document.paired_confirmed {
                self.review_rows.append(&crate::welcome::journal_button());
            }
            let mut rendered = 0usize;
            for row in document.rows.iter().filter(|r| is_review_row(r)) {
                if rendered > 0 {
                    self.review_rows
                        .append(&gtk::Separator::new(gtk::Orientation::Horizontal));
                }
                self.review_rows.append(&self.build_review_row(row));
                rendered += 1;
            }
            for staged in shell_model::merge_staged_reviews(&document.rows, extra_staged) {
                if rendered > 0 {
                    self.review_rows
                        .append(&gtk::Separator::new(gtk::Orientation::Horizontal));
                }
                self.review_rows
                    .append(&self.build_staged_review_row(&staged));
                rendered += 1;
            }
        }

        // 2. on this device (hidden when empty)
        self.device_section.set_visible(layout.show_device_section);
        clear_box(&self.rows);
        if layout.show_device_section {
            if let Some(hold) = queue_hold_line(document, offline) {
                self.queue_hold.set_text(hold);
                self.queue_hold.set_visible(true);
            } else {
                self.queue_hold.set_text("");
                self.queue_hold.set_visible(false);
            }
            for row in sort_device_rows(&document.rows) {
                self.rows.append(&self.build_device_row(row));
            }
        } else {
            self.queue_hold.set_visible(false);
        }

        // 3. recent (24h, up to 5)
        self.recent_section.set_visible(layout.show_recent_section);
        clear_box(&self.recent_rows);
        if layout.show_recent_section {
            let shown = document.recent_receipts.len().min(RECENT_DISPLAY_LIMIT);
            self.recent_empty.set_visible(shown == 0);
            self.recent_rows.set_visible(shown > 0);
            for receipt in document.recent_receipts.iter().take(RECENT_DISPLAY_LIMIT) {
                self.recent_rows.append(&self.build_recent_row(receipt));
            }
            self.all_history.set_visible(layout.show_all_history);
        }
    }

    fn build_review_row(&self, row: &ImportRow) -> gtk::Box {
        let expired = is_expired_review(row);
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 4);
        box_.append(&name_label(&row.name));

        let status = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mark = mark_widget();
        apply_mark_kind(
            &mark,
            if expired {
                MarkKind::Expired
            } else {
                MarkKind::Review
            },
        );
        let state_label = label(if expired {
            text!("linux.import.expired")
        } else {
            text!("linux.import.readytoreview")
        });
        state_label.add_css_class("sol-state");
        state_label.add_css_class("sol-review-word");
        status.append(&mark);
        status.append(&state_label);
        box_.append(&status);

        let detail = label(review_detail(row));
        detail.add_css_class("sol-faint");
        box_.append(&detail);

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_margin_top(4);
        if expired {
            let send_again = labeled_button(
                text!("linux.import.sendagain"),
                &shell_model::import_send_again_a11y(&row.name),
            );
            send_again.add_css_class("sol-action");
            send_again.add_css_class("sol-primary");
            send_again.set_sensitive(row.can_retry);
            self.wire_retry(&send_again, row.id.clone());
            actions.append(&send_again);
        } else {
            let review = labeled_button(
                text!("linux.import.reviewinjournal"),
                &shell_model::import_review_a11y(&row.name),
            );
            review.add_css_class("sol-action");
            review.add_css_class("sol-primary");
            let page = self.clone();
            let target = review_target_path(row);
            review.connect_clicked(move |_| page.open_journal_path(target.clone()));
            review.set_visible(self.more_box.get_visible());
            actions.append(&review);
        }

        let remove = labeled_button(
            import_remove_action_label(),
            &shell_model::import_remove_a11y(&row.name),
        );
        remove.add_css_class("sol-action");
        remove.set_sensitive(row.can_remove);
        let page = self.clone();
        let row_clone = row.clone();
        remove.connect_clicked(move |_| page.confirm_remove(row_clone.clone()));
        actions.append(&remove);

        box_.append(&actions);
        box_
    }

    fn build_staged_review_row(&self, review: &CatalogStagedReview) -> gtk::Box {
        let title = shell_model::staged_review_title(review);
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 4);
        box_.append(&name_label(title));

        let status = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mark = mark_widget();
        apply_mark_kind(&mark, MarkKind::Review);
        let state_label = label(text!("linux.import.readytoreview"));
        state_label.add_css_class("sol-state");
        state_label.add_css_class("sol-review-word");
        status.append(&mark);
        status.append(&state_label);
        box_.append(&status);

        let detail = label(&shell_model::staged_review_detail(review));
        detail.add_css_class("sol-faint");
        box_.append(&detail);

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        actions.set_margin_top(4);
        let button = labeled_button(
            text!("linux.import.reviewinjournal"),
            &shell_model::import_review_a11y(title),
        );
        button.add_css_class("sol-action");
        button.add_css_class("sol-primary");
        let page = self.clone();
        let target = staged_review_target_path(review);
        button.connect_clicked(move |_| page.open_journal_path(target.clone()));
        actions.append(&button);
        box_.append(&actions);
        box_
    }

    fn build_device_row(&self, row: &ImportRow) -> gtk::Box {
        let box_ = gtk::Box::new(gtk::Orientation::Vertical, 4);
        box_.add_css_class("sol-import-row");
        box_.append(&name_label(&row.name));

        let status = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mark = mark_widget();
        let (mark_kind, state_text, word_class) = match row.state.as_str() {
            "needs attention" => (
                MarkKind::Diamond,
                text!("linux.import.attention"),
                "sol-attn",
            ),
            "sending" if row.transfer_phase.as_deref() == Some("checking") => {
                (MarkKind::Dot, text!("linux.import.checkingfile"), "sol-ink")
            }
            "sending" => (MarkKind::Dot, text!("linux.import.sending"), "sol-ink"),
            _ if row.resumable && row.transfer_phase.as_deref() == Some("paused") => {
                (MarkKind::Ring, text!("linux.import.paused"), "sol-faint")
            }
            _ => (MarkKind::Ring, text!("linux.import.waiting"), "sol-faint"),
        };
        apply_mark_kind(&mark, mark_kind);
        let state_label = label(state_text);
        state_label.add_css_class("sol-state");
        state_label.add_css_class(word_class);
        status.append(&mark);
        status.append(&state_label);
        if row.size_bytes > 0
            && row.state != "sending"
            && row.transfer_phase.as_deref() != Some("paused")
        {
            status.append(&label(&shell_model::format_transfer_bytes(row.size_bytes)));
        }
        box_.append(&status);

        if let Some(fraction) = transfer_progress_fraction(row) {
            let progress = gtk::ProgressBar::new();
            progress.set_fraction(fraction);
            progress.add_css_class("sol-import-progress");
            if row.transfer_phase.as_deref() == Some("paused") {
                progress.add_css_class("sol-import-progress-paused");
            }
            box_.append(&progress);
        }

        if let Some(detail_text) = device_row_detail(row) {
            let detail = label(&detail_text);
            detail.add_css_class("sol-faint");
            box_.append(&detail);
        }

        if row.can_cancel {
            let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            actions.set_margin_top(2);
            let cancel = labeled_button(
                text!("linux.window.cancel"),
                &shell_model::import_cancel_a11y(&row.name),
            );
            cancel.add_css_class("sol-action");
            self.wire_cancel(&cancel, row.id.clone());
            actions.append(&cancel);
            box_.append(&actions);
        } else if row.state != "sending" && (row.can_remove || row.can_retry) {
            let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            actions.set_margin_top(2);
            if row.can_retry {
                let retry = labeled_button(
                    text!("linux.window.trynow"),
                    &shell_model::import_try_now_a11y(&row.name),
                );
                retry.add_css_class("sol-action");
                self.wire_retry(&retry, row.id.clone());
                actions.append(&retry);
            }
            let remove = labeled_button(
                text!("linux.window.remove"),
                &shell_model::import_remove_a11y(&row.name),
            );
            remove.add_css_class("sol-action");
            remove.set_sensitive(row.can_remove);
            let page = self.clone();
            let row_clone = row.clone();
            remove.connect_clicked(move |_| page.confirm_remove(row_clone.clone()));
            actions.append(&remove);
            box_.append(&actions);
        }

        box_
    }

    fn build_recent_row(&self, receipt: &RecentReceipt) -> gtk::Widget {
        let rel = shell_model::format_relative_millis(receipt.delivered_at_epoch_ms);
        let sub_text = recent_subtitle(receipt.outcome, &rel);
        let target = recent_target_path(receipt).filter(|_| self.more_box.get_visible());
        let a11y = recent_accessible_label(receipt, &rel, target.is_some());

        let content = if target.is_some() {
            gtk::Box::new(gtk::Orientation::Horizontal, 8)
        } else {
            labeled_group_box(gtk::Orientation::Horizontal, 8, &a11y)
        };
        let mark = mark_widget();
        apply_mark_kind(&mark, recent_mark_kind(receipt.outcome));
        mark.set_valign(gtk::Align::Start);
        mark.set_margin_top(4);
        content.append(&mark);

        let lines = gtk::Box::new(gtk::Orientation::Vertical, 1);
        lines.set_hexpand(true);
        lines.append(&name_label(&receipt.filename));
        let sub = label(&sub_text);
        sub.add_css_class(recent_subtitle_class(receipt.outcome));
        lines.append(&sub);
        content.append(&lines);

        if let Some(target) = target {
            let chevron = gtk::Label::new(Some("›"));
            chevron.add_css_class("sol-faint");
            chevron.set_valign(gtk::Align::Center);
            content.append(&chevron);

            let button = labeled_button("", &a11y);
            button.add_css_class("sol-recent-row");
            button.set_has_frame(false);
            button.set_halign(gtk::Align::Fill);
            button.set_child(Some(&content));
            let page = self.clone();
            button.connect_clicked(move |_| page.open_journal_path(target.clone()));
            button.upcast()
        } else {
            content.add_css_class("sol-recent-row-static");
            content.upcast()
        }
    }

    fn wire_cancel(&self, button: &gtk::Button, id: String) {
        let page = self.clone();
        button.connect_clicked(move |button| {
            page.clear_step();
            button.set_sensitive(false);
            let page = page.clone();
            let id = id.clone();
            let button = button.clone();
            glib::MainContext::default().spawn_local(async move {
                let success = match crate::dbus_session::session_client().await {
                    Ok(client) => {
                        let success = ok(&client, client.import_cancel(&id).await);
                        page.reload(&client).await;
                        success
                    }
                    Err(_) => false,
                };
                if !success {
                    page.fail(solstone_linux::import::step_error());
                    button.set_sensitive(true);
                } else {
                    page.clear_step();
                }
            });
        });
    }

    fn wire_retry(&self, button: &gtk::Button, id: String) {
        let page = self.clone();
        button.connect_clicked(move |button| {
            page.clear_step();
            button.set_sensitive(false);
            let page = page.clone();
            let id = id.clone();
            let button = button.clone();
            glib::MainContext::default().spawn_local(async move {
                let success = match crate::dbus_session::session_client().await {
                    Ok(client) => {
                        let success = ok(&client, client.import_retry(&id).await);
                        page.reload(&client).await;
                        success
                    }
                    Err(_) => false,
                };
                if !success {
                    page.fail(solstone_linux::import::step_error());
                } else {
                    page.clear_step();
                }
                button.set_sensitive(true);
            });
        });
    }

    fn confirm_remove(&self, row: ImportRow) {
        self.clear_step();
        let page = self.clone();
        glib::MainContext::default().spawn_local(async move {
            let Ok(client) = crate::dbus_session::session_client().await else {
                page.fail(solstone_linux::import::step_error());
                return;
            };
            let confirmation = crate::dbus_session::note_result(
                &client,
                client.import_begin_remove(&row.id).await,
            )
            .ok()
            .and_then(|raw| serde_json::from_str::<Option<RemoveConfirmation>>(&raw).ok());
            match confirmation {
                Some(Some(confirmation)) => page.present_remove(confirmation),
                Some(None) => page.reload(&client).await,
                None => page.fail(solstone_linux::import::step_error()),
            }
        });
    }

    fn present_remove(&self, confirmation: RemoveConfirmation) {
        let Some(window) = self.widget.root().and_downcast::<gtk::Window>() else {
            return;
        };
        let dialog = gtk::MessageDialog::builder()
            .transient_for(&window)
            .modal(true)
            .text(message!("linux.window.remove.vf022f0fa", "value1" => confirmation.row.name))
            .secondary_text(warning(&confirmation.row))
            .build();
        dialog.add_button(text!("linux.window.cancel"), gtk::ResponseType::Cancel);
        dialog.add_button(import_remove_action_label(), gtk::ResponseType::Accept);
        dialog.set_default_response(gtk::ResponseType::Cancel);
        let error = label(solstone_linux::import::remove_error());
        error.add_css_class("sol-attn");
        error.set_visible(false);
        dialog.content_area().append(&error);
        let page = self.clone();
        dialog.connect_response(move |dialog, response| {
            error.set_visible(false);
            dialog.set_response_sensitive(gtk::ResponseType::Accept, false);
            let dialog = dialog.clone();
            let confirmation = confirmation.clone();
            let page = page.clone();
            let error = error.clone();
            glib::MainContext::default().spawn_local(async move {
                if response != gtk::ResponseType::Accept {
                    if let Ok(client) = crate::dbus_session::session_client().await {
                        let _ = crate::dbus_session::note_result(
                            &client,
                            client
                                .import_cancel_remove(&confirmation.row.id, &confirmation.token)
                                .await,
                        );
                        dialog.close();
                        page.reload(&client).await;
                    } else {
                        dialog.close();
                    }
                    return;
                }
                if let Ok(client) = crate::dbus_session::session_client().await {
                    let result = crate::dbus_session::note_result(
                        &client,
                        client
                            .import_remove(
                                &confirmation.row.id,
                                &confirmation.token,
                                confirmation.row.may_have_saved,
                            )
                            .await,
                    );
                    if result.ok().as_deref() == Some("removed") {
                        dialog.close();
                        page.reload(&client).await;
                        return;
                    }
                }
                error.set_visible(true);
                dialog.set_response_sensitive(gtk::ResponseType::Accept, true);
            });
        });
        dialog.present();
    }
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn warning(row: &ImportRow) -> &'static str {
    if row.missing {
        text!("linux.window.thecopyisalreadygonesothis")
    } else if is_review_row(row) {
        text!("linux.import.removereadytoreview")
    } else if row.may_have_saved {
        text!("linux.window.thisremovesthecopyonthisdevice")
    } else {
        text!("linux.window.thisremovesthecopyonthisdevice.v558a0c4f")
    }
}

fn focus_descendant_by_name(root: &impl IsA<gtk::Widget>, target: &str) -> bool {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if widget.widget_name() == target {
            return widget.grab_focus();
        }
        if focus_descendant_by_name(&widget, target) {
            return true;
        }
        child = widget.next_sibling();
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_row(id: &str, name: &str, state: &str) -> ImportRow {
        ImportRow {
            id: id.into(),
            name: name.into(),
            state: state.into(),
            can_remove: state != "sending",
            ..ImportRow::default()
        }
    }

    #[test]
    fn file_list_keeps_unsupported_and_nonlocal_inputs_visible_to_intake() {
        let paths = file_paths([
            gio::File::for_path("/tmp/note.txt"),
            gio::File::for_path("/tmp/movie.mp4"),
            gio::File::for_uri("https://example.invalid/file"),
        ]);
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[1], "/tmp/movie.mp4");
        assert_eq!(paths[2], "https://example.invalid/file");
        assert_eq!(
            drop_paths(&gio::File::for_path("/tmp/movie.mp4").to_value()).unwrap(),
            vec!["/tmp/movie.mp4"]
        );
        assert!(drop_paths(&42i32.to_value()).is_none());
    }

    #[test]
    fn a_name_that_is_not_utf8_is_handed_over_byte_for_byte() {
        use std::os::unix::ffi::OsStrExt;
        let named = std::ffi::OsStr::from_bytes(b"/tmp/a b/caf\xff #1?.txt");
        assert_eq!(
            file_paths([
                gio::File::for_path(named),
                gio::File::for_path("/tmp/a b/caf\u{fffd} #1?.txt"),
            ]),
            [
                "file:///tmp/a%20b/caf%FF%20%231%3F.txt",
                "/tmp/a b/caf\u{fffd} #1?.txt"
            ]
        );
    }

    #[test]
    fn pane_layout_hides_more_imports_when_unconfirmed_and_hides_empty_device_section() {
        let unpaired = ImportDocument {
            paired_confirmed: false,
            ..ImportDocument::default()
        };
        let layout = pane_layout(&unpaired, &[]);
        assert!(!layout.show_more_imports);
        assert!(!layout.show_all_history);
        assert!(!layout.show_review_card);
        assert!(!layout.show_device_section);
        assert!(!layout.show_recent_section);

        let paired_with_review_only = ImportDocument {
            paired_confirmed: true,
            ready_to_review: 1,
            rows: vec![ImportRow {
                import_id: Some("20261121_181500".into()),
                review_kind: Some("body_confirmation_required".into()),
                ..sample_row("1", "export.zip", "ready to review")
            }],
            ..ImportDocument::default()
        };
        let layout = pane_layout(&paired_with_review_only, &[]);
        assert!(layout.show_more_imports);
        assert!(layout.show_all_history);
        assert!(layout.show_review_card);
        assert!(!layout.show_device_section);
        assert_eq!(layout.review_count, 1);
        assert_eq!(layout.device_count, 0);
    }

    #[test]
    fn pane_layout_merges_journal_staged_reviews_with_dedup_and_store_error_guard() {
        let local_doc = ImportDocument {
            paired_confirmed: true,
            ready_to_review: 1,
            rows: vec![
                ImportRow {
                    import_id: Some("20261121_181500".into()),
                    ..sample_row("1", "local.zip", "ready to review")
                },
                sample_row("2", "queued.zip", "waiting"),
            ],
            ..ImportDocument::default()
        };
        let extra = vec![
            CatalogStagedReview {
                id: "20261121_181500".into(),
                source: "day_one".into(),
                display_name: "Day One".into(),
                file_name: "local.zip".into(),
                days: Some(3),
                thoughts: Some(12),
                href: "/app/import/20261121_181500".into(),
            },
            CatalogStagedReview {
                id: "20261121_190000".into(),
                source: "notion".into(),
                display_name: "Notion".into(),
                file_name: "remote.zip".into(),
                days: Some(9),
                thoughts: Some(45),
                href: "/app/import/20261121_190000".into(),
            },
        ];
        let layout = pane_layout(&local_doc, &extra);
        assert!(layout.show_review_card);
        assert_eq!(layout.review_count, 2);
        assert_eq!(layout.device_count, 1);
        assert_eq!(
            staged_review_target_path(&extra[1]),
            "/app/import/20261121_190000"
        );

        let down = ImportDocument {
            store_error: true,
            ..local_doc
        };
        let down_layout = pane_layout(&down, &extra);
        assert!(!down_layout.show_review_card);
        assert_eq!(down_layout.review_count, 0);
    }

    #[test]
    fn device_rows_sort_actionable_first_and_exclude_review_rows() {
        let rows = vec![
            sample_row("w", "later.zip", "waiting"),
            sample_row("r", "export.zip", "ready to review"),
            sample_row("s", "notes.md", "sending"),
            sample_row("a", "broken.bin", "needs attention"),
            sample_row("e", "old.zip", "review expired"),
        ];
        let sorted = sort_device_rows(&rows);
        let ids: Vec<&str> = sorted.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "s", "w"]);
    }

    #[test]
    fn review_details_targets_and_remove_warnings_match_locked_copy() {
        let body_confirm = ImportRow {
            import_id: Some("20261121_181500".into()),
            review_kind: Some("body_confirmation_required".into()),
            ..sample_row("1", "export.zip", "ready to review")
        };
        assert_eq!(
            review_detail(&body_confirm),
            "saved in your journal. review within an hour before your journal removes the waiting copy."
        );
        assert_eq!(
            review_target_path(&body_confirm),
            "/app/import/20261121_181500"
        );
        assert_eq!(
            warning(&body_confirm),
            "this removes the copy on this device. the waiting copy in your journal stays there until you discard it or it expires."
        );

        let generic_confirm = ImportRow {
            import_id: Some("20261121_181501".into()),
            review_kind: Some("confirmation_required".into()),
            ..sample_row("2", "notes.enex", "ready to review")
        };
        assert_eq!(
            review_detail(&generic_confirm),
            "saved in your journal. preview and confirm to start."
        );

        let expired = ImportRow {
            import_id: Some("20261121_181500".into()),
            review_kind: Some("body_confirmation_required".into()),
            review_expired: true,
            ..sample_row("3", "export.zip", "review expired")
        };
        assert_eq!(
            review_detail(&expired),
            "the waiting copy in your journal expired. this device still holds the file."
        );
        assert_eq!(
            warning(&expired),
            "this removes the copy on this device. the waiting copy in your journal stays there until you discard it or it expires."
        );

        let local_only = sample_row("4", "photo.jpg", "waiting");
        assert_eq!(
            warning(&local_only),
            "this removes the copy on this device, so it won't reach your journal."
        );

        let missing = ImportRow {
            missing: true,
            ..sample_row("5", "gone.jpg", "needs attention")
        };
        assert_eq!(
            warning(&missing),
            "the copy is already gone, so this only clears it from here."
        );
    }

    #[test]
    fn recent_target_path_validates_import_id_and_queue_hold_handles_offline() {
        let good = RecentReceipt {
            filename: "export.zip".into(),
            import_id: Some("20261121_181500".into()),
            instance_id: "inst".into(),
            delivered_at_epoch_ms: 1_700_000_000_000,
            outcome: RecentReceiptOutcome::Arrived,
        };
        assert_eq!(
            recent_target_path(&good).as_deref(),
            Some("/app/import/20261121_181500")
        );
        let bad = RecentReceipt {
            import_id: Some("../settings".into()),
            ..good.clone()
        };
        assert_eq!(recent_target_path(&bad), None);

        // Recent row markers, classes, subtitles, and a11y labels distinguish all three outcomes.
        assert_eq!(
            recent_mark_kind(RecentReceiptOutcome::Arrived),
            MarkKind::Arrived
        );
        assert_ne!(
            recent_mark_kind(RecentReceiptOutcome::Arrived),
            MarkKind::Good
        );
        assert_ne!(
            recent_mark_kind(RecentReceiptOutcome::Arrived),
            MarkKind::Ring
        );
        assert_ne!(
            recent_mark_kind(RecentReceiptOutcome::Arrived),
            MarkKind::Diamond
        );
        assert_eq!(
            recent_mark_kind(RecentReceiptOutcome::Completed),
            MarkKind::Good
        );
        assert_eq!(
            recent_mark_kind(RecentReceiptOutcome::Failed),
            MarkKind::Diamond
        );
        assert_eq!(
            recent_subtitle_class(RecentReceiptOutcome::Arrived),
            "sol-faint"
        );
        assert_eq!(
            recent_subtitle_class(RecentReceiptOutcome::Completed),
            "sol-faint"
        );
        assert_eq!(
            recent_subtitle_class(RecentReceiptOutcome::Failed),
            "sol-attn"
        );

        let outcomes = [
            RecentReceiptOutcome::Arrived,
            RecentReceiptOutcome::Completed,
            RecentReceiptOutcome::Failed,
        ];
        let mut rel_subtitles = Vec::new();
        let mut bare_subtitles = Vec::new();
        let mut openable_a11y = Vec::new();
        let mut plain_a11y = Vec::new();
        for outcome in outcomes {
            let receipt = RecentReceipt {
                outcome,
                ..good.clone()
            };
            let rel_sub = recent_subtitle(outcome, "4 min ago");
            let bare_sub = recent_subtitle(outcome, "");
            assert!(rel_sub.contains("4 min ago") && !rel_sub.contains("linux.import."));
            assert!(!bare_sub.is_empty() && !bare_sub.contains("linux.import."));
            assert_ne!(rel_sub, bare_sub);
            rel_subtitles.push(rel_sub);
            bare_subtitles.push(bare_sub);

            let open = recent_accessible_label(&receipt, "4 min ago", true);
            let plain = recent_accessible_label(&receipt, "4 min ago", false);
            let fallback_plain = recent_accessible_label(&receipt, "", false);
            assert!(open.contains("export.zip") && open.contains("4 min ago"));
            assert!(plain.contains("export.zip") && plain.contains("4 min ago"));
            assert!(fallback_plain.contains("export.zip"));
            assert!(!fallback_plain.contains("linux.import."));
            assert!(!open.contains("linux.import.") && !plain.contains("linux.import."));
            assert_ne!(open, plain);
            openable_a11y.push(open);
            plain_a11y.push(plain);
        }
        assert_ne!(rel_subtitles[0], rel_subtitles[1]);
        assert_ne!(rel_subtitles[0], rel_subtitles[2]);
        assert_ne!(rel_subtitles[1], rel_subtitles[2]);
        assert_ne!(bare_subtitles[0], bare_subtitles[1]);
        assert_ne!(bare_subtitles[0], bare_subtitles[2]);
        assert_ne!(bare_subtitles[1], bare_subtitles[2]);
        assert_ne!(openable_a11y[0], openable_a11y[1]);
        assert_ne!(openable_a11y[0], openable_a11y[2]);
        assert_ne!(openable_a11y[1], openable_a11y[2]);
        assert_ne!(plain_a11y[0], plain_a11y[1]);
        assert_ne!(plain_a11y[0], plain_a11y[2]);
        assert_ne!(plain_a11y[1], plain_a11y[2]);

        let doc = ImportDocument::default();
        assert_eq!(queue_hold_line(&doc, false), None);
        assert_eq!(
            queue_hold_line(&doc, true),
            Some("waiting for your journal to reconnect.")
        );
        let held_doc = ImportDocument {
            queue_hold: Some("imports wait until you confirm your journal's mark.".into()),
            ..ImportDocument::default()
        };
        assert_eq!(
            queue_hold_line(&held_doc, true),
            Some("imports wait until you confirm your journal's mark.")
        );
    }

    #[test]
    fn resumable_row_progress_sorting_and_fault_mapping() {
        let one_gib = 1024 * 1024 * 1024u64;
        let paused = ImportRow {
            resumable: true,
            bytes_sent: one_gib,
            bytes_total: 4 * one_gib,
            size_bytes: 4 * one_gib,
            transfer_phase: Some("paused".into()),
            can_cancel: true,
            ..sample_row("p", "archive.zip", "waiting")
        };
        let sending = ImportRow {
            resumable: true,
            bytes_sent: 2 * one_gib,
            bytes_total: 4 * one_gib,
            size_bytes: 4 * one_gib,
            transfer_phase: Some("sending".into()),
            can_cancel: true,
            ..sample_row("s", "movie.mp4", "sending")
        };
        let checking = ImportRow {
            resumable: true,
            bytes_sent: 4 * one_gib,
            bytes_total: 4 * one_gib,
            size_bytes: 4 * one_gib,
            transfer_phase: Some("checking".into()),
            can_cancel: true,
            ..sample_row("c", "done.zip", "sending")
        };
        let queued = sample_row("q", "small.txt", "waiting");
        let rows = [queued.clone(), paused.clone(), sending.clone()];
        let sorted = sort_device_rows(&rows);
        let ids: Vec<&str> = sorted.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["s", "p", "q"]);

        assert_eq!(transfer_progress_fraction(&sending), Some(0.5));
        assert_eq!(transfer_progress_fraction(&paused), Some(0.25));
        assert_eq!(transfer_progress_fraction(&checking), Some(1.0));
        assert_eq!(transfer_progress_fraction(&queued), None);

        let sending_detail = device_row_detail(&sending).unwrap();
        assert!(sending_detail.contains("2.0 GB") && sending_detail.contains("50%"));
        let paused_detail = device_row_detail(&paused).unwrap();
        assert!(paused_detail.contains("1.0 GB") && paused_detail.contains("4.0 GB"));
        assert_eq!(
            device_row_detail(&checking).as_deref(),
            Some(text!("linux.import.checkingdetail"))
        );

        let no_space = ImportRow {
            size_bytes: 4 * one_gib,
            reason_code: Some("insufficient_journal_space".into()),
            ..sample_row("ns", "big.zip", "needs attention")
        };
        assert!(device_row_detail(&no_space).unwrap().contains("4.0 GB"));
        assert_eq!(transfer_progress_fraction(&no_space), None);

        let integrity = ImportRow {
            reason_code: Some("whole_file_checksum_mismatch".into()),
            ..sample_row("int", "big.zip", "needs attention")
        };
        assert_eq!(
            device_row_detail(&integrity).as_deref(),
            Some(text!("linux.import.integritymismatch"))
        );

        let expired = ImportRow {
            reason_code: Some("upload_not_found".into()),
            ..sample_row("exp", "big.zip", "needs attention")
        };
        assert_eq!(
            device_row_detail(&expired).as_deref(),
            Some(text!("linux.import.uploadexpired"))
        );

        let missing = ImportRow {
            missing: true,
            ..sample_row("miss", "big.zip", "needs attention")
        };
        assert_eq!(
            device_row_detail(&missing).as_deref(),
            Some(text!("linux.import.fileunreadable"))
        );
    }

    #[test]
    fn local_folder_path_accepts_local_and_rejects_non_local_uris() {
        let local = gio::File::for_path("/tmp/solstone-test-folder");
        assert_eq!(
            local_folder_path(&local).as_deref(),
            Some("/tmp/solstone-test-folder")
        );

        let remote = gio::File::for_uri("smb://server.example/share/exports");
        assert_eq!(local_folder_path(&remote), None);
    }

    #[test]
    fn discovery_view_helpers_enforce_fail_closed_busy_cancel_optin_switch_and_fingerprint() {
        let idle = DiscoveryViewInput {
            state: Some(discovery_model::ImportDiscoveryState {
                default_location: Some("/home/alex/Downloads".into()),
                ..Default::default()
            }),
            pairing_status: Some(discovery_model::DiscoveryPairingStatus::Ready),
            ..Default::default()
        };
        assert!(discovery_card_visible(&idle, false));
        assert!(!discovery_card_visible(&idle, true));
        assert!(!discovery_card_visible(
            &DiscoveryViewInput::default(),
            false
        ));

        // Cancel is allowed while busy; other actions are blocked while busy.
        assert!(discovery_can_dispatch_action(false, "check_downloads"));
        assert!(!discovery_can_dispatch_action(true, "check_downloads"));
        assert!(discovery_can_dispatch_action(true, "cancel"));

        // Opt-in and two-step switch visibility obey can_repeat & sibling state.
        let one_time = discovery_model::ImportDiscoveryCheck {
            id: "one-b".into(),
            location: "/home/alex/Backups".into(),
            phase: discovery_model::DiscoveryPhase::Complete,
            last_success: Some(1_765_400_000),
            skipped: 0,
            reasons: vec![],
            can_repeat: true,
            overlaps_folders: true,
            rows: vec![],
        };
        assert!(discovery_opt_in_visible(false, false, &one_time, None));
        assert!(!discovery_opt_in_visible(
            false,
            false,
            &one_time,
            Some("one-b")
        ));
        assert!(!discovery_opt_in_visible(false, true, &one_time, None));
        assert!(!discovery_switch_confirm_visible(
            false, true, &one_time, None
        ));
        assert!(discovery_switch_confirm_visible(
            false,
            true,
            &one_time,
            Some("one-b")
        ));
        let non_repeat = discovery_model::ImportDiscoveryCheck {
            can_repeat: false,
            ..one_time
        };
        assert!(!discovery_opt_in_visible(false, false, &non_repeat, None));
        assert!(!discovery_switch_confirm_visible(
            false,
            true,
            &non_repeat,
            Some("one-b")
        ));

        // Fingerprint is purely structural (stable across clock ticks, sensitive to state changes).
        let fp1 = discovery_fingerprint_key(&idle, false, None, None);
        let fp2 = discovery_fingerprint_key(&idle, false, None, None);
        assert_eq!(fp1, fp2);
        let fp3 = discovery_fingerprint_key(&idle, false, Some("one-b"), None);
        assert_ne!(fp1, fp3);

        // Cardinal discovery messages render real localized copy, never raw key IDs.
        let heading1 = solstone_i18n::cardinal("linux.import.discovery.splitheading", 1, &[]);
        let heading2 = solstone_i18n::cardinal("linux.import.discovery.splitheading", 2, &[]);
        assert_eq!(heading1, "possible split export · 1 part found");
        assert_eq!(heading2, "possible split export · 2 parts found");
        let gap1 = solstone_i18n::cardinal(
            "linux.import.discovery.splitgap",
            1,
            &[("missing", solstone_i18n::Value::String("1"))],
        );
        let gap2 = solstone_i18n::cardinal(
            "linux.import.discovery.splitgap",
            2,
            &[("missing", solstone_i18n::Value::String("1, 3"))],
        );
        assert!(gap1.contains("part 1 isn't here") && !gap1.contains("linux.import."));
        assert!(gap2.contains("parts 1, 3 aren't here") && !gap2.contains("linux.import."));
        let unk1 = solstone_i18n::cardinal(
            "linux.import.discovery.splitunknown",
            1,
            &[("parts", solstone_i18n::Value::String("1"))],
        );
        let unk2 = solstone_i18n::cardinal(
            "linux.import.discovery.splitunknown",
            2,
            &[("parts", solstone_i18n::Value::String("1, 2"))],
        );
        assert!(unk1.contains("only part 1 is here") && !unk1.contains("linux.import."));
        assert!(unk2.contains("only parts 1, 2 are here") && !unk2.contains("linux.import."));
        let skip1 = solstone_i18n::cardinal(
            "linux.import.discovery.skippedcounted",
            1,
            &[("folder", solstone_i18n::Value::String("Downloads"))],
        );
        let skip3 = solstone_i18n::cardinal(
            "linux.import.discovery.skippedcounted",
            3,
            &[("folder", solstone_i18n::Value::String("Downloads"))],
        );
        assert!(skip1.contains("skipped 1 item") && !skip1.contains("linux.import."));
        assert!(skip3.contains("skipped 3 items") && !skip3.contains("linux.import."));
    }
}
