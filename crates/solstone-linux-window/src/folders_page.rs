// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The folders page under its verdict: configured folder list, add-folder flow
//! with overlap & refusal checks, per-folder detail & setup (six kind switches,
//! optional facet picker, history/backfill chooser with non-money estimate,
//! pause/resume, on/off, repoint, and inline remove confirmation).

use solstone_folder_sync::photo_contract::{PhotoCollectionState, journal_folder_detail_path};
use solstone_i18n::text;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use solstone_linux::copy::folders as copy;
use solstone_linux::copy::screenshots as shots_copy;
use solstone_linux::folders::{
    FacetOption, FacetsAvailability, FolderActionRequest, FolderAttention, FolderInterpretation,
    FolderKinds, FolderMode, FolderSummary, FoldersDocument, PathCheckResult, PreviewSummary,
};
use solstone_linux::screenshots::{Span, group};
use solstone_linux::shell_model;
use solstone_linux::source_intake::IntakeFile;

use crate::deck::{fact_row, mark_widget, note_label, paint_mark, paint_word, section_label};
use crate::format::format_unix_date;

const SPANS: [Span; 5] = [
    Span::Last30Days,
    Span::Last6Months,
    Span::LastYear,
    Span::All,
    Span::Today,
];

fn action(text: &str) -> gtk::Button {
    let button = gtk::Button::with_label(text);
    button.add_css_class("sol-action");
    button.set_halign(gtk::Align::Start);
    button
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhotoOptInCaption {
    Off,
    FutureOnly,
    On,
    SetupIntro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhotoPrimaryStatus {
    Scanning,
    ScanPaused,
    Choose,
    Paused,
    Counts { in_journal: u64, selected: u64 },
    InJournalOnly(u64),
    OlderScanned,
    NewOnlyOlder,
    WaitingNew,
    NoneYet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhotoExportNotice {
    GoogleTakeout,
    Generic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PhotoJournalAction {
    None,
    ChooseInitial { path: String },
    ChooseOlder { prominent: bool, path: String },
    OpenJournal { path: String },
}

impl PhotoJournalAction {
    fn path(&self) -> Option<&str> {
        match self {
            Self::None => None,
            Self::ChooseInitial { path }
            | Self::ChooseOlder { path, .. }
            | Self::OpenJournal { path } => Some(path.as_str()),
        }
    }

    fn is_prominent(&self) -> bool {
        match self {
            Self::ChooseInitial { .. } => true,
            Self::ChooseOlder { prominent, .. } => *prominent,
            Self::None | Self::OpenJournal { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PhotoSectionPresentation {
    show_section: bool,
    show_opt_in_switch: bool,
    opt_in_caption: Option<PhotoOptInCaption>,
    show_controls: bool,
    show_span_activity_only_note: bool,
    show_scan_older_action: bool,
    show_status: bool,
    primary_status: Option<PhotoPrimaryStatus>,
    waiting_on_device: u64,
    unavailable: u64,
    selected_originals: u64,
    undated: u64,
    export_notice: Option<PhotoExportNotice>,
    journal_action: PhotoJournalAction,
}

fn photo_section_presentation(
    doc: &FoldersDocument,
    folder: &FolderSummary,
) -> PhotoSectionPresentation {
    let is_setup = folder.mode == FolderMode::SettingUp;
    let opted_in = folder.photo_path_opted_in;
    let widening_unopted = is_setup && folder.returning && !opted_in;
    let show_section = doc.journal_lists_folder_photos == Some(true)
        && folder.kinds.photos
        && folder.mode != FolderMode::Off
        && !widening_unopted;
    let show_opt_in_switch = show_section && !is_setup;
    let show_setup_intro = show_section && is_setup && !folder.returning;
    let show_controls = show_section && (is_setup || opted_in);
    let show_span_activity_only_note = show_section && (is_setup || opted_in);

    let status = folder.photo_status.as_ref();
    let is_scanning = status
        .is_some_and(|s| s.state == PhotoCollectionState::SettingUp && s.substate == "scanning");
    let is_scan_paused = status
        .is_some_and(|s| s.state == PhotoCollectionState::SettingUp && s.substate == "scan_paused");
    let awaiting_choice = status.is_some_and(|s| {
        s.state == PhotoCollectionState::SettingUp
            && (s.substate == "choose" || s.substate == "awaiting_range")
    });
    let has_held_out = folder.has_held_out_photo_history;
    let older_scanned = folder.older_photo_history_scanned;
    let history_opted_in = folder.photo_history_opted_in;
    let uncovered_history = status.is_some_and(|s| s.has_uncovered_photo_history());

    let opt_in_caption = if show_opt_in_switch {
        Some(if !opted_in {
            PhotoOptInCaption::Off
        } else if has_held_out {
            PhotoOptInCaption::FutureOnly
        } else {
            PhotoOptInCaption::On
        })
    } else if show_setup_intro {
        Some(PhotoOptInCaption::SetupIntro)
    } else if show_controls {
        Some(PhotoOptInCaption::On)
    } else {
        None
    };

    let show_status = show_section && !is_setup && opted_in && status.is_some();
    let has_active_counts =
        status.is_some_and(|s| s.counts.selected > 0 || s.counts.in_journal > 0);
    let show_scan_older_action = show_section
        && !is_setup
        && opted_in
        && has_held_out
        && folder.mode == FolderMode::On
        && folder.attention.is_none()
        && !is_scanning
        && !is_scan_paused;

    let primary_status = if show_status && let Some(s) = status {
        let c = &s.counts;
        Some(if is_scanning {
            PhotoPrimaryStatus::Scanning
        } else if is_scan_paused {
            PhotoPrimaryStatus::ScanPaused
        } else if !has_held_out && awaiting_choice {
            PhotoPrimaryStatus::Choose
        } else if s.state == PhotoCollectionState::Paused {
            PhotoPrimaryStatus::Paused
        } else if c.selected > 0 {
            PhotoPrimaryStatus::Counts {
                in_journal: c.in_journal,
                selected: c.selected,
            }
        } else if c.in_journal > 0 {
            PhotoPrimaryStatus::InJournalOnly(c.in_journal)
        } else if !has_held_out && !history_opted_in && uncovered_history && older_scanned {
            PhotoPrimaryStatus::OlderScanned
        } else if !has_held_out && !history_opted_in && uncovered_history {
            PhotoPrimaryStatus::NewOnlyOlder
        } else if has_held_out || !history_opted_in {
            PhotoPrimaryStatus::WaitingNew
        } else {
            PhotoPrimaryStatus::NoneYet
        })
    } else {
        None
    };

    let export_notice =
        if show_controls && let Some(hint) = status.and_then(|s| s.recognized_export.as_ref()) {
            Some(if hint.kind == "google_takeout" {
                PhotoExportNotice::GoogleTakeout
            } else {
                PhotoExportNotice::Generic
            })
        } else {
            None
        };

    let journal_action = if show_section && doc.paired && !is_setup && opted_in {
        let device_cid = status.and_then(|s| s.collection_device_cid());
        let detail_path = journal_folder_detail_path(&folder.id, device_cid, false);
        let history_path = journal_folder_detail_path(&folder.id, device_cid, true);
        if !has_held_out && awaiting_choice {
            PhotoJournalAction::ChooseInitial { path: history_path }
        } else if !is_scanning
            && !is_scan_paused
            && !has_held_out
            && !history_opted_in
            && uncovered_history
        {
            PhotoJournalAction::ChooseOlder {
                prominent: !has_active_counts,
                path: history_path,
            }
        } else {
            PhotoJournalAction::OpenJournal { path: detail_path }
        }
    } else {
        PhotoJournalAction::None
    };

    PhotoSectionPresentation {
        show_section,
        show_opt_in_switch,
        opt_in_caption,
        show_controls,
        show_span_activity_only_note,
        show_scan_older_action,
        show_status,
        primary_status,
        waiting_on_device: if show_status {
            status.map_or(0, |s| s.counts.waiting_on_device)
        } else {
            0
        },
        unavailable: if show_status {
            status.map_or(0, |s| s.counts.unavailable)
        } else {
            0
        },
        selected_originals: if show_status {
            status.map_or(0, |s| s.counts.selected_originals)
        } else {
            0
        },
        undated: if show_status {
            status.map_or(0, |s| s.counts.undated)
        } else {
            0
        },
        export_notice,
        journal_action,
    }
}

fn primary_status_text(status: PhotoPrimaryStatus) -> String {
    match status {
        PhotoPrimaryStatus::Scanning => copy::photos_status_scanning().to_owned(),
        PhotoPrimaryStatus::ScanPaused => copy::photos_status_scan_paused().to_owned(),
        PhotoPrimaryStatus::Choose => copy::photos_status_choose().to_owned(),
        PhotoPrimaryStatus::Paused => copy::photos_status_paused().to_owned(),
        PhotoPrimaryStatus::Counts {
            in_journal,
            selected,
        } => copy::photos_status(in_journal, selected),
        PhotoPrimaryStatus::InJournalOnly(count) => copy::photos_status_in_journal(count),
        PhotoPrimaryStatus::OlderScanned => copy::photos_status_older_scanned().to_owned(),
        PhotoPrimaryStatus::NewOnlyOlder => copy::photos_status_new_only_older().to_owned(),
        PhotoPrimaryStatus::WaitingNew => copy::photos_status_waiting_new().to_owned(),
        PhotoPrimaryStatus::NoneYet => copy::photos_status_none().to_owned(),
    }
}

/// The remove confirmation: take the selected folder, close the detail's open
/// panels, and return the request. The selection is taken rather than borrowed,
/// so no borrow of it is alive while the detail state changes.
fn take_remove_request(
    selected_id: &RefCell<Option<String>>,
    open_panels: &[&Cell<bool>],
) -> Option<FolderActionRequest> {
    let id = selected_id.take()?;
    for panel in open_panels {
        panel.set(false);
    }
    Some(FolderActionRequest::Remove { id })
}

fn ink(label: gtk::Label) -> gtk::Label {
    label.remove_css_class("sol-faint");
    label.add_css_class("sol-ink");
    label
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{} GB", shell_model::decimal(b / GB, 1))
    } else if b >= MB {
        format!("{} MB", shell_model::decimal(b / MB, 1))
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

/// The preview's first line: how many items would come in, and from when to when.
fn preview_status_line(preview: &PreviewSummary) -> String {
    let count = preview.total_items;
    let date = |ms: Option<i64>| ms.and_then(|ms| format_unix_date(ms / 1000));
    match (
        preview.from_ms.or(preview.oldest_ms),
        preview.to_ms.or(preview.newest_ms),
    ) {
        (None, _) | (_, None) if count == 0 => copy::preview_zero().to_owned(),
        (from, to) => match (date(from), date(to)) {
            (Some(start), Some(end)) => copy::preview_span(count, &start, &end),
            _ => copy::preview_count(count),
        },
    }
}

struct SoftwarePackagesWidgets {
    steady_section: bool,
    container: gtk::Box,
    heading: gtk::Label,
    names_box: gtk::Box,
    show_all_btn: gtk::Button,
    switch: gtk::Switch,
    confirm_card: Option<gtk::Box>,
    confirm_btn: Option<gtk::Button>,
    cancel_btn: Option<gtk::Button>,
    note_label: gtk::Label,
    stays_note_label: gtk::Label,
    rendered_paths: RefCell<Vec<String>>,
}

impl SoftwarePackagesWidgets {
    fn new(steady_section: bool) -> Self {
        let interface = r#"<interface>
          <object class="GtkLabel" id="heading">
            <property name="accessible-role">heading</property>
          </object>
          <object class="GtkBox" id="names">
            <property name="orientation">vertical</property>
            <property name="spacing">2</property>
            <property name="accessible-role">list</property>
          </object>
          <object class="GtkLabel" id="toggle"/>
          <object class="GtkBox" id="notes">
            <property name="orientation">vertical</property>
            <property name="spacing">4</property>
          </object>
          <object class="GtkLabel" id="note"/>
          <object class="GtkLabel" id="stays"/>
          <object class="GtkSwitch" id="switch">
            <accessibility>
              <relation name="labelled-by">toggle</relation>
              <relation name="described-by">notes</relation>
            </accessibility>
          </object>
        </interface>"#;
        let builder = gtk::Builder::from_string(interface);

        let container = gtk::Box::new(gtk::Orientation::Vertical, 6);
        container.set_visible(false);
        if !steady_section {
            container.set_margin_top(6);
        }

        let heading: gtk::Label = builder
            .object("heading")
            .expect("software heading widget present");
        heading.set_text(copy::software_left_out());
        heading.add_css_class("sol-section");
        heading.add_css_class("sol-faint");
        heading.set_halign(gtk::Align::Start);
        heading.set_xalign(0.0);
        crate::format::wrap_label(&heading);
        if steady_section {
            heading.add_css_class("sol-rule");
        }
        container.append(&heading);

        let names_box: gtk::Box = builder.object("names").expect("software names box present");
        names_box.set_visible(false);
        container.append(&names_box);

        let show_all_btn = gtk::Button::with_label("");
        show_all_btn.add_css_class("sol-back");
        show_all_btn.set_has_frame(false);
        show_all_btn.set_halign(gtk::Align::Start);
        show_all_btn.set_visible(false);
        container.append(&show_all_btn);

        let toggle_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let toggle_label: gtk::Label = builder
            .object("toggle")
            .expect("software toggle label present");
        toggle_label.set_text(copy::software_toggle());
        toggle_label.add_css_class("sol-ink");
        toggle_label.set_halign(gtk::Align::Start);
        toggle_label.set_xalign(0.0);
        toggle_label.set_hexpand(true);
        crate::format::wrap_label(&toggle_label);
        let switch: gtk::Switch = builder.object("switch").expect("software switch present");
        switch.add_css_class("sol-switch");
        switch.set_valign(gtk::Align::Center);
        toggle_row.append(&toggle_label);
        toggle_row.append(&switch);
        container.append(&toggle_row);

        let (confirm_card, confirm_btn, cancel_btn) = if steady_section {
            let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
            card.add_css_class("sol-remote-card");
            card.set_visible(false);
            let title = ink(note_label(Some(copy::software_confirm_title())));
            title.add_css_class("sol-state");
            let body = note_label(Some(copy::software_confirm_body()));
            let btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let confirm = action(copy::software_confirm_action());
            let cancel = action(solstone_linux::copy::obsidian_cancel());
            btns.append(&confirm);
            btns.append(&cancel);
            card.append(&title);
            card.append(&body);
            card.append(&btns);
            container.append(&card);
            (Some(card), Some(confirm), Some(cancel))
        } else {
            (None, None, None)
        };

        let notes_box: gtk::Box = builder.object("notes").expect("software notes box present");
        let note_label: gtk::Label = builder.object("note").expect("software note label present");
        note_label.set_text(copy::software_off_note());
        note_label.add_css_class("sol-faint");
        note_label.add_css_class("sol-quiet");
        note_label.set_halign(gtk::Align::Start);
        note_label.set_xalign(0.0);
        crate::format::wrap_label(&note_label);

        let stays_note_label: gtk::Label = builder
            .object("stays")
            .expect("software stays note label present");
        stays_note_label.set_text(copy::software_stays_note());
        stays_note_label.add_css_class("sol-faint");
        stays_note_label.add_css_class("sol-quiet");
        stays_note_label.set_halign(gtk::Align::Start);
        stays_note_label.set_xalign(0.0);
        crate::format::wrap_label(&stays_note_label);
        stays_note_label.set_visible(false);

        notes_box.append(&note_label);
        notes_box.append(&stays_note_label);
        container.append(&notes_box);

        Self {
            steady_section,
            container,
            heading,
            names_box,
            show_all_btn,
            switch,
            confirm_card,
            confirm_btn,
            cancel_btn,
            note_label,
            stays_note_label,
            rendered_paths: RefCell::new(Vec::new()),
        }
    }

    fn paint(
        &self,
        visible: bool,
        returning: bool,
        on: bool,
        excluded: &[String],
        expanded: bool,
        confirming: bool,
    ) {
        let steady_section = self.steady_section;
        self.container.set_visible(visible);
        if !visible {
            if let Some(card) = &self.confirm_card {
                card.set_visible(false);
            }
            return;
        }

        if on {
            if steady_section {
                self.heading.set_text(copy::software_heading());
                self.heading.set_visible(true);
            } else {
                self.heading.set_visible(false);
            }
            self.names_box.set_visible(false);
            self.show_all_btn.set_visible(false);
        } else {
            self.heading.set_text(copy::software_left_out());
            self.heading.set_visible(true);
            let show_count = if excluded.len() <= 4 || expanded {
                excluded.len()
            } else {
                3
            };
            let visible_paths = &excluded[..show_count];
            if self.rendered_paths.borrow().as_slice() != visible_paths {
                *self.rendered_paths.borrow_mut() = visible_paths.to_vec();
                while let Some(child) = self.names_box.first_child() {
                    self.names_box.remove(&child);
                }
                for path in visible_paths {
                    let row = gtk::Label::builder()
                        .label(path)
                        .accessible_role(gtk::AccessibleRole::ListItem)
                        .halign(gtk::Align::Start)
                        .xalign(0.0)
                        .wrap(true)
                        .wrap_mode(gtk::pango::WrapMode::WordChar)
                        .build();
                    row.add_css_class("sol-ink");
                    self.names_box.append(&row);
                }
            }
            self.names_box.set_visible(!visible_paths.is_empty());
            if show_count < excluded.len() {
                self.show_all_btn
                    .set_label(&copy::software_show_all(excluded.len() as u64));
                self.show_all_btn.set_visible(true);
            } else {
                self.show_all_btn.set_visible(false);
            }
        }

        if self.switch.is_active() != on {
            self.switch.set_active(on);
        }
        if let Some(card) = &self.confirm_card {
            card.set_visible(confirming && !on);
        }
        self.note_label.set_text(if on {
            copy::software_on_note()
        } else {
            copy::software_off_note()
        });
        self.stays_note_label
            .set_visible(!on && (steady_section || returning));
    }
}

pub struct FoldersSection {
    pub root: gtk::Box,
    confirmed: Cell<bool>,
    history_notice: gtk::Box,
    unsaved_note: gtk::Label,
    add_refused_note: gtk::Label,

    // List view
    list_box: gtk::Box,
    empty_breath: gtk::Label,
    list_rows_box: gtk::Box,
    add_button: gtk::Button,
    check_card: gtk::Box,
    check_heading: gtk::Label,
    check_body: gtk::Label,
    check_actions: gtk::Box,
    check_primary: gtk::Button,
    check_secondary: gtk::Button,
    list_so_far_row: gtk::Box,
    list_so_far: gtk::Label,
    list_last_row: gtk::Box,
    list_last: gtk::Label,

    // Detail / Setup view
    detail_box: gtk::Box,
    back_button: gtk::Button,
    detail_name: gtk::Label,
    detail_mark: gtk::DrawingArea,
    detail_word: gtk::Label,
    detail_switch: gtk::Switch,
    pause_row: gtk::Box,
    pause_button: gtk::Button,
    resume_button: gtk::Button,

    banner_box: gtk::Box,
    banner_text: gtk::Label,
    banner_primary: gtk::Button,
    banner_secondary: gtk::Button,
    progress_label: gtk::Label,
    cant_read_box: gtk::Box,
    cant_read_label: gtk::Label,
    cant_read_retry: gtk::Button,
    fallback_label: gtk::Label,

    // Mounted-drive content reads
    mount_box: gtk::Box,
    mount_switch: gtk::Switch,
    mount_status_label: gtk::Label,
    mount_note_label: gtk::Label,
    mount_confirm_card: gtk::Box,
    mount_confirm_body: gtk::Label,
    mount_confirm_btn: gtk::Button,
    mount_cancel_btn: gtk::Button,

    // Kind checkboxes
    kind_checks: [gtk::CheckButton; 6],
    kinds_error: gtk::Label,
    kinds_note: gtk::Label,

    // Software packages (steady-state section + setup preview block)
    detail_software: SoftwarePackagesWidgets,
    preview_software: SoftwarePackagesWidgets,

    // Shared folder photo selection settings
    photos_box: gtk::Box,
    photos_opt_in_row: gtk::Box,
    photos_use_switch: gtk::Switch,
    photos_use_note: gtk::Label,
    photos_controls_box: gtk::Box,
    photos_interp_mixed: gtk::CheckButton,
    photos_interp_personal: gtk::CheckButton,
    photos_keep_originals_switch: gtk::Switch,
    photos_status_card: gtk::Box,
    photos_status_primary: gtk::Label,
    photos_status_waiting: gtk::Label,
    photos_status_unavailable: gtk::Label,
    photos_status_originals: gtk::Label,
    photos_status_undated: gtk::Label,
    photos_export_card: gtk::Box,
    photos_export_label: gtk::Label,
    photos_actions_box: gtk::Box,
    photos_scan_older_btn: gtk::Button,
    photos_open_journal_btn: gtk::Button,
    photos_open_error: gtk::Label,

    // Facet picker
    facet_dropdown: gtk::DropDown,
    facet_help: gtk::Label,

    // History / Backfill chooser
    chooser_box: gtk::Box,
    span_radios: Vec<gtk::CheckButton>,
    span_photos_note: gtk::Label,
    preview_status: gtk::Label,
    preview_split: gtk::Label,
    preview_mount: gtk::Label,
    preview_est_heading: gtk::Label,
    preview_est_values: gtk::Label,
    preview_est_gloss: gtk::Label,
    preview_scope: gtk::Label,
    preview_retry: gtk::Button,
    chooser_note: gtk::Label,
    confirm_button: gtk::Button,
    backfill_cancel: gtk::Button,

    bring_older_button: gtk::Button,

    // Facts & metadata
    path_value: gtk::Label,
    change_folder_button: gtk::Button,
    overlap_fact_label: gtk::Label,
    detail_so_far_row: gtk::Box,
    detail_so_far: gtk::Label,
    detail_last_row: gtk::Box,
    detail_last: gtk::Label,
    detail_checked_row: gtk::Box,
    detail_checked: gtk::Label,
    detail_waiting_row: gtk::Box,
    detail_waiting: gtk::Label,
    detail_other_note: gtk::Label,

    // Remove flow
    remove_button: gtk::Button,
    remove_card: gtk::Box,
    remove_heading: gtk::Label,
    remove_body: gtk::Label,
    remove_confirm_btn: gtk::Button,
    remove_cancel_btn: gtk::Button,

    // UI state
    selected_id: RefCell<Option<String>>,
    pending_check: RefCell<Option<PathCheckResult>>,
    span: Cell<Span>,
    backfill_open: Cell<bool>,
    mount_confirm_open: Cell<bool>,
    software_confirm_open: Cell<bool>,
    software_expanded: RefCell<BTreeSet<String>>,
    remove_confirm_open: Cell<bool>,
    busy: Cell<bool>,
    painting: Cell<bool>,
    shown: Cell<bool>,
    facets_requested: Cell<bool>,
    doc: RefCell<Option<FoldersDocument>>,
    list_signature: RefCell<Vec<String>>,
    facets_signature: RefCell<Vec<String>>,
    photos_journal_path: RefCell<Option<String>>,
    picker: RefCell<Option<gtk::FileChooserNative>>,
}

fn allowed(req: &FolderActionRequest, confirmed: bool) -> bool {
    use FolderActionRequest::*;
    confirmed
        || !matches!(
            req,
            BeginSetup { .. }
                | TurnOn { .. }
                | Preview { .. }
                | Confirm { .. }
                | SetPhotoPath { enabled: true, .. }
                | ScanOlderPhotoHistory { .. }
                | RefreshFacets
        )
}

impl FoldersSection {
    pub fn new() -> Rc<Self> {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        root.set_visible(false);
        let history_notice = crate::welcome::history_notice();
        root.append(&history_notice);
        let unsaved_note = crate::welcome::unsaved_choice_note();
        root.append(&unsaved_note);
        let add_refused_note = note_label(Some(text!("linux.welcome.save")));
        add_refused_note.add_css_class("sol-attn");
        add_refused_note.set_visible(false);
        root.append(&add_refused_note);

        // --- List view ---
        let list_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        let empty_breath = note_label(Some(copy::intro()));
        list_box.append(&empty_breath);

        let list_rows_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        list_box.append(&list_rows_box);

        let add_button = action(copy::choose_folder());
        list_box.append(&add_button);

        let check_card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        check_card.add_css_class("sol-remote-card");
        check_card.set_visible(false);
        let check_heading = ink(note_label(Some("")));
        check_heading.add_css_class("sol-state");
        let check_body = note_label(None);
        let check_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let check_primary = action(copy::overlap_choose());
        let check_secondary = action(copy::overlap_override());
        check_actions.append(&check_primary);
        check_actions.append(&check_secondary);
        check_card.append(&check_heading);
        check_card.append(&check_body);
        check_card.append(&check_actions);
        list_box.append(&check_card);

        let (list_so_far_row, list_so_far) = fact_row(text!("linux.window.sofar"));
        let (list_last_row, list_last) = fact_row(text!("linux.window.lasttakenin"));
        list_box.append(&list_so_far_row);
        list_box.append(&list_last_row);

        let list_trust = note_label(Some(copy::f17()));
        list_trust.add_css_class("sol-quiet");
        list_box.append(&list_trust);

        root.append(&list_box);

        // --- Detail / Setup view ---
        let detail_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        detail_box.set_visible(false);

        let back_button = gtk::Button::with_label(&format!("\u{2039} {}", copy::all_folders()));
        back_button.add_css_class("sol-back");
        back_button.set_has_frame(false);
        back_button.set_halign(gtk::Align::Start);
        detail_box.append(&back_button);

        let detail_head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let detail_name = gtk::Label::new(None);
        detail_name.add_css_class("sol-name");
        detail_name.add_css_class("sol-display");
        detail_name.add_css_class("sol-ink");
        detail_name.set_halign(gtk::Align::Start);
        detail_name.set_hexpand(true);
        crate::format::wrap_label(&detail_name);
        detail_name.set_xalign(0.0);
        detail_head.append(&detail_name);
        detail_box.append(&detail_head);

        let detail_verdict = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let detail_mark = mark_widget();
        let detail_word = gtk::Label::new(None);
        detail_word.add_css_class("sol-state");
        detail_word.set_halign(gtk::Align::Start);
        let verdict_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        verdict_spacer.set_hexpand(true);
        let detail_switch = gtk::Switch::new();
        detail_switch.add_css_class("sol-switch");
        detail_switch.set_valign(gtk::Align::Center);
        detail_verdict.append(&detail_mark);
        detail_verdict.append(&detail_word);
        detail_verdict.append(&verdict_spacer);
        detail_verdict.append(&detail_switch);
        detail_box.append(&detail_verdict);

        let pause_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let pause_button = action(solstone_linux::copy::CopyKey::ActionPause.as_str());
        let resume_button = action(solstone_linux::copy::CopyKey::ActionResume.as_str());
        pause_row.append(&pause_button);
        pause_row.append(&resume_button);
        pause_row.set_visible(false);
        detail_box.append(&pause_row);

        let banner_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        banner_box.set_visible(false);
        let banner_text = ink(note_label(Some("")));
        let banner_btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let banner_primary = action(shots_copy::choose_folder());
        let banner_secondary = action(shots_copy::s12_action());
        banner_btns.append(&banner_primary);
        banner_btns.append(&banner_secondary);
        banner_box.append(&banner_text);
        banner_box.append(&banner_btns);
        detail_box.append(&banner_box);

        let progress_label = ink(note_label(None));
        progress_label.set_visible(false);
        detail_box.append(&progress_label);

        let cant_read_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        cant_read_box.set_visible(false);
        let cant_read_label = ink(note_label(Some("")));
        let cant_read_retry = action(shots_copy::s12_action());
        cant_read_box.append(&cant_read_label);
        cant_read_box.append(&cant_read_retry);
        detail_box.append(&cant_read_box);

        let fallback_label = note_label(None);
        fallback_label.add_css_class("sol-quiet");
        fallback_label.set_visible(false);
        detail_box.append(&fallback_label);

        // Kinds section
        let kinds_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let kinds_heading = section_label(copy::what_comes_in());
        kinds_heading.add_css_class("sol-rule");
        kinds_box.append(&kinds_heading);
        let kind_defs = [
            copy::kind_notes(),
            copy::kind_documents(),
            copy::kind_transcripts(),
            copy::kind_screenshots(),
            copy::kind_photos(),
            copy::kind_other(),
        ];
        let mut kind_checks_vec = Vec::with_capacity(6);
        for (title, desc) in kind_defs {
            let item = gtk::Box::new(gtk::Orientation::Vertical, 1);
            let check = gtk::CheckButton::with_label(title);
            check.add_css_class("sol-ink");
            check.add_css_class("sol-choice");
            check.set_active(true);
            let sub = note_label(Some(desc));
            sub.add_css_class("sol-quiet");
            sub.set_margin_start(26);
            item.append(&check);
            item.append(&sub);
            kinds_box.append(&item);
            kind_checks_vec.push(check);
        }
        let kind_checks: [gtk::CheckButton; 6] = kind_checks_vec
            .try_into()
            .expect("six folder kinds always build");
        let kinds_error = note_label(Some(copy::choose_at_least_one()));
        kinds_error.remove_css_class("sol-faint");
        kinds_error.add_css_class("sol-attn");
        kinds_error.set_visible(false);
        kinds_box.append(&kinds_error);
        let kinds_note = note_label(Some(copy::kinds_going_forward()));
        kinds_note.add_css_class("sol-quiet");
        kinds_note.set_visible(false);
        kinds_box.append(&kinds_note);
        detail_box.append(&kinds_box);

        // Software packages section (on or paused folders only)
        let detail_software = SoftwarePackagesWidgets::new(true);
        detail_box.append(&detail_software.container);

        // Shared folder photo selection settings (shown only when journal advertises folder_photos)
        let photos_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        photos_box.set_visible(false);
        let photos_heading = section_label(copy::photos_heading());
        photos_heading.add_css_class("sol-rule");
        photos_box.append(&photos_heading);

        let photos_opt_in_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let photos_use_label = ink(note_label(Some(copy::photos_use_selection())));
        photos_use_label.set_hexpand(true);
        let photos_use_switch = gtk::Switch::new();
        photos_use_switch.add_css_class("sol-switch");
        photos_use_switch.set_valign(gtk::Align::Center);
        photos_opt_in_row.append(&photos_use_label);
        photos_opt_in_row.append(&photos_use_switch);
        photos_box.append(&photos_opt_in_row);

        let photos_use_note = note_label(Some(copy::photos_use_selection_on()));
        photos_use_note.add_css_class("sol-quiet");
        photos_box.append(&photos_use_note);

        let photos_controls_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let interp_label = ink(note_label(Some(copy::photos_interpretation())));
        interp_label.set_margin_top(6);
        photos_controls_box.append(&interp_label);
        let photos_interp_mixed = gtk::CheckButton::with_label(copy::photos_mixed());
        photos_interp_mixed.add_css_class("sol-ink");
        photos_interp_mixed.add_css_class("sol-choice");
        photos_interp_mixed.set_active(true);
        let photos_interp_personal = gtk::CheckButton::with_label(copy::photos_personal());
        photos_interp_personal.add_css_class("sol-ink");
        photos_interp_personal.add_css_class("sol-choice");
        photos_interp_personal.set_group(Some(&photos_interp_mixed));
        photos_controls_box.append(&photos_interp_mixed);
        photos_controls_box.append(&photos_interp_personal);
        let interp_note = note_label(Some(copy::photos_interpretation_note()));
        interp_note.add_css_class("sol-quiet");
        photos_controls_box.append(&interp_note);

        let keep_orig_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        keep_orig_row.set_margin_top(6);
        let keep_orig_label = ink(note_label(Some(copy::photos_keep_originals())));
        keep_orig_label.set_hexpand(true);
        let photos_keep_originals_switch = gtk::Switch::new();
        photos_keep_originals_switch.add_css_class("sol-switch");
        photos_keep_originals_switch.set_valign(gtk::Align::Center);
        keep_orig_row.append(&keep_orig_label);
        keep_orig_row.append(&photos_keep_originals_switch);
        photos_controls_box.append(&keep_orig_row);
        let keep_orig_note = note_label(Some(copy::photos_keep_originals_note()));
        keep_orig_note.add_css_class("sol-quiet");
        photos_controls_box.append(&keep_orig_note);

        let photos_status_card = gtk::Box::new(gtk::Orientation::Vertical, 4);
        photos_status_card.add_css_class("sol-remote-card");
        photos_status_card.set_margin_top(6);
        photos_status_card.set_visible(false);
        let photos_status_primary = ink(note_label(Some("")));
        let photos_status_waiting = note_label(None);
        photos_status_waiting.add_css_class("sol-quiet");
        photos_status_waiting.set_visible(false);
        let photos_status_unavailable = note_label(None);
        photos_status_unavailable.add_css_class("sol-quiet");
        photos_status_unavailable.set_visible(false);
        let photos_status_originals = note_label(None);
        photos_status_originals.add_css_class("sol-quiet");
        photos_status_originals.set_visible(false);
        let photos_status_undated = note_label(None);
        photos_status_undated.add_css_class("sol-quiet");
        photos_status_undated.set_visible(false);
        photos_status_card.append(&photos_status_primary);
        photos_status_card.append(&photos_status_waiting);
        photos_status_card.append(&photos_status_unavailable);
        photos_status_card.append(&photos_status_originals);
        photos_status_card.append(&photos_status_undated);
        photos_controls_box.append(&photos_status_card);

        let photos_export_card = gtk::Box::new(gtk::Orientation::Vertical, 2);
        photos_export_card.add_css_class("sol-remote-card");
        photos_export_card.set_margin_top(4);
        photos_export_card.set_visible(false);
        let photos_export_label = note_label(Some(""));
        photos_export_label.add_css_class("sol-quiet");
        photos_export_card.append(&photos_export_label);
        photos_controls_box.append(&photos_export_card);

        let photos_actions_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
        photos_actions_box.set_margin_top(6);
        photos_actions_box.set_visible(false);
        let photos_scan_older_btn = action(copy::photos_scan_older());
        photos_scan_older_btn.set_visible(false);
        let photos_open_journal_btn = action(copy::photos_open_journal());
        if let Some(lbl) = photos_open_journal_btn.child().and_downcast::<gtk::Label>() {
            crate::format::wrap_label(&lbl);
            lbl.set_justify(gtk::Justification::Center);
        }
        photos_open_journal_btn.set_visible(false);
        photos_actions_box.append(&photos_scan_older_btn);
        photos_actions_box.append(&photos_open_journal_btn);
        photos_controls_box.append(&photos_actions_box);

        let photos_open_error = note_label(None);
        photos_open_error.remove_css_class("sol-faint");
        photos_open_error.add_css_class("sol-attn");
        photos_open_error.set_visible(false);
        photos_controls_box.append(&photos_open_error);

        photos_box.append(&photos_controls_box);
        detail_box.append(&photos_box);

        // Mounted-drive content reads section (only shown for non-local mounts)
        let mount_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        mount_box.set_visible(false);
        let mount_heading = section_label(copy::mount_heading());
        mount_heading.add_css_class("sol-rule");
        mount_box.append(&mount_heading);
        let mount_toggle_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let mount_toggle_label = ink(note_label(Some(copy::mount_toggle())));
        mount_toggle_label.set_hexpand(true);
        let mount_switch = gtk::Switch::new();
        mount_switch.add_css_class("sol-switch");
        mount_switch.set_valign(gtk::Align::Center);
        mount_toggle_row.append(&mount_toggle_label);
        mount_toggle_row.append(&mount_switch);
        mount_box.append(&mount_toggle_row);
        let mount_status_label = ink(note_label(None));
        mount_status_label.set_visible(false);
        mount_box.append(&mount_status_label);
        let mount_confirm_card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        mount_confirm_card.add_css_class("sol-remote-card");
        mount_confirm_card.set_visible(false);
        let mount_confirm_heading = ink(note_label(Some(copy::mount_confirm_title())));
        mount_confirm_heading.add_css_class("sol-state");
        let mount_confirm_body = note_label(Some(""));
        let mount_confirm_btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let mount_confirm_btn = action(copy::mount_confirm_action());
        let mount_cancel_btn = action(solstone_linux::copy::obsidian_cancel());
        mount_confirm_btns.append(&mount_confirm_btn);
        mount_confirm_btns.append(&mount_cancel_btn);
        mount_confirm_card.append(&mount_confirm_heading);
        mount_confirm_card.append(&mount_confirm_body);
        mount_confirm_card.append(&mount_confirm_btns);
        mount_box.append(&mount_confirm_card);
        let mount_note_label = note_label(Some(copy::mount_off_note()));
        mount_note_label.add_css_class("sol-quiet");
        mount_box.append(&mount_note_label);
        detail_box.append(&mount_box);

        // Facet section
        let facet_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let facet_heading = section_label(copy::facet_heading());
        facet_heading.add_css_class("sol-rule");
        facet_box.append(&facet_heading);
        let initial_facets = gtk::StringList::new(&[copy::facet_none()]);
        let facet_dropdown = gtk::DropDown::new(Some(initial_facets), gtk::Expression::NONE);
        facet_dropdown.set_halign(gtk::Align::Fill);
        let facet_help = note_label(Some(copy::facet_help_none()));
        facet_help.add_css_class("sol-quiet");
        facet_box.append(&facet_dropdown);
        facet_box.append(&facet_help);
        detail_box.append(&facet_box);

        // History / Backfill chooser
        let chooser_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        chooser_box.set_visible(false);
        let chooser_heading = section_label(shots_copy::s7());
        chooser_heading.add_css_class("sol-rule");
        chooser_box.append(&chooser_heading);
        let mut span_radios: Vec<gtk::CheckButton> = Vec::new();
        for text in shots_copy::s8() {
            let radio = gtk::CheckButton::with_label(text);
            radio.add_css_class("sol-ink");
            radio.add_css_class("sol-choice");
            if let Some(first) = span_radios.first() {
                radio.set_group(Some(first));
            }
            chooser_box.append(&radio);
            span_radios.push(radio);
        }
        span_radios[0].set_active(true);

        let span_photos_note = note_label(Some(copy::photos_span_activity_only()));
        span_photos_note.add_css_class("sol-quiet");
        span_photos_note.set_visible(false);
        chooser_box.append(&span_photos_note);

        let preview_card = gtk::Box::new(gtk::Orientation::Vertical, 5);
        preview_card.add_css_class("sol-remote-card");
        let preview_head = section_label(copy::preview_heading());
        let preview_status = ink(note_label(Some(copy::checking_folder())));
        let preview_split = note_label(None);
        let preview_mount = note_label(None);
        preview_mount.add_css_class("sol-quiet");
        preview_mount.set_visible(false);
        let preview_est_heading = section_label(copy::est_heading());
        preview_est_heading.set_margin_top(4);
        let preview_est_values = ink(note_label(None));
        let preview_est_gloss = note_label(Some(copy::est_gloss()));
        preview_est_gloss.add_css_class("sol-quiet");
        let preview_software = SoftwarePackagesWidgets::new(false);
        let preview_scope = note_label(Some(copy::scope_note()));
        preview_scope.add_css_class("sol-quiet");
        let preview_retry = action(shots_copy::s12_action());
        preview_retry.set_visible(false);
        preview_card.append(&preview_head);
        preview_card.append(&preview_status);
        preview_card.append(&preview_split);
        preview_card.append(&preview_mount);
        preview_card.append(&preview_est_heading);
        preview_card.append(&preview_est_values);
        preview_card.append(&preview_est_gloss);
        preview_card.append(&preview_software.container);
        preview_card.append(&preview_scope);
        preview_card.append(&preview_retry);
        chooser_box.append(&preview_card);

        let chooser_note = note_label(Some(copy::nothing_until_confirm()));
        chooser_note.add_css_class("sol-quiet");
        chooser_box.append(&chooser_note);

        let confirm_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let confirm_button = action(copy::checking_folder());
        let backfill_cancel = action(solstone_linux::copy::obsidian_cancel());
        backfill_cancel.set_visible(false);
        confirm_row.append(&confirm_button);
        confirm_row.append(&backfill_cancel);
        chooser_box.append(&confirm_row);
        detail_box.append(&chooser_box);

        let bring_older_button = action(copy::bring_in_older());
        bring_older_button.set_visible(false);
        detail_box.append(&bring_older_button);

        // Facts
        let facts_box = gtk::Box::new(gtk::Orientation::Vertical, 6);
        let facts_rule = section_label(shots_copy::s22());
        facts_rule.add_css_class("sol-rule");
        facts_box.append(&facts_rule);
        let (path_row, path_value) = fact_row(shots_copy::s22());
        let change_folder_button = action(shots_copy::choose_folder());
        let overlap_fact_label = note_label(None);
        overlap_fact_label.add_css_class("sol-quiet");
        overlap_fact_label.set_visible(false);
        let (detail_so_far_row, detail_so_far) = fact_row(text!("linux.window.sofar"));
        let (detail_last_row, detail_last) = fact_row(text!("linux.window.lasttakenin"));
        let (detail_checked_row, detail_checked) = fact_row(shots_copy::s18());
        let (detail_waiting_row, detail_waiting) = fact_row(shots_copy::s19());
        let detail_trust = note_label(Some(copy::f17()));
        detail_trust.add_css_class("sol-quiet");
        let detail_other_note = note_label(Some(copy::f18()));
        detail_other_note.add_css_class("sol-quiet");
        facts_box.append(&path_row);
        facts_box.append(&change_folder_button);
        facts_box.append(&overlap_fact_label);
        facts_box.append(&detail_so_far_row);
        facts_box.append(&detail_last_row);
        facts_box.append(&detail_checked_row);
        facts_box.append(&detail_waiting_row);
        facts_box.append(&detail_trust);
        facts_box.append(&detail_other_note);
        detail_box.append(&facts_box);

        // Remove folder section
        let remove_button = action(copy::f22());
        remove_button.set_margin_top(8);
        detail_box.append(&remove_button);

        let remove_card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        remove_card.add_css_class("sol-remote-card");
        remove_card.set_visible(false);
        let remove_heading = ink(note_label(Some("")));
        remove_heading.add_css_class("sol-state");
        let remove_body = note_label(Some(""));
        let remove_btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let remove_confirm_btn = action(copy::f22());
        let remove_cancel_btn = action(solstone_linux::copy::obsidian_cancel());
        remove_btns.append(&remove_confirm_btn);
        remove_btns.append(&remove_cancel_btn);
        remove_card.append(&remove_heading);
        remove_card.append(&remove_body);
        remove_card.append(&remove_btns);
        detail_box.append(&remove_card);

        root.append(&detail_box);

        let section = Rc::new(Self {
            confirmed: Cell::new(false),
            history_notice,
            unsaved_note,
            add_refused_note,
            root,
            list_box,
            empty_breath,
            list_rows_box,
            add_button,
            check_card,
            check_heading,
            check_body,
            check_actions,
            check_primary,
            check_secondary,
            list_so_far_row,
            list_so_far,
            list_last_row,
            list_last,
            detail_box,
            back_button,
            detail_name,
            detail_mark,
            detail_word,
            detail_switch,
            pause_row,
            pause_button,
            resume_button,
            banner_box,
            banner_text,
            banner_primary,
            banner_secondary,
            progress_label,
            cant_read_box,
            cant_read_label,
            cant_read_retry,
            fallback_label,
            mount_box,
            mount_switch,
            mount_status_label,
            mount_note_label,
            mount_confirm_card,
            mount_confirm_body,
            mount_confirm_btn,
            mount_cancel_btn,
            kind_checks,
            kinds_error,
            kinds_note,
            detail_software,
            preview_software,
            photos_box,
            photos_opt_in_row,
            photos_use_switch,
            photos_use_note,
            photos_controls_box,
            photos_interp_mixed,
            photos_interp_personal,
            photos_keep_originals_switch,
            photos_status_card,
            photos_status_primary,
            photos_status_waiting,
            photos_status_unavailable,
            photos_status_originals,
            photos_status_undated,
            photos_export_card,
            photos_export_label,
            photos_actions_box,
            photos_scan_older_btn,
            photos_open_journal_btn,
            photos_open_error,
            facet_dropdown,
            facet_help,
            chooser_box,
            span_radios,
            span_photos_note,
            preview_status,
            preview_split,
            preview_mount,
            preview_est_heading,
            preview_est_values,
            preview_est_gloss,
            preview_scope,
            preview_retry,
            chooser_note,
            confirm_button,
            backfill_cancel,
            bring_older_button,
            path_value,
            change_folder_button,
            overlap_fact_label,
            detail_so_far_row,
            detail_so_far,
            detail_last_row,
            detail_last,
            detail_checked_row,
            detail_checked,
            detail_waiting_row,
            detail_waiting,
            detail_other_note,
            remove_button,
            remove_card,
            remove_heading,
            remove_body,
            remove_confirm_btn,
            remove_cancel_btn,
            selected_id: RefCell::new(None),
            pending_check: RefCell::new(None),
            span: Cell::new(Span::Last30Days),
            backfill_open: Cell::new(false),
            mount_confirm_open: Cell::new(false),
            software_confirm_open: Cell::new(false),
            software_expanded: RefCell::new(BTreeSet::new()),
            remove_confirm_open: Cell::new(false),
            busy: Cell::new(false),
            painting: Cell::new(false),
            shown: Cell::new(false),
            facets_requested: Cell::new(false),
            doc: RefCell::new(None),
            list_signature: RefCell::new(Vec::new()),
            facets_signature: RefCell::new(Vec::new()),
            photos_journal_path: RefCell::new(None),
            picker: RefCell::new(None),
        });

        section.wire_signals();
        section
    }

    fn wire_signals(self: &Rc<Self>) {
        // Add / choose folder
        {
            let weak = Rc::downgrade(self);
            self.add_button.connect_clicked(move |btn| {
                if let Some(s) = weak.upgrade() {
                    s.pick_folder(btn, None);
                }
            });
        }

        // Check-card primary / secondary actions
        {
            let weak = Rc::downgrade(self);
            self.check_primary.connect_clicked(move |btn| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                let check = s.pending_check.borrow().clone();
                match check {
                    Some(PathCheckResult::AlreadyAdded { folder_id, .. }) => {
                        *s.pending_check.borrow_mut() = None;
                        s.open_detail(folder_id);
                    }
                    Some(PathCheckResult::Overlaps { .. })
                    | Some(PathCheckResult::Refused { .. }) => {
                        *s.pending_check.borrow_mut() = None;
                        s.repaint_from_cached();
                        s.pick_folder(btn, None);
                    }
                    _ => {}
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.check_secondary.connect_clicked(move |_| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                let check = s.pending_check.borrow().clone();
                if let Some(PathCheckResult::Overlaps { path, target, .. }) = check {
                    *s.pending_check.borrow_mut() = None;
                    s.run_action(
                        FolderActionRequest::BeginSetup {
                            path,
                            overlap: Some(target),
                        },
                        true,
                    );
                }
            });
        }

        // Back button (detail -> list)
        {
            let weak = Rc::downgrade(self);
            self.back_button.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    *s.selected_id.borrow_mut() = None;
                    s.backfill_open.set(false);
                    s.mount_confirm_open.set(false);
                    s.software_confirm_open.set(false);
                    s.remove_confirm_open.set(false);
                    s.clear_photos_open_error();
                    s.repaint_from_cached();
                }
            });
        }

        // Software packages switches, show-all buttons, and steady-state confirmation
        {
            let weak = Rc::downgrade(self);
            self.preview_software
                .switch
                .connect_state_set(move |_, on| {
                    let Some(s) = weak.upgrade() else {
                        return glib::Propagation::Proceed;
                    };
                    if s.painting.get() {
                        return glib::Propagation::Proceed;
                    }
                    if let Some(id) = s.selected() {
                        s.run_action(
                            FolderActionRequest::SetIncludeSoftwarePackages { id, enabled: on },
                            false,
                        );
                    }
                    glib::Propagation::Proceed
                });
        }
        {
            let weak = Rc::downgrade(self);
            self.detail_software
                .switch
                .connect_state_set(move |sw, on| {
                    let Some(s) = weak.upgrade() else {
                        return glib::Propagation::Proceed;
                    };
                    if s.painting.get() {
                        return glib::Propagation::Proceed;
                    }
                    if on {
                        s.software_confirm_open.set(true);
                        s.painting.set(true);
                        sw.set_active(false);
                        s.painting.set(false);
                        s.repaint_from_cached();
                        return glib::Propagation::Stop;
                    }
                    s.software_confirm_open.set(false);
                    if let Some(id) = s.selected() {
                        s.run_action(
                            FolderActionRequest::SetIncludeSoftwarePackages { id, enabled: false },
                            false,
                        );
                    }
                    glib::Propagation::Proceed
                });
        }
        if let Some(confirm_btn) = &self.detail_software.confirm_btn {
            let weak = Rc::downgrade(self);
            confirm_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.software_confirm_open.set(false);
                    s.run_action(
                        FolderActionRequest::SetIncludeSoftwarePackages { id, enabled: true },
                        false,
                    );
                }
            });
        }
        if let Some(cancel_btn) = &self.detail_software.cancel_btn {
            let weak = Rc::downgrade(self);
            cancel_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.software_confirm_open.set(false);
                    s.repaint_from_cached();
                }
            });
        }
        for show_all in [
            &self.preview_software.show_all_btn,
            &self.detail_software.show_all_btn,
        ] {
            let weak = Rc::downgrade(self);
            show_all.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.software_expanded.borrow_mut().insert(id);
                    s.repaint_from_cached();
                }
            });
        }

        // Mounted-drive content-read switch + inline confirmation
        {
            let weak = Rc::downgrade(self);
            self.mount_switch.connect_state_set(move |sw, on| {
                let Some(s) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                if s.painting.get() {
                    return glib::Propagation::Proceed;
                }
                if on {
                    s.mount_confirm_open.set(true);
                    s.painting.set(true);
                    sw.set_active(false);
                    s.painting.set(false);
                    s.repaint_from_cached();
                    return glib::Propagation::Stop;
                }
                s.mount_confirm_open.set(false);
                if let Some(id) = s.selected() {
                    s.run_action(
                        FolderActionRequest::SetReadMountContents { id, enabled: false },
                        false,
                    );
                }
                glib::Propagation::Proceed
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.mount_confirm_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.mount_confirm_open.set(false);
                    s.run_action(
                        FolderActionRequest::SetReadMountContents { id, enabled: true },
                        false,
                    );
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.mount_cancel_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.mount_confirm_open.set(false);
                    s.repaint_from_cached();
                }
            });
        }

        // Per-folder on/off switch
        {
            let weak = Rc::downgrade(self);
            self.detail_switch.connect_state_set(move |_, on| {
                let Some(s) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                if s.painting.get() {
                    return glib::Propagation::Proceed;
                }
                if let Some(id) = s.selected() {
                    let req = if on {
                        FolderActionRequest::TurnOn { id }
                    } else {
                        FolderActionRequest::TurnOff { id }
                    };
                    s.run_action(req, false);
                }
                glib::Propagation::Proceed
            });
        }

        // Pause / Resume buttons
        {
            let weak = Rc::downgrade(self);
            self.pause_button.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.run_action(FolderActionRequest::Pause { id }, false);
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.resume_button.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.run_action(FolderActionRequest::Resume { id }, false);
                }
            });
        }

        // Banner primary (choose folder / repoint) and secondary (try again)
        {
            let weak = Rc::downgrade(self);
            self.banner_primary.connect_clicked(move |btn| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.pick_folder(btn, Some(id));
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.banner_secondary.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.run_action(FolderActionRequest::Retry { id }, false);
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.cant_read_retry.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.run_action(FolderActionRequest::Retry { id }, false);
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.change_folder_button.connect_clicked(move |btn| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.pick_folder(btn, Some(id));
                }
            });
        }

        // Kind checkboxes
        for check in &self.kind_checks {
            let weak = Rc::downgrade(self);
            check.connect_toggled(move |_| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                if s.painting.get() {
                    return;
                }
                let Some(id) = s.selected() else {
                    return;
                };
                let kinds = s.read_kinds();
                s.kinds_error.set_visible(!kinds.any_selected());
                if !kinds.any_selected() {
                    s.confirm_button.set_sensitive(false);
                }
                s.run_action(FolderActionRequest::SetKinds { id, kinds }, false);
            });
        }

        // Shared folder photo selection controls
        {
            let weak = Rc::downgrade(self);
            self.photos_use_switch.connect_state_set(move |_, on| {
                let Some(s) = weak.upgrade() else {
                    return glib::Propagation::Proceed;
                };
                if s.painting.get() {
                    return glib::Propagation::Proceed;
                }
                if let Some(id) = s.selected() {
                    s.clear_photos_open_error();
                    s.run_action(
                        FolderActionRequest::SetPhotoPath {
                            id,
                            enabled: on,
                            include_history: false,
                        },
                        false,
                    );
                }
                glib::Propagation::Proceed
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.photos_interp_personal.connect_toggled(move |btn| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                if btn.is_active()
                    && !s.painting.get()
                    && let Some(id) = s.selected()
                {
                    s.run_action(
                        FolderActionRequest::SetPhotoInterpretation {
                            id,
                            interpretation: FolderInterpretation::PersonalPhotoCollection,
                        },
                        false,
                    );
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.photos_interp_mixed.connect_toggled(move |btn| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                if btn.is_active()
                    && !s.painting.get()
                    && let Some(id) = s.selected()
                {
                    s.run_action(
                        FolderActionRequest::SetPhotoInterpretation {
                            id,
                            interpretation: FolderInterpretation::Mixed,
                        },
                        false,
                    );
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.photos_keep_originals_switch
                .connect_state_set(move |_, on| {
                    let Some(s) = weak.upgrade() else {
                        return glib::Propagation::Proceed;
                    };
                    if s.painting.get() {
                        return glib::Propagation::Proceed;
                    }
                    if let Some(id) = s.selected() {
                        s.run_action(
                            FolderActionRequest::SetKeepOriginals { id, enabled: on },
                            false,
                        );
                    }
                    glib::Propagation::Proceed
                });
        }
        {
            let weak = Rc::downgrade(self);
            self.photos_scan_older_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.clear_photos_open_error();
                    s.run_action(FolderActionRequest::ScanOlderPhotoHistory { id }, false);
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.photos_open_journal_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(path) = s.photos_journal_path.borrow().clone()
                {
                    s.open_journal_path(path);
                }
            });
        }

        // Facet dropdown
        {
            let weak = Rc::downgrade(self);
            self.facet_dropdown.connect_selected_notify(move |dd| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                if s.painting.get() {
                    return;
                }
                let Some(id) = s.selected() else {
                    return;
                };
                let idx = dd.selected() as usize;
                let facet: Option<FacetOption> = if idx == 0 {
                    None
                } else {
                    s.doc
                        .borrow()
                        .as_ref()
                        .and_then(|d| d.facets.get(idx - 1).cloned())
                };
                s.run_action(FolderActionRequest::SetFacet { id, facet }, false);
            });
        }

        // History span radios
        for (radio, span) in self.span_radios.iter().zip(SPANS) {
            let weak = Rc::downgrade(self);
            radio.connect_toggled(move |btn| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                if btn.is_active() && !s.painting.get() {
                    s.span.set(span);
                    if let Some(id) = s.selected() {
                        s.run_action(FolderActionRequest::Preview { id, span }, false);
                    }
                }
            });
        }

        // Preview retry
        {
            let weak = Rc::downgrade(self);
            self.preview_retry.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.run_action(
                        FolderActionRequest::Preview {
                            id,
                            span: s.span.get(),
                        },
                        false,
                    );
                }
            });
        }

        // Confirm setup / backfill
        {
            let weak = Rc::downgrade(self);
            self.confirm_button.connect_clicked(move |_| {
                let Some(s) = weak.upgrade() else {
                    return;
                };
                let Some(id) = s.selected() else {
                    return;
                };
                if !s.read_kinds().any_selected() {
                    return;
                }
                let span = s.span.get();
                s.backfill_open.set(false);
                s.run_action(FolderActionRequest::Confirm { id, span }, false);
            });
        }

        // Bring in older files & cancel
        {
            let weak = Rc::downgrade(self);
            self.bring_older_button.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(id) = s.selected()
                {
                    s.backfill_open.set(true);
                    s.repaint_from_cached();
                    s.run_action(
                        FolderActionRequest::Preview {
                            id,
                            span: s.span.get(),
                        },
                        false,
                    );
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.backfill_cancel.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.backfill_open.set(false);
                    s.repaint_from_cached();
                }
            });
        }

        // Remove folder + inline confirmation
        {
            let weak = Rc::downgrade(self);
            self.remove_button.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.remove_confirm_open.set(true);
                    s.repaint_from_cached();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.remove_cancel_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade() {
                    s.remove_confirm_open.set(false);
                    s.repaint_from_cached();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.remove_confirm_btn.connect_clicked(move |_| {
                if let Some(s) = weak.upgrade()
                    && let Some(req) = take_remove_request(
                        &s.selected_id,
                        &[
                            &s.remove_confirm_open,
                            &s.mount_confirm_open,
                            &s.software_confirm_open,
                            &s.backfill_open,
                        ],
                    )
                {
                    s.run_action(req, false);
                }
            });
        }
    }

    pub fn set_shown(self: &Rc<Self>, shown: bool) {
        self.shown.set(shown);
        if shown && self.confirmed.get() {
            if !self.facets_requested.replace(true) {
                self.run_action(FolderActionRequest::RefreshFacets, false);
            }
            self.maybe_request_preview();
        }
    }

    /// The selected folder's id, as an owned copy. Read it through here so an
    /// `if let` never keeps the selection borrowed while its body runs.
    fn selected(&self) -> Option<String> {
        self.selected_id.borrow().clone()
    }

    fn clear_photos_open_error(&self) {
        self.photos_open_error.set_text("");
        self.photos_open_error.set_visible(false);
    }

    fn open_journal_path(self: &Rc<Self>, path: String) {
        if !self.confirmed.get() {
            crate::deck::show_journal();
            return;
        }
        self.clear_photos_open_error();
        let section = Rc::clone(self);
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
            if !opened {
                section
                    .photos_open_error
                    .set_text(copy::photos_open_failed());
                section.photos_open_error.set_visible(true);
            }
        });
    }

    fn open_detail(self: &Rc<Self>, id: String) {
        *self.selected_id.borrow_mut() = Some(id);
        self.backfill_open.set(false);
        self.mount_confirm_open.set(false);
        self.software_confirm_open.set(false);
        self.remove_confirm_open.set(false);
        self.clear_photos_open_error();
        self.repaint_from_cached();
        self.maybe_request_preview();
    }

    fn read_kinds(&self) -> FolderKinds {
        FolderKinds {
            notes: self.kind_checks[0].is_active(),
            documents: self.kind_checks[1].is_active(),
            transcripts: self.kind_checks[2].is_active(),
            screenshots: self.kind_checks[3].is_active(),
            photos: self.kind_checks[4].is_active(),
            other: self.kind_checks[5].is_active(),
        }
    }

    fn pick_folder(self: &Rc<Self>, button: &gtk::Button, repoint_id: Option<String>) {
        if repoint_id.is_none() && !self.confirmed.get() {
            return;
        }
        let picker = gtk::FileChooserNative::new(
            Some(copy::choose_folder()),
            button.root().and_downcast::<gtk::Window>().as_ref(),
            gtk::FileChooserAction::SelectFolder,
            Some(solstone_linux::copy::obsidian_chooser_accept()),
            Some(solstone_linux::copy::obsidian_cancel()),
        );
        let weak = Rc::downgrade(self);
        picker.connect_response(move |picker, response| {
            if let Some(s) = weak.upgrade() {
                if response == gtk::ResponseType::Accept
                    && let Some(path) = picker.file().and_then(|file| file.path())
                    && let Some(path_str) = path.to_str()
                {
                    let chosen = path_str.to_owned();
                    if let Some(id) = repoint_id.clone() {
                        s.run_action(FolderActionRequest::Repoint { id, path: chosen }, false);
                    } else {
                        s.check_new_folder(chosen);
                    }
                }
                s.picker.borrow_mut().take();
            }
            picker.destroy();
        });
        picker.show();
        *self.picker.borrow_mut() = Some(picker);
    }

    fn check_new_folder(self: &Rc<Self>, path: String) {
        if self.busy.get() || !self.confirmed.get() {
            return;
        }
        self.busy.set(true);
        self.paint_busy();
        let section = Rc::clone(self);
        glib::MainContext::default().spawn_local(async move {
            let res = check_path_dbus(&path).await;
            section.busy.set(false);
            match res {
                Some(PathCheckResult::Ready { path, .. }) => {
                    *section.pending_check.borrow_mut() = None;
                    section.run_action(
                        FolderActionRequest::BeginSetup {
                            path,
                            overlap: None,
                        },
                        true,
                    );
                }
                Some(other) => {
                    *section.pending_check.borrow_mut() = Some(other);
                    section.repaint_from_cached();
                }
                None => {
                    section.paint_busy();
                }
            }
        });
    }

    fn run_action(self: &Rc<Self>, req: FolderActionRequest, select_newest: bool) {
        if self.busy.get() || !allowed(&req, self.confirmed.get()) {
            return;
        }
        let prev_ids: Vec<String> = self
            .doc
            .borrow()
            .as_ref()
            .map(|d| d.folders.iter().map(|f| f.id.clone()).collect())
            .unwrap_or_default();
        self.busy.set(true);
        self.paint_busy();
        let section = Rc::clone(self);
        glib::MainContext::default().spawn_local(async move {
            let raw = send_action_dbus(&req).await;
            section.busy.set(false);
            if let Some(doc) = raw
                .as_deref()
                .and_then(solstone_linux::folders::decode_document)
            {
                if select_newest
                    && let Some(added) = doc
                        .folders
                        .iter()
                        .find(|f| !prev_ids.contains(&f.id))
                        .or_else(|| doc.folders.last())
                {
                    *section.selected_id.borrow_mut() = Some(added.id.clone());
                    section.backfill_open.set(false);
                    section.mount_confirm_open.set(false);
                    section.software_confirm_open.set(false);
                    section.remove_confirm_open.set(false);
                }
                crate::deck::take_folders(doc);
                section.maybe_request_preview();
            } else {
                section.paint_busy();
            }
        });
    }

    fn maybe_request_preview(self: &Rc<Self>) {
        if !self.shown.get() || self.busy.get() {
            return;
        }
        let Some(id) = self.selected() else {
            return;
        };
        let needs = self.doc.borrow().as_ref().is_some_and(|doc| {
            doc.folders.iter().find(|f| f.id == id).is_some_and(|f| {
                let chooser_shown = f.mode == FolderMode::SettingUp || self.backfill_open.get();
                chooser_shown
                    && f.kinds.any_selected()
                    && f.preview
                        .as_ref()
                        .is_none_or(|p| !p.failed && p.span != Some(self.span.get()))
            })
        });
        if needs {
            self.run_action(
                FolderActionRequest::Preview {
                    id,
                    span: self.span.get(),
                },
                false,
            );
        }
    }

    fn paint_busy(&self) {
        let busy = self.busy.get();
        let can_start = self.confirmed.get() && !busy;
        self.add_button.set_sensitive(can_start);
        self.check_actions.set_sensitive(can_start);
        self.detail_switch
            .set_sensitive(can_start || self.detail_switch.is_active() && !busy);
        self.pause_button.set_sensitive(!busy);
        self.resume_button.set_sensitive(!busy);
        self.change_folder_button.set_sensitive(!busy);
        self.bring_older_button.set_sensitive(can_start);
        self.mount_switch.set_sensitive(!busy);
        self.mount_confirm_btn.set_sensitive(!busy);
        self.preview_software.switch.set_sensitive(!busy);
        self.detail_software.switch.set_sensitive(!busy);
        if let Some(btn) = &self.detail_software.confirm_btn {
            btn.set_sensitive(!busy);
        }
        self.photos_use_switch
            .set_sensitive(can_start || self.photos_use_switch.is_active() && !busy);
        self.photos_interp_mixed.set_sensitive(!busy);
        self.photos_interp_personal.set_sensitive(!busy);
        self.photos_keep_originals_switch.set_sensitive(!busy);
        self.photos_scan_older_btn.set_sensitive(can_start);
        self.photos_open_journal_btn.set_sensitive(!busy);
        self.remove_confirm_btn.set_sensitive(!busy);
        for radio in &self.span_radios {
            radio.set_sensitive(!busy);
        }
        if busy {
            self.confirm_button.set_sensitive(false);
        }
    }

    fn repaint_from_cached(self: &Rc<Self>) {
        crate::deck::refresh_now();
    }

    pub fn update(
        self: &Rc<Self>,
        doc: Option<&FoldersDocument>,
        intake: &IntakeFile,
        confirmed: bool,
    ) {
        if !confirmed {
            self.backfill_open.set(false);
            self.pending_check.borrow_mut().take();
            self.facets_requested.set(false);
        }
        self.confirmed.set(confirmed);
        self.history_notice.set_visible(!confirmed);
        *self.doc.borrow_mut() = doc.cloned();
        let Some(doc) = doc else {
            self.root.set_visible(false);
            return;
        };
        self.root.set_visible(true);
        self.unsaved_note.set_visible(doc.choice_unsaved);
        self.add_refused_note.set_visible(doc.add_refused);

        // If selected folder disappeared, fall back to list.
        let active_folder: Option<FolderSummary> = {
            let sel = self.selected();
            sel.and_then(|id| doc.folders.iter().find(|f| f.id == id).cloned())
        };
        if active_folder.is_none() && self.selected_id.borrow().is_some() {
            *self.selected_id.borrow_mut() = None;
            self.backfill_open.set(false);
            self.mount_confirm_open.set(false);
            self.software_confirm_open.set(false);
            self.remove_confirm_open.set(false);
        }

        if let Some(folder) = active_folder {
            self.list_box.set_visible(false);
            self.detail_box.set_visible(true);
            self.paint_detail(doc, &folder);
        } else {
            self.detail_box.set_visible(false);
            self.list_box.set_visible(true);
            self.paint_list(doc, intake);
        }
        self.paint_busy();
    }

    fn paint_list(self: &Rc<Self>, doc: &FoldersDocument, intake: &IntakeFile) {
        let empty = doc.folders.is_empty();
        let confirmed = self.confirmed.get();
        self.empty_breath.set_visible(empty && confirmed);
        self.add_button.set_visible(confirmed);
        self.add_button.set_label(if empty {
            copy::choose_folder()
        } else {
            copy::add_folder()
        });

        // Rebuild folder list rows only when visible text changes.
        let mut sig: Vec<String> = Vec::with_capacity(doc.folders.len());
        for f in &doc.folders {
            let w = solstone_linux::folders::folder_word(f);
            sig.push(format!(
                "{}|{}|{}|{}|{}|{:?}|{:?}",
                f.id,
                f.name,
                shell_model::state_label(w),
                f.facet.as_ref().map(|x| x.title.as_str()).unwrap_or(""),
                f.items_taken_in,
                f.progress,
                f.attention
            ));
        }
        if *self.list_signature.borrow() != sig {
            *self.list_signature.borrow_mut() = sig;
            while let Some(child) = self.list_rows_box.first_child() {
                self.list_rows_box.remove(&child);
            }
            for f in &doc.folders {
                let btn = self.build_folder_row(f);
                self.list_rows_box.append(&btn);
            }
        }
        self.list_rows_box.set_visible(!empty);

        // Pending path check card (AlreadyAdded / Overlap / Refused)
        let pending = self.pending_check.borrow().clone();
        match pending {
            Some(PathCheckResult::AlreadyAdded { name, .. }) => {
                self.check_heading.set_text(&copy::f21_notice(&name));
                self.check_body.set_visible(false);
                self.check_primary.set_label(&copy::f21_open(&name));
                self.check_primary.set_visible(true);
                self.check_secondary.set_visible(false);
                self.check_actions.set_visible(true);
                self.check_card.set_visible(true);
            }
            Some(PathCheckResult::Overlaps { target, .. }) => {
                self.check_heading.set_text(&copy::overlap_heading(&target));
                self.check_body.set_text(copy::overlap_body());
                self.check_body.set_visible(true);
                self.check_primary.set_label(copy::overlap_choose());
                self.check_primary.set_visible(true);
                self.check_secondary.set_label(copy::overlap_override());
                self.check_secondary.set_visible(true);
                self.check_actions.set_visible(true);
                self.check_card.set_visible(true);
            }
            Some(PathCheckResult::Refused { .. }) => {
                self.check_heading.set_text(copy::refused());
                self.check_body.set_visible(false);
                self.check_primary.set_label(copy::choose_folder());
                self.check_primary.set_visible(true);
                self.check_secondary.set_visible(false);
                self.check_actions.set_visible(true);
                self.check_card.set_visible(true);
            }
            _ => {
                self.check_card.set_visible(false);
            }
        }

        // Aggregate intake totals
        let total = shell_model::folders_so_far(intake);
        let (started, last_raw) = match intake {
            IntakeFile::Rows(rows) => (
                rows.folders.started.as_deref(),
                rows.folders.last.as_deref(),
            ),
            IntakeFile::Missing | IntakeFile::Refused => (None, None),
        };
        let so_far = shell_model::page_total_now(&total, started);
        self.list_so_far_row.set_visible(!empty && so_far.is_some());
        self.list_so_far
            .set_text(so_far.as_deref().unwrap_or_default());
        let last = shell_model::source_last_now(intake, last_raw);
        let last = shell_model::last_text(&last);
        self.list_last_row.set_visible(!empty && last.is_some());
        self.list_last.set_text(last.unwrap_or_default());
    }

    fn build_folder_row(self: &Rc<Self>, folder: &FolderSummary) -> gtk::Button {
        let btn = gtk::Button::new();
        btn.add_css_class("sol-status-import");
        btn.set_has_frame(false);
        btn.set_halign(gtk::Align::Fill);

        let outer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let lines = gtk::Box::new(gtk::Orientation::Vertical, 2);
        lines.set_hexpand(true);

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let name = gtk::Label::new(Some(&folder.name));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-remote-device");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        top.append(&name);
        if let Some(facet) = &folder.facet {
            let pill = gtk::Label::new(Some(&facet.title));
            pill.add_css_class("sol-faint");
            pill.add_css_class("sol-quiet");
            top.append(&pill);
        }
        lines.append(&top);

        let word = solstone_linux::folders::folder_word(folder);
        let sub_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let mark = mark_widget();
        paint_mark(&mark, word);
        let state = gtk::Label::new(Some(shell_model::state_label(word)));
        paint_word(&state, word);
        state.add_css_class("sol-quiet");
        sub_row.append(&mark);
        sub_row.append(&state);

        if let Some([done, total]) = folder.progress {
            let p = gtk::Label::new(Some(&copy::f10(done, total)));
            p.add_css_class("sol-faint");
            p.add_css_class("sol-quiet");
            crate::format::wrap_label(&p);
            p.set_xalign(0.0);
            sub_row.append(&p);
        } else if folder.items_taken_in > 0 {
            let count = gtk::Label::new(Some(&shell_model::format_items(folder.items_taken_in)));
            count.add_css_class("sol-faint");
            count.add_css_class("sol-quiet");
            sub_row.append(&count);
        }
        lines.append(&sub_row);

        let chev = gtk::Label::new(Some("\u{203a}"));
        chev.add_css_class("sol-faint");
        outer.append(&lines);
        outer.append(&chev);
        btn.set_child(Some(&outer));

        let id = folder.id.clone();
        let weak = Rc::downgrade(self);
        btn.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.open_detail(id.clone());
            }
        });
        btn
    }

    fn paint_detail(self: &Rc<Self>, doc: &FoldersDocument, folder: &FolderSummary) {
        self.painting.set(true);

        let word = solstone_linux::folders::folder_word(folder);
        self.detail_name.set_text(&folder.name);
        paint_mark(&self.detail_mark, word);
        self.detail_word.set_text(shell_model::state_label(word));
        paint_word(&self.detail_word, word);

        let setting_up = folder.mode == FolderMode::SettingUp;
        self.detail_switch.set_visible(!setting_up);
        if !setting_up {
            let on = matches!(folder.mode, FolderMode::On | FolderMode::Paused);
            if self.detail_switch.is_active() != on {
                self.detail_switch.set_active(on);
            }
        }

        // Pause / Resume buttons (never pause when computer-paused or off/setup)
        let show_pause = folder.mode == FolderMode::On
            && !folder.paused_by_computer
            && folder.attention.is_none();
        let show_resume = folder.mode == FolderMode::Paused && folder.attention.is_none();
        self.pause_button.set_visible(show_pause);
        self.resume_button.set_visible(show_resume);
        self.pause_row.set_visible(show_pause || show_resume);

        // Attention / Pause / Pairing / Journal capability banner
        let (banner, show_pick, show_retry) = match folder.attention {
            Some(FolderAttention::Missing) => (Some(copy::e1(&folder.name)), true, false),
            Some(FolderAttention::Unmounted) => (Some(copy::e_unmounted(&folder.name)), true, true),
            Some(FolderAttention::Unreadable) => (Some(copy::e2(&folder.name)), true, true),
            None if folder.mode == FolderMode::Paused => {
                (Some(copy::f15().to_owned()), false, false)
            }
            None if folder.mode == FolderMode::On && folder.paused_by_computer => {
                (Some(copy::f15b().to_owned()), false, false)
            }
            None if folder.mode == FolderMode::Off => (Some(copy::f16().to_owned()), false, false),
            None if folder.mode == FolderMode::On && !doc.paired => {
                (Some(copy::f12().to_owned()), false, false)
            }
            None if folder.mode == FolderMode::On && doc.journal_lists == Some(false) => {
                (Some(copy::f13().to_owned()), false, false)
            }
            _ => (None, false, false),
        };
        if let Some(msg) = banner {
            self.banner_text.set_text(&msg);
            self.banner_primary.set_visible(show_pick);
            self.banner_secondary.set_visible(show_retry);
            self.banner_box.set_visible(true);
        } else {
            self.banner_box.set_visible(false);
        }

        // Band 4 progress
        if let Some([done, total]) = folder.progress
            && folder.mode == FolderMode::On
        {
            self.progress_label.set_text(&copy::f10(done, total));
            self.progress_label.set_visible(true);
        } else {
            self.progress_label.set_visible(false);
        }

        // Non-fatal unreadable files & content fallback notices
        if folder.cant_read > 0 {
            self.cant_read_label
                .set_text(&copy::cant_read(folder.cant_read));
            self.cant_read_box.set_visible(true);
        } else {
            self.cant_read_box.set_visible(false);
        }
        if folder.fallback_to_details > 0 {
            self.fallback_label
                .set_text(&copy::fallback_to_details(folder.fallback_to_details));
            self.fallback_label.set_visible(true);
        } else {
            self.fallback_label.set_visible(false);
        }

        // Kind checkboxes
        let flags = [
            folder.kinds.notes,
            folder.kinds.documents,
            folder.kinds.transcripts,
            folder.kinds.screenshots,
            folder.kinds.photos,
            folder.kinds.other,
        ];
        for (check, val) in self.kind_checks.iter().zip(flags) {
            if check.is_active() != val {
                check.set_active(val);
            }
        }
        self.kinds_error.set_visible(!folder.kinds.any_selected());
        self.kinds_note.set_visible(!setting_up);

        // Software packages steady-state section (on or paused folders only)
        let software_expanded = self.software_expanded.borrow().contains(&folder.id);
        let steady_folder = matches!(folder.mode, FolderMode::On | FolderMode::Paused);
        if folder.include_software_packages || !steady_folder {
            self.software_confirm_open.set(false);
        }
        let show_detail_software = steady_folder
            && (folder.include_software_packages
                || !folder.excluded_packages.is_empty()
                || folder.software_packages_rechecking);
        self.detail_software.paint(
            show_detail_software,
            folder.returning,
            folder.include_software_packages,
            &folder.excluded_packages,
            software_expanded,
            self.software_confirm_open.get(),
        );

        // Shared folder photo selection section
        let photo_pres = photo_section_presentation(doc, folder);
        self.photos_box.set_visible(photo_pres.show_section);
        self.span_photos_note
            .set_visible(photo_pres.show_span_activity_only_note);
        if photo_pres.show_section {
            self.photos_opt_in_row
                .set_visible(photo_pres.show_opt_in_switch);
            if photo_pres.show_opt_in_switch
                && self.photos_use_switch.is_active() != folder.photo_path_opted_in
            {
                self.photos_use_switch
                    .set_active(folder.photo_path_opted_in);
            }
            if let Some(caption) = photo_pres.opt_in_caption {
                self.photos_use_note.set_text(match caption {
                    PhotoOptInCaption::Off => copy::photos_use_selection_off(),
                    PhotoOptInCaption::FutureOnly => copy::photos_future_only_note(),
                    PhotoOptInCaption::SetupIntro => copy::photos_setup_intro(),
                    PhotoOptInCaption::On => copy::photos_use_selection_on(),
                });
                self.photos_use_note.set_visible(true);
            } else {
                self.photos_use_note.set_visible(false);
            }

            self.photos_controls_box
                .set_visible(photo_pres.show_controls);
            if photo_pres.show_controls {
                let want_personal =
                    folder.photo_interpretation == FolderInterpretation::PersonalPhotoCollection;
                if want_personal && !self.photos_interp_personal.is_active() {
                    self.photos_interp_personal.set_active(true);
                } else if !want_personal && !self.photos_interp_mixed.is_active() {
                    self.photos_interp_mixed.set_active(true);
                }
                if self.photos_keep_originals_switch.is_active() != folder.keep_originals {
                    self.photos_keep_originals_switch
                        .set_active(folder.keep_originals);
                }

                if photo_pres.show_status
                    && let Some(primary) = photo_pres.primary_status
                {
                    self.photos_status_primary
                        .set_text(&primary_status_text(primary));
                    self.photos_status_primary.set_visible(true);
                    if photo_pres.waiting_on_device > 0 {
                        self.photos_status_waiting
                            .set_text(&copy::photos_waiting_device(photo_pres.waiting_on_device));
                        self.photos_status_waiting.set_visible(true);
                    } else {
                        self.photos_status_waiting.set_visible(false);
                    }
                    if photo_pres.unavailable > 0 {
                        self.photos_status_unavailable
                            .set_text(&copy::photos_unavailable_count(photo_pres.unavailable));
                        self.photos_status_unavailable.set_visible(true);
                    } else {
                        self.photos_status_unavailable.set_visible(false);
                    }
                    if photo_pres.selected_originals > 0 {
                        self.photos_status_originals
                            .set_text(&copy::photos_status_originals(
                                photo_pres.selected_originals,
                            ));
                        self.photos_status_originals.set_visible(true);
                    } else {
                        self.photos_status_originals.set_visible(false);
                    }
                    if photo_pres.undated > 0 {
                        self.photos_status_undated
                            .set_text(&copy::photos_status_undated(photo_pres.undated));
                        self.photos_status_undated.set_visible(true);
                    } else {
                        self.photos_status_undated.set_visible(false);
                    }
                    self.photos_status_card.set_visible(true);
                } else {
                    self.photos_status_card.set_visible(false);
                }

                if let Some(notice) = photo_pres.export_notice {
                    self.photos_export_label.set_text(match notice {
                        PhotoExportNotice::GoogleTakeout => copy::photos_export_takeout(),
                        PhotoExportNotice::Generic => copy::photos_export_generic(),
                    });
                    self.photos_export_label.set_visible(true);
                    self.photos_export_card.set_visible(true);
                } else {
                    self.photos_export_card.set_visible(false);
                }

                let has_journal_action = photo_pres.journal_action != PhotoJournalAction::None;
                self.photos_scan_older_btn
                    .set_visible(photo_pres.show_scan_older_action);
                self.photos_open_journal_btn.set_visible(has_journal_action);
                if has_journal_action {
                    let label = match &photo_pres.journal_action {
                        PhotoJournalAction::ChooseInitial { .. } => {
                            copy::photos_choose_in_journal()
                        }
                        PhotoJournalAction::ChooseOlder { .. } => {
                            copy::photos_choose_older_in_journal()
                        }
                        PhotoJournalAction::OpenJournal { .. } => copy::photos_open_journal(),
                        PhotoJournalAction::None => "",
                    };
                    self.photos_open_journal_btn.set_label(label);
                    if let Some(lbl) = self
                        .photos_open_journal_btn
                        .child()
                        .and_downcast::<gtk::Label>()
                    {
                        crate::format::wrap_label(&lbl);
                        lbl.set_justify(gtk::Justification::Center);
                    }
                    if photo_pres.journal_action.is_prominent() {
                        self.photos_open_journal_btn.add_css_class("sol-primary");
                    } else {
                        self.photos_open_journal_btn.remove_css_class("sol-primary");
                    }
                    *self.photos_journal_path.borrow_mut() =
                        photo_pres.journal_action.path().map(str::to_owned);
                } else {
                    *self.photos_journal_path.borrow_mut() = None;
                }
                self.photos_actions_box
                    .set_visible(photo_pres.show_scan_older_action || has_journal_action);
            } else {
                *self.photos_journal_path.borrow_mut() = None;
            }
        } else {
            *self.photos_journal_path.borrow_mut() = None;
        }

        // Mounted-drive content reads section
        let show_mount_section =
            folder.limited_mount || folder.read_mount_contents || folder.mount_waiting > 0;
        self.mount_box.set_visible(show_mount_section);
        if show_mount_section {
            if folder.read_mount_contents {
                self.mount_confirm_open.set(false);
            }
            if self.mount_switch.is_active() != folder.read_mount_contents {
                self.mount_switch.set_active(folder.read_mount_contents);
            }
            self.mount_note_label
                .set_text(if folder.read_mount_contents {
                    copy::mount_on_note()
                } else {
                    copy::mount_off_note()
                });

            let status_line = if !setting_up && folder.mount_waiting > 0 {
                let size = format_bytes(folder.mount_waiting_bytes);
                if !folder.read_mount_contents {
                    Some(copy::mount_waiting_off(folder.mount_waiting, &size))
                } else if let Some(reason) = folder.mount_hold {
                    Some(copy::mount_hold(reason, folder.mount_waiting, &size))
                } else if folder.mode == FolderMode::On
                    && !folder.paused_by_computer
                    && folder.attention.is_none()
                    && doc.paired
                    && !doc.offline
                    && doc.journal_lists != Some(false)
                {
                    Some(copy::mount_reading(folder.mount_waiting, &size))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(line) = status_line {
                self.mount_status_label.set_text(&line);
                self.mount_status_label.set_visible(true);
            } else {
                self.mount_status_label.set_visible(false);
            }

            let confirming_mount = self.mount_confirm_open.get() && !folder.read_mount_contents;
            self.mount_confirm_card.set_visible(confirming_mount);
            if confirming_mount {
                let span = self.span.get();
                let (count, bytes) = if setting_up || self.backfill_open.get() {
                    folder
                        .preview
                        .as_ref()
                        .filter(|p| p.span == Some(span) && !p.failed)
                        .map(|p| (p.mount_content_items, p.mount_content_bytes))
                        .unwrap_or((folder.mount_waiting, folder.mount_waiting_bytes))
                } else {
                    (folder.mount_waiting, folder.mount_waiting_bytes)
                };
                self.mount_confirm_body
                    .set_text(&copy::mount_confirm_body(count, &format_bytes(bytes)));
            }
        } else {
            self.mount_confirm_open.set(false);
            self.mount_confirm_card.set_visible(false);
        }

        // Facet dropdown
        let mut facet_sig: Vec<String> = vec![copy::facet_none().to_owned()];
        for opt in &doc.facets {
            facet_sig.push(opt.title.clone());
        }
        if *self.facets_signature.borrow() != facet_sig {
            *self.facets_signature.borrow_mut() = facet_sig.clone();
            let refs: Vec<&str> = facet_sig.iter().map(String::as_str).collect();
            let list = gtk::StringList::new(&refs);
            self.facet_dropdown.set_model(Some(&list));
        }
        let selected_idx = folder
            .facet
            .as_ref()
            .and_then(|cur| doc.facets.iter().position(|o| o.name == cur.name))
            .map(|i| (i + 1) as u32)
            .unwrap_or(0);
        if self.facet_dropdown.selected() != selected_idx {
            self.facet_dropdown.set_selected(selected_idx);
        }
        let facets_ready = doc.facets_state == FacetsAvailability::Ready && !doc.facets.is_empty();
        self.facet_dropdown
            .set_sensitive(facets_ready && !self.busy.get());
        let facet_note =
            solstone_linux::folders::facet_note(doc, folder.facet.as_ref(), setting_up);
        self.facet_help.set_text(&facet_note);

        // History / Backfill chooser
        let chooser_shown =
            self.confirmed.get() && doc.paired && (setting_up || self.backfill_open.get());
        self.chooser_box.set_visible(chooser_shown);
        self.bring_older_button.set_visible(
            folder.mode == FolderMode::On
                && !chooser_shown
                && self.confirmed.get()
                && doc.paired
                && folder.attention.is_none(),
        );
        if chooser_shown {
            let span = self.span.get();
            if let Some(idx) = SPANS.iter().position(|s| *s == span)
                && !self.span_radios[idx].is_active()
            {
                self.span_radios[idx].set_active(true);
            }
            self.chooser_note
                .set_visible(!setting_up || !folder.returning);
            self.chooser_note.set_text(if setting_up {
                copy::nothing_until_confirm()
            } else {
                copy::no_repeat()
            });
            self.backfill_cancel.set_visible(!setting_up);

            let matching_preview = folder.preview.as_ref().filter(|p| p.span == Some(span));
            match matching_preview {
                None => {
                    self.preview_status.set_text(copy::checking_folder());
                    self.preview_split.set_visible(false);
                    self.preview_mount.set_visible(false);
                    self.preview_est_heading.set_visible(false);
                    self.preview_est_values.set_visible(false);
                    self.preview_est_gloss.set_visible(false);
                    self.preview_scope.set_visible(false);
                    self.preview_retry.set_visible(false);
                    self.confirm_button.set_label(copy::checking_folder());
                    self.confirm_button.set_sensitive(false);
                }
                Some(p) if p.failed => {
                    self.preview_status.set_text(copy::preview_failed());
                    self.preview_split.set_visible(false);
                    self.preview_mount.set_visible(false);
                    self.preview_est_heading.set_visible(false);
                    self.preview_est_values.set_visible(false);
                    self.preview_est_gloss.set_visible(false);
                    self.preview_scope.set_visible(false);
                    self.preview_retry.set_visible(true);
                    self.confirm_button.set_sensitive(false);
                }
                Some(p) => {
                    self.preview_retry.set_visible(false);
                    self.preview_status.set_text(&preview_status_line(p));

                    if p.mount_content_items > 0 {
                        let size = format_bytes(p.mount_content_bytes);
                        let line = if folder.read_mount_contents {
                            copy::mount_preview_on(p.mount_content_items, &size)
                        } else {
                            copy::mount_preview_off(p.mount_content_items, &size)
                        };
                        self.preview_mount.set_text(&line);
                        self.preview_mount.set_visible(true);
                    } else {
                        self.preview_mount.set_visible(false);
                    }

                    if p.total_items == 0 {
                        self.preview_split.set_visible(false);
                        self.preview_est_heading.set_visible(false);
                        self.preview_est_values.set_visible(false);
                        self.preview_est_gloss.set_visible(false);
                    } else {
                        let split = match (p.content_items > 0, p.metadata_only_items > 0) {
                            (true, true) => Some(copy::preview_both(
                                p.content_items,
                                &format_bytes(p.content_bytes),
                                p.metadata_only_items,
                            )),
                            (true, false) => Some(copy::preview_content_only(
                                p.content_items,
                                &format_bytes(p.content_bytes),
                            )),
                            (false, true) => Some(copy::preview_meta_only(p.metadata_only_items)),
                            (false, false) => None,
                        };
                        if let Some(s) = split {
                            self.preview_split.set_text(&s);
                            self.preview_split.set_visible(true);
                        } else {
                            self.preview_split.set_visible(false);
                        }

                        if doc.offline {
                            self.preview_est_heading.set_visible(true);
                            self.preview_est_values.set_text(copy::est_offline());
                            self.preview_est_values.set_visible(true);
                            self.preview_est_gloss.set_visible(false);
                        } else if let Some(est) = &p.estimate {
                            self.preview_est_heading.set_visible(true);
                            self.preview_est_values.set_text(&copy::est_values(
                                est.segments,
                                est.days,
                                est.thoughts,
                            ));
                            self.preview_est_values.set_visible(true);
                            self.preview_est_gloss.set_visible(true);
                        } else {
                            self.preview_est_heading.set_visible(false);
                            self.preview_est_values.set_visible(false);
                            self.preview_est_gloss.set_visible(false);
                        }
                    }
                    self.preview_scope.set_visible(true);
                    self.confirm_button
                        .set_label(&copy::confirm_label(p.total_items, span == Span::Today));
                    self.confirm_button
                        .set_sensitive(folder.kinds.any_selected() && !self.busy.get());
                }
            }
            let preview_excluded: &[String] = matching_preview
                .filter(|p| !p.failed)
                .map(|p| p.excluded_packages.as_slice())
                .unwrap_or(folder.excluded_packages.as_slice());
            let show_preview_software = setting_up
                && (folder.include_software_packages
                    || !preview_excluded.is_empty()
                    || folder.software_packages_rechecking);
            self.preview_software.paint(
                show_preview_software,
                folder.returning,
                folder.include_software_packages,
                preview_excluded,
                software_expanded,
                false,
            );
        } else {
            self.preview_software.container.set_visible(false);
        }

        // Facts
        self.path_value.set_text(&folder.path);
        self.change_folder_button
            .set_visible(!show_pick && (self.confirmed.get() || !setting_up));
        if let Some(overlap) = &folder.overlap {
            self.overlap_fact_label
                .set_text(&copy::overlap_fact(overlap));
            self.overlap_fact_label.set_visible(true);
        } else {
            self.overlap_fact_label.set_visible(false);
        }
        self.detail_so_far_row
            .set_visible(folder.items_taken_in > 0);
        if folder.items_taken_in > 0 {
            self.detail_so_far
                .set_text(&shell_model::format_items(folder.items_taken_in));
        }
        let last = folder
            .last_taken_in_ms
            .and_then(|ms| shell_model::relative_unix_now(ms as f64 / 1000.0));
        self.detail_last_row.set_visible(last.is_some());
        self.detail_last
            .set_text(last.as_deref().unwrap_or_default());
        let checked = folder
            .last_checked_ms
            .and_then(|ms| shell_model::relative_unix_now(ms as f64 / 1000.0));
        self.detail_checked_row.set_visible(checked.is_some());
        self.detail_checked
            .set_text(checked.as_deref().unwrap_or_default());
        self.detail_waiting_row.set_visible(folder.waiting > 0);
        self.detail_waiting.set_text(&group(folder.waiting));
        self.detail_other_note.set_text(if folder.kinds.other {
            copy::f18()
        } else {
            copy::f18b()
        });

        // Remove folder inline confirm
        let confirming_remove = self.remove_confirm_open.get();
        self.remove_button.set_visible(!confirming_remove);
        self.remove_card.set_visible(confirming_remove);
        if confirming_remove {
            self.remove_heading
                .set_text(&copy::f23_heading(&folder.name));
            self.remove_body.set_text(&copy::f23_body(&folder.name));
        }

        self.painting.set(false);
    }
}

async fn check_path_dbus(path: &str) -> Option<PathCheckResult> {
    let client = crate::dbus_session::session_client().await.ok()?;
    let raw =
        crate::dbus_session::note_result(&client, client.folders_check_path(path).await).ok()?;
    serde_json::from_str(&raw).ok()
}

async fn send_action_dbus(req: &FolderActionRequest) -> Option<String> {
    let client = crate::dbus_session::session_client().await.ok()?;
    let payload = serde_json::to_string(req).ok()?;
    crate::dbus_session::note_result(&client, client.folders_action(&payload).await).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preview_counts_one_item_and_many() {
        for (total_items, words) in [(1, "1 item"), (2, "2 items")] {
            let undated = PreviewSummary {
                total_items,
                ..Default::default()
            };
            assert_eq!(preview_status_line(&undated), words);
            let dated = PreviewSummary {
                oldest_ms: Some(1_790_000_000_000),
                newest_ms: Some(1_795_000_000_000),
                ..undated
            };
            let line = preview_status_line(&dated);
            assert!(line.starts_with(&format!("{words} ")), "{line}");
        }
    }

    #[test]
    fn a_new_destination_is_required_for_setup_and_backfill_only() {
        use FolderActionRequest::*;
        for req in [
            BeginSetup {
                path: "/notes".into(),
                overlap: None,
            },
            Preview {
                id: "a".into(),
                span: Span::Today,
            },
            Confirm {
                id: "a".into(),
                span: Span::Today,
            },
            TurnOn { id: "a".into() },
            ScanOlderPhotoHistory { id: "a".into() },
        ] {
            assert!(!allowed(&req, false));
            assert!(allowed(&req, true));
        }
        for req in [
            Pause { id: "a".into() },
            Resume { id: "a".into() },
            TurnOff { id: "a".into() },
            Remove { id: "a".into() },
            Retry { id: "a".into() },
        ] {
            assert!(allowed(&req, false));
        }
    }

    #[test]
    fn remove_confirm_takes_the_selection_and_closes_the_detail() {
        let selected = RefCell::new(Some("folder-1".to_owned()));
        let remove_open = Cell::new(true);
        let mount_open = Cell::new(true);
        let backfill_open = Cell::new(true);

        let req = take_remove_request(&selected, &[&remove_open, &mount_open, &backfill_open]);

        assert!(matches!(req, Some(FolderActionRequest::Remove { ref id }) if id == "folder-1"));
        assert!(selected.try_borrow_mut().is_ok());
        assert!(selected.borrow().is_none());
        assert!(!remove_open.get() && !mount_open.get() && !backfill_open.get());
    }

    #[test]
    fn remove_confirm_with_nothing_selected_sends_nothing() {
        let selected = RefCell::new(None);
        let remove_open = Cell::new(true);

        assert!(take_remove_request(&selected, &[&remove_open]).is_none());
        assert!(remove_open.get());
    }

    #[test]
    fn photo_section_presentation_gates_and_routes_history_review_through_journal() {
        use solstone_folder_sync::photo_contract::{
            CollectionRangeEstimate, FolderPhotoUpgradeState, PhotoCollectionCounts,
            PhotoCollectionRef, PhotoCollectionStatus, RecognizedExportHint,
        };
        use std::collections::BTreeMap;

        let mut uncovered_estimates = BTreeMap::new();
        uncovered_estimates.insert(
            "30d".to_owned(),
            CollectionRangeEstimate {
                photos: 4,
                days: 2,
                segments: 2,
                thoughts: 3,
                delta_photos: 4,
                delta_days: 2,
                delta_segments: 2,
                delta_thoughts: 3,
                covered: false,
                earliest_date: None,
                left_out: 0,
                left_out_reasons: BTreeMap::new(),
            },
        );
        let base_status = |state: PhotoCollectionState, substate: &str| PhotoCollectionStatus {
            contract_version: 1,
            collection: PhotoCollectionRef::Folder {
                device_cid: "dev_linux_1".to_owned(),
                folder_id: "photos-1".to_owned(),
            },
            display_name: "Photos".to_owned(),
            state,
            substate: substate.to_owned(),
            interpretation: Some(FolderInterpretation::Mixed),
            keep_originals: false,
            selection_revision: None,
            attention: None,
            device_attention: Vec::new(),
            counts: PhotoCollectionCounts::default(),
            history_estimates: uncovered_estimates.clone(),
            upgrade_state: FolderPhotoUpgradeState::SharedPhotoPathActive,
            recognized_export: None,
        };

        let mut doc = FoldersDocument {
            v: 1,
            paired: true,
            journal_lists_folder_photos: None,
            ..FoldersDocument::default()
        };
        let mut folder = FolderSummary {
            id: "photos-1".into(),
            name: "Photos".into(),
            path: "/home/user/Photos".into(),
            label: "~/Photos".into(),
            mode: FolderMode::On,
            returning: true,
            kinds: FolderKinds::default(),
            facet: None,
            overlap: None,
            attention: None,
            preview: None,
            progress: None,
            waiting: 0,
            items_taken_in: 0,
            last_taken_in_ms: None,
            last_checked_ms: None,
            cant_read: 0,
            limited_mount: false,
            read_mount_contents: false,
            mount_waiting: 0,
            mount_waiting_bytes: 0,
            mount_hold: None,
            fallback_to_details: 0,
            journal_lists: Some(true),
            paused_by_computer: false,
            photo_path_opted_in: false,
            photo_interpretation: FolderInterpretation::Mixed,
            keep_originals: false,
            photo_history_opted_in: false,
            has_held_out_photo_history: false,
            older_photo_history_scanned: false,
            photo_status: None,
            include_software_packages: false,
            excluded_packages: Vec::new(),
            software_packages_rechecking: false,
        };

        // 1. Legacy journal (None / Some(false)) hides all folder-photo UI.
        assert!(!photo_section_presentation(&doc, &folder).show_section);
        doc.journal_lists_folder_photos = Some(false);
        assert!(!photo_section_presentation(&doc, &folder).show_section);

        // 2. Existing folder with capability on, opt-in off: opt-in switch + off note only.
        doc.journal_lists_folder_photos = Some(true);
        let off = photo_section_presentation(&doc, &folder);
        assert!(off.show_section);
        assert!(off.show_opt_in_switch);
        assert_eq!(off.opt_in_caption, Some(PhotoOptInCaption::Off));
        assert!(!off.show_controls);
        assert!(!off.show_scan_older_action);
        assert_eq!(off.journal_action, PhotoJournalAction::None);

        // 3. Existing opted-in folder with held-out older photos: shows future-only note,
        //    metadata-only scan-older action, and quiet open-in-journal detail link.
        folder.photo_path_opted_in = true;
        folder.has_held_out_photo_history = true;
        folder.photo_status = Some(base_status(PhotoCollectionState::On, "steady"));
        let held = photo_section_presentation(&doc, &folder);
        assert!(held.show_controls);
        assert_eq!(held.opt_in_caption, Some(PhotoOptInCaption::FutureOnly));
        assert!(held.show_scan_older_action);
        assert_eq!(held.primary_status, Some(PhotoPrimaryStatus::WaitingNew));
        assert_eq!(
            held.journal_action,
            PhotoJournalAction::OpenJournal {
                path: "/app/sources/folders/photos-1?device_cid=dev_linux_1".to_owned(),
            }
        );

        // 4. Scanning and scan_paused states hide scan-older action and report honest status.
        folder.has_held_out_photo_history = false;
        folder.photo_status = Some(base_status(PhotoCollectionState::SettingUp, "scanning"));
        let scanning = photo_section_presentation(&doc, &folder);
        assert!(!scanning.show_scan_older_action);
        assert_eq!(scanning.primary_status, Some(PhotoPrimaryStatus::Scanning));

        folder.photo_status = Some(base_status(PhotoCollectionState::SettingUp, "scan_paused"));
        let scan_paused = photo_section_presentation(&doc, &folder);
        assert_eq!(
            scan_paused.primary_status,
            Some(PhotoPrimaryStatus::ScanPaused)
        );

        // 5. Awaiting initial range choice routes prominently to H with &action=history.
        folder.photo_status = Some(base_status(PhotoCollectionState::SettingUp, "choose"));
        let choose = photo_section_presentation(&doc, &folder);
        assert_eq!(choose.primary_status, Some(PhotoPrimaryStatus::Choose));
        assert_eq!(
            choose.journal_action,
            PhotoJournalAction::ChooseInitial {
                path: "/app/sources/folders/photos-1?device_cid=dev_linux_1&action=history"
                    .to_owned(),
            }
        );
        assert!(choose.journal_action.is_prominent());

        // 6. Post-scan new folder (range="none", older_photo_history_scanned=false) vs
        //    post-scan-older (older_photo_history_scanned=true), and active counts precedence.
        folder.photo_status = Some(base_status(PhotoCollectionState::On, "steady"));
        folder.older_photo_history_scanned = false;
        let new_only = photo_section_presentation(&doc, &folder);
        assert_eq!(
            new_only.primary_status,
            Some(PhotoPrimaryStatus::NewOnlyOlder)
        );
        assert_eq!(
            new_only.journal_action,
            PhotoJournalAction::ChooseOlder {
                prominent: true,
                path: "/app/sources/folders/photos-1?device_cid=dev_linux_1&action=history"
                    .to_owned(),
            }
        );

        folder.older_photo_history_scanned = true;
        let scanned = photo_section_presentation(&doc, &folder);
        assert_eq!(
            scanned.primary_status,
            Some(PhotoPrimaryStatus::OlderScanned)
        );
        assert!(scanned.journal_action.is_prominent());

        let mut fresh_status = base_status(PhotoCollectionState::On, "steady");
        fresh_status.counts.selected = 1;
        fresh_status.counts.in_journal = 1;
        folder.photo_status = Some(fresh_status);
        let fresh = photo_section_presentation(&doc, &folder);
        assert_eq!(
            fresh.primary_status,
            Some(PhotoPrimaryStatus::Counts {
                in_journal: 1,
                selected: 1
            })
        );
        assert!(!fresh.journal_action.is_prominent());

        // 7. Conditional details and recognized export notice propagate cleanly.
        let mut detailed_status = base_status(PhotoCollectionState::On, "steady");
        detailed_status.counts.selected = 5;
        detailed_status.counts.in_journal = 3;
        detailed_status.counts.waiting_on_device = 2;
        detailed_status.counts.unavailable = 1;
        detailed_status.counts.selected_originals = 4;
        detailed_status.counts.undated = 6;
        detailed_status.recognized_export = Some(RecognizedExportHint {
            kind: "google_takeout".to_owned(),
            marker: "Takeout/Google Photos".to_owned(),
            note: String::new(),
        });
        folder.photo_history_opted_in = true;
        folder.photo_status = Some(detailed_status);
        let detailed = photo_section_presentation(&doc, &folder);
        assert_eq!(detailed.waiting_on_device, 2);
        assert_eq!(detailed.unavailable, 1);
        assert_eq!(detailed.selected_originals, 4);
        assert_eq!(detailed.undated, 6);
        assert_eq!(
            detailed.export_notice,
            Some(PhotoExportNotice::GoogleTakeout)
        );
        assert_eq!(
            detailed.journal_action,
            PhotoJournalAction::OpenJournal {
                path: "/app/sources/folders/photos-1?device_cid=dev_linux_1".to_owned(),
            }
        );

        // 8. Missing device_cid falls back safely to /app/sources/.
        let mut blank_cid = base_status(PhotoCollectionState::On, "steady");
        blank_cid.collection = PhotoCollectionRef::Folder {
            device_cid: "   ".to_owned(),
            folder_id: "photos-1".to_owned(),
        };
        folder.photo_status = Some(blank_cid);
        let fallback = photo_section_presentation(&doc, &folder);
        assert_eq!(fallback.journal_action.path(), Some("/app/sources/"));

        // 9. Brand-new folder setup hides opt-in switch and status, shows setup intro,
        //    controls, and ordinary-span activity-only note.
        folder.mode = FolderMode::SettingUp;
        folder.returning = false;
        folder.photo_path_opted_in = false;
        folder.photo_status = None;
        let setup = photo_section_presentation(&doc, &folder);
        assert!(setup.show_section);
        assert!(!setup.show_opt_in_switch);
        assert_eq!(setup.opt_in_caption, Some(PhotoOptInCaption::SetupIntro));
        assert!(setup.show_controls);
        assert!(setup.show_span_activity_only_note);
        assert!(!setup.show_scan_older_action);
        assert!(!setup.show_status);

        // 10. Hidden when photos kind is unchecked.
        folder.kinds.photos = false;
        assert!(!photo_section_presentation(&doc, &folder).show_section);
    }
}
