// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Dev/test-only GTK4 widget tree & pure presentation-model dumper (`en-XA`).
//! Compiled only under the non-default `pseudo-locale` feature.

use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;
use serde_json::{Value as Json, json};
use solstone_linux::sources_catalog::{
    CatalogDevice, CatalogDeviceSource, CatalogImporter, CatalogSync, SourcesCatalog,
    SourcesCatalogDocument, SourcesCatalogStatus,
};
use solstone_linux::window_control::{
    ControlModel, MarkColorDocument, MarkIconDocument, MarkRenderDocument,
};
use solstone_linux::{obsidian, shell_model::TileId};

use crate::add_more_page::{self, AddMoreCatalogStatus, AddMoreInput, LocalSourceCandidate};
use crate::controller::{HeldInviteFeedback, HeldInviteRequestKind};
use crate::copy_map::{
    self, map_held_invite, map_journal_health, map_obsidian, map_obsidian_refusal, map_pairing,
    map_settings_state, unknown_journal_rows,
};
use crate::takeout_photos::{self, TakeoutPhotosStrings};
use crate::welcome;

fn sample_mark() -> MarkRenderDocument {
    let icon = |name: &str, rot| MarkIconDocument {
        name: name.into(),
        svg: "<path d=\"M2 2h20\"/>".into(),
        color: MarkColorDocument {
            name: "amber".into(),
            hex: "#f59e0b".into(),
        },
        rot,
    };
    MarkRenderDocument {
        icon1: icon("sun", 0),
        icon2: icon("circle", 45),
        words: ["FixtureMarkA".into(), "FixtureMarkB".into()],
    }
}

pub fn dump_models() -> i32 {
    let locale = solstone_i18n::locale();
    if locale != solstone_i18n::pseudo::PSEUDO_LOCALE {
        eprintln!(
            "error: expected pseudo-locale {}, got {locale}",
            solstone_i18n::pseudo::PSEUDO_LOCALE
        );
        return 2;
    }

    let mut copy_map_strings: Vec<String> = Vec::new();
    let push_opt = |out: &mut Vec<String>, s: Option<&str>| {
        if let Some(s) = s
            && !s.is_empty()
        {
            out.push(s.to_owned());
        }
    };

    for health in [
        "connected",
        "waiting",
        "syncing",
        "offline",
        "transport-unavailable",
        "unsafe-link-state",
        "re-pair-required",
        "token-persistence-failed",
        "pairing-required",
        "update-required",
        "journal-mark-held",
    ] {
        let mut model = ControlModel::unknown();
        model.durable = if health == "journal-mark-held" {
            "held"
        } else if health == "pairing-required" {
            "unpaired"
        } else {
            "confirmed"
        }
        .into();
        model.owner = "running".into();
        model.health = health.into();
        let keys = map_journal_health(&model);
        push_opt(&mut copy_map_strings, keys.status.map(|k| k.as_str()));
        push_opt(&mut copy_map_strings, keys.detail.map(|k| k.as_str()));
        push_opt(&mut copy_map_strings, keys.action_open.map(|k| k.as_str()));
    }
    for fault in [
        "owner-start-failed",
        "commit-failed",
        "outcome-unknown",
        "stale-answer",
        "insecure-relay",
        "unverifiable",
    ] {
        let mut model = ControlModel::unknown();
        model.durable = if fault == "owner-start-failed" {
            "confirmed"
        } else {
            "unpaired"
        }
        .into();
        let keys = map_pairing(&model, Some(fault));
        push_opt(&mut copy_map_strings, keys.title.map(|k| k.as_str()));
        push_opt(&mut copy_map_strings, keys.detail.map(|k| k.as_str()));
        push_opt(&mut copy_map_strings, keys.check_status.map(|k| k.as_str()));
    }
    let mut held_model = ControlModel::unknown();
    held_model.durable = "confirmed".into();
    for held in ["needs-update", "not-ready", "unreachable"] {
        held_model.held_social_join = Some(held.into());
        for fb in [
            None,
            Some(HeldInviteFeedback::StillNeedsUpdate),
            Some(HeldInviteFeedback::StillNotReady),
        ] {
            let k = map_held_invite(
                &held_model,
                fb,
                Some(HeldInviteRequestKind::Retry),
                false,
                true,
            );
            push_opt(&mut copy_map_strings, k.title.map(|v| v.as_str()));
            push_opt(&mut copy_map_strings, k.body.map(|v| v.as_str()));
            push_opt(&mut copy_map_strings, k.feedback.map(|v| v.as_str()));
            copy_map_strings.push(k.retry_label.as_str().to_owned());
            copy_map_strings.push(k.discard_label.as_str().to_owned());
        }
    }
    let saved_settings = ControlModel::unknown().settings;
    let s_keys = map_settings_state(true, &saved_settings, None, true, true, false, false);
    push_opt(
        &mut copy_map_strings,
        s_keys.saved_banner.map(|k| k.as_str()),
    );
    push_opt(
        &mut copy_map_strings,
        s_keys.restart_needed.map(|k| k.as_str()),
    );
    push_opt(
        &mut copy_map_strings,
        s_keys.save_action.map(|k| k.as_str()),
    );
    let mut uj_model = ControlModel::unknown();
    uj_model.durable = "confirmed".into();
    uj_model.unknown_journals = vec![
        solstone_linux::window_control::UnknownJournalDocument {
            address: Some("192.0.2.10:5015".into()),
            mark: Some(sample_mark()),
        },
        solstone_linux::window_control::UnknownJournalDocument {
            address: None,
            mark: None,
        },
    ];
    for row in unknown_journal_rows(&uj_model) {
        copy_map_strings.push(row.row);
        copy_map_strings.push(row.body);
        copy_map_strings.push(row.caption.as_str().to_owned());
    }
    for state in [
        obsidian::State::On,
        obsidian::State::Paused,
        obsidian::State::WaitingForJournalUpdate,
        obsidian::State::NeedsAttention,
        obsidian::State::Checking,
    ] {
        let lines = map_obsidian(&obsidian::Status {
            state,
            vault: Some("FixtureVault".into()),
            warning: None,
            last_checked_ms: None,
            waiting: 0,
            sealed_waiting: 0,
            first_sync: None,
            not_on_device: 0,
            too_large: 0,
            attention: Some(solstone_vault::Attention::VaultUnreadable),
        });
        push_opt(&mut copy_map_strings, lines.state);
        push_opt(&mut copy_map_strings, lines.detail);
    }
    copy_map_strings.push(map_obsidian_refusal(obsidian::Refusal::NotAVault).to_owned());
    copy_map_strings.push(map_obsidian_refusal(obsidian::Refusal::UnusableName).to_owned());
    push_opt(
        &mut copy_map_strings,
        copy_map::mark_heading(&uj_model).map(|k| k.as_str()),
    );
    push_opt(
        &mut copy_map_strings,
        copy_map::mark_heading_after_connect(&uj_model).map(|k| k.as_str()),
    );

    // Takeout photos cards across availability & run phases.
    let tp_strings = TakeoutPhotosStrings::live();
    let mut takeout_strings = Vec::new();
    let tp_fixtures = [
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"idle"}}"#,
        r#"{"service_available":false,"availability":"service_unavailable","phase":{"kind":"idle"}}"#,
        r#"{"service_available":true,"availability":"unpaired","phase":{"kind":"idle"}}"#,
        r#"{"service_available":true,"availability":"mark_unconfirmed","phase":{"kind":"idle"}}"#,
        r#"{"service_available":true,"availability":"feature_disabled","phase":{"kind":"idle"}}"#,
        r#"{"service_available":true,"availability":"journal_unsupported","phase":{"kind":"idle"}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"hashing","done":1,"total":1}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"hashing","done":2,"total":5}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"selection","ready_to_review":true}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"transferring","sent":1,"total":4,"paused":false}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"journal_offline","auto_resumes_when_online":true}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"source_missing","can_resume_in_place":false,"can_relocate":true}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"interrupted","stage_before_interrupt":"transferring","reason":"journal_error","error_message":"FixtureErr","can_resume_in_place":true}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"cancelled","stage_before_cancel":"transferring","received_count":2}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"completed","scanned_total":12,"received_count":4,"matched_on_receipt":4,"suppressed_at_receipt":0,"left_out_at_receipt":0}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"corrupt_archive","can_retry":false}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":true,"reason":"limit","can_retry":false}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"folder","has_tgz":false,"reason":"no_photos","can_retry":false}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"other","error_message":"FixtureErr","can_retry":true}}"#,
    ];
    for raw in tp_fixtures {
        let doc = solstone_linux::takeout_photos_model::parse_state(raw);
        let card = takeout_photos::project_idle_card(&doc, &tp_strings)
            .or_else(|| takeout_photos::project_active_card(&doc, &tp_strings, false));
        if let Some(card) = card {
            takeout_strings.push(card.heading);
            takeout_strings.extend(card.lines);
            for btn in card.buttons {
                takeout_strings.push(btn.label);
                if let Some(a11y) = btn.a11y_label {
                    takeout_strings.push(a11y);
                }
            }
        }
    }

    // Add More model checks.
    let mut add_more_strings = Vec::new();
    let sample_catalog = SourcesCatalog {
        version: 1,
        syncs: vec![CatalogSync {
            slug: "fixture_sync".into(),
            name: "FixtureSync".into(),
            description: "FixtureDesc".into(),
            icon: "mail".into(),
            status: "connected".into(),
            status_label: "FixtureStatus".into(),
            href: "/app/sources/fixture_sync".into(),
            synonyms: vec![],
        }],
        importers: vec![CatalogImporter {
            slug: "fixture_importer".into(),
            name: "FixtureImporter".into(),
            description: "FixtureImpDesc".into(),
            icon: "rss".into(),
            scope_label: "FixtureScope".into(),
            categories: vec![],
            synonyms: vec![],
            family: vec!["FixtureFamily".into()],
            popular: true,
            heavy_desktop: false,
            has_guide: true,
            accept: None,
            href: "/app/import/#guide/fixture_importer".into(),
        }],
        devices: vec![CatalogDevice {
            client_id: "mac-1".into(),
            label: "FixtureDevice".into(),
            platform: "macos".into(),
            kind: "desktop".into(),
            ..Default::default()
        }],
        devices_unavailable: false,
        device_sources: vec![CatalogDeviceSource {
            slug: "fixture_dev_src".into(),
            name: "FixtureDevSrc".into(),
            description: "FixtureDevDesc".into(),
            icon: "map-pin".into(),
            platforms: vec!["ios".into()],
            scope_label: "iOS".into(),
            synonyms: vec![],
            active_on: vec!["mac-1".into()],
        }],
        ..Default::default()
    };
    let _ = SourcesCatalogDocument::new(
        SourcesCatalogStatus::Ok {
            catalog: sample_catalog.clone(),
        },
        None,
    );
    for status in [
        AddMoreCatalogStatus::Ok,
        AddMoreCatalogStatus::ServiceChecking,
        AddMoreCatalogStatus::ServiceUnavailable,
        AddMoreCatalogStatus::Loading,
        AddMoreCatalogStatus::Unpaired,
        AddMoreCatalogStatus::Refused,
        AddMoreCatalogStatus::Unsupported,
        AddMoreCatalogStatus::Offline,
    ] {
        let model = add_more_page::derive_add_more_model(&AddMoreInput {
            query: String::new(),
            local_sources: vec![LocalSourceCandidate {
                id: TileId::Screen,
                name: solstone_linux::shell_model::tile_name(TileId::Screen).to_owned(),
                word: solstone_linux::shell_model::StateWord::On,
                sub: None,
                active: true,
                switch_on: Some(true),
                remote_heading: None,
                remote_sub: None,
                remote_labels: vec![],
            }],
            catalog_status: status,
            catalog: (status == AddMoreCatalogStatus::Ok).then(|| sample_catalog.clone()),
            self_cid: Some("linux-1".into()),
            paired_confirmed: status != AddMoreCatalogStatus::Unpaired,
            service_answering: status != AddMoreCatalogStatus::ServiceChecking
                && status != AddMoreCatalogStatus::ServiceUnavailable,
        });
        for row in model.local_active.into_iter().chain(model.local_off) {
            add_more_strings.push(row.name);
            add_more_strings.push(row.description);
        }
    }

    // Welcome waiting variants.
    let welcome_strings = vec![
        welcome::Waiting::Count(0).label(),
        welcome::Waiting::Count(1).label(),
        welcome::Waiting::Count(3).label(),
        welcome::Waiting::Uncounted.label(),
        welcome::Waiting::ImportsOnly(1).label(),
        welcome::Waiting::ImportsOnly(3).label(),
        welcome::Waiting::Unknown.label(),
    ];

    let output = json!({
        "meta": { "locale": locale },
        "surfaces": {
            "copy_map": copy_map_strings,
            "takeout_photos": takeout_strings,
            "add_more_model": add_more_strings,
            "welcome_waiting": welcome_strings,
        },
    });
    println!(
        "{}",
        serde_json::to_string(&output).expect("serialize JSON")
    );
    0
}

pub fn dump_active() -> bool {
    std::env::var("SOLSTONE_WIDGET_DUMP")
        .ok()
        .is_some_and(|p| !p.is_empty())
}

fn inside_stock_gtk_chrome(widget: &gtk::Widget) -> bool {
    let mut cur = widget.parent();
    while let Some(parent) = cur {
        let name = parent.type_().name();
        if matches!(name, "GtkSearchEntry" | "GtkDropDown" | "GtkComboBoxText") {
            return true;
        }
        cur = parent.parent();
    }
    false
}

fn snapshot_window_png(win: &gtk::Window, dest: &str) -> bool {
    let width = win.width();
    let height = win.height();
    if !win.is_mapped() || width < 2 || height < 2 {
        return false;
    }
    let Some(renderer) = win.native().and_then(|native| native.renderer()) else {
        return false;
    };
    let paintable = gtk::WidgetPaintable::new(Some(win));
    let snapshot = gtk::Snapshot::new();
    paintable.snapshot(&snapshot, f64::from(width), f64::from(height));
    let Some(node) = snapshot.to_node() else {
        return false;
    };
    renderer
        .render_texture(&node, None)
        .save_to_png(dest)
        .is_ok()
}

fn walk_widget(widget: &gtk::Widget, out: &mut Vec<Json>) {
    if inside_stock_gtk_chrome(widget) {
        let mut child = widget.first_child();
        while let Some(c) = child {
            walk_widget(&c, out);
            child = c.next_sibling();
        }
        return;
    }
    let visible = widget.is_visible();
    let kind = widget.type_().name().to_owned();
    let tooltip = widget.tooltip_text().map(|s| s.to_string());
    #[allow(deprecated)]
    let (text, placeholder, items) = if let Some(lbl) = widget.downcast_ref::<gtk::Label>() {
        (Some(lbl.text().to_string()), None, Vec::new())
    } else if let Some(btn) = widget.downcast_ref::<gtk::Button>() {
        (btn.label().map(|s| s.to_string()), None, Vec::new())
    } else if let Some(entry) = widget.downcast_ref::<gtk::Entry>() {
        (
            Some(entry.text().to_string()),
            entry.placeholder_text().map(|s| s.to_string()),
            Vec::new(),
        )
    } else if let Some(search) = widget.downcast_ref::<gtk::SearchEntry>() {
        (
            Some(search.text().to_string()),
            search.placeholder_text().map(|s| s.to_string()),
            Vec::new(),
        )
    } else if let Some(chk) = widget.downcast_ref::<gtk::CheckButton>() {
        (chk.label().map(|s| s.to_string()), None, Vec::new())
    } else if let Some(tv) = widget.downcast_ref::<gtk::TextView>() {
        let buf = tv.buffer();
        let body = buf
            .text(&buf.start_iter(), &buf.end_iter(), false)
            .to_string();
        (Some(body), None, Vec::new())
    } else if let Some(dd) = widget.downcast_ref::<gtk::DropDown>() {
        let selected = dd
            .selected_item()
            .and_downcast::<gtk::StringObject>()
            .map(|s| s.string().to_string());
        let mut opts = Vec::new();
        if let Some(model) = dd.model() {
            for idx in 0..model.n_items() {
                if let Some(item) = model.item(idx).and_downcast::<gtk::StringObject>() {
                    let s = item.string().to_string();
                    if !s.is_empty() {
                        opts.push(s);
                    }
                }
            }
        }
        (selected, None, opts)
    } else if let Some(combo) = widget.downcast_ref::<gtk::ComboBoxText>() {
        let active = combo.active_text().map(|s| s.to_string());
        let mut opts = Vec::new();
        if let Some(model) = combo.model()
            && let Some(mut iter) = model.iter_first()
        {
            loop {
                if let Ok(val) = model.get_value(&iter, 0).get::<String>()
                    && !val.is_empty()
                {
                    opts.push(val);
                }
                if !model.iter_next(&mut iter) {
                    break;
                }
            }
        }
        (active, None, opts)
    } else {
        (None, None, Vec::new())
    };
    let has_text = text.as_deref().is_some_and(|t| !t.is_empty());
    let has_placeholder = placeholder.as_deref().is_some_and(|t| !t.is_empty());
    let has_tooltip = tooltip.as_deref().is_some_and(|t| !t.is_empty());
    let has_items = !items.is_empty();
    if has_text || has_placeholder || has_tooltip || has_items {
        let alloc = widget.allocation();
        let classes: Vec<String> = widget
            .css_classes()
            .into_iter()
            .map(|c| c.to_string())
            .collect();
        out.push(json!({
            "kind": kind,
            "visible": visible,
            "mapped": widget.is_mapped(),
            "text": text,
            "placeholder": placeholder,
            "tooltip": tooltip,
            "items": items,
            "w": alloc.width(),
            "h": alloc.height(),
            "css": classes,
        }));
    }
    let mut child = widget.first_child();
    while let Some(c) = child {
        walk_widget(&c, out);
        child = c.next_sibling();
    }
}

pub fn schedule_dump(window: &gtk::ApplicationWindow) {
    let Ok(path) = std::env::var("SOLSTONE_WIDGET_DUMP") else {
        return;
    };
    if path.is_empty() {
        return;
    }
    let wait_ms = std::env::var("SOLSTONE_FRAME_AFTER_MS")
        .ok()
        .and_then(|raw| raw.parse::<u64>().ok())
        .filter(|ms| (1..=60_000).contains(ms))
        .unwrap_or(2_000);
    let quit = std::env::var("SOLSTONE_PSEUDO_QUIT").as_deref() == Ok("1");
    let page = std::env::var("SOLSTONE_PSEUDO_PAGE").unwrap_or_default();
    let window = window.clone();
    // Wait slightly past any frame-capture release so PNG and widget dump reflect the same state.
    let delay = Duration::from_millis(wait_ms.saturating_add(250));
    glib::timeout_add_local_once(delay, move || {
        let mut windows_json = Vec::new();
        let all_windows: Vec<gtk::Window> = gtk::Window::list_toplevels()
            .into_iter()
            .filter_map(|w| w.downcast::<gtk::Window>().ok())
            .collect();
        if page == "glow_guide"
            && let Ok(png_path) = std::env::var("SOLSTONE_FRAME_PNG")
            && !png_path.is_empty()
        {
            match all_windows
                .iter()
                .find(|win| *win != window.upcast_ref::<gtk::Window>() && win.is_visible())
            {
                Some(dialog) => {
                    if !snapshot_window_png(dialog, &png_path) {
                        eprintln!(
                            "widget-dump: glow_guide dialog snapshot failed ({}x{}, mapped={})",
                            dialog.width(),
                            dialog.height(),
                            dialog.is_mapped()
                        );
                        std::process::exit(1);
                    }
                }
                None => {
                    eprintln!("widget-dump: glow_guide dialog window not visible");
                    std::process::exit(1);
                }
            }
        }
        for win in all_windows {
            let mut items = Vec::new();
            walk_widget(win.upcast_ref(), &mut items);
            windows_json.push(json!({
                "title": win.title().map(|s| s.to_string()),
                "visible": win.is_visible(),
                "w": win.width(),
                "h": win.height(),
                "widgets": items,
            }));
        }
        let payload = json!({
            "locale": solstone_i18n::locale(),
            "page": page,
            "windows": windows_json,
        });
        if let Err(err) = std::fs::write(
            &path,
            serde_json::to_string_pretty(&payload).expect("serialize widget dump"),
        ) {
            eprintln!("widget-dump write failed: {err}");
            std::process::exit(1);
        }
        if quit {
            if let Some(app) = window.application() {
                app.quit();
            } else {
                window.close();
            }
        }
    });
}
