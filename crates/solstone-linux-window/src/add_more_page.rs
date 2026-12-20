// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Universal `+ add more` pane: searchable, actionability-sorted 4-section view
//! covering local Linux sources, journal syncs, app/file importers, and read-only
//! sources available on other paired devices.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use gtk::glib;
use gtk::prelude::*;
use solstone_i18n::{message, text};
use solstone_linux::config::OwnerSwitch;
use solstone_linux::shell_model::{self, StateWord, TileId};
use solstone_linux::sources_catalog::{
    CatalogSync, SourcesCatalog, SourcesCatalogDocument, SourcesCatalogStatus,
};

use crate::deck::{MarkKind, apply_mark_kind, glyph_widget_px, mark_widget, note_label};

const CHOOSE_FILES_KEYWORDS: &[&str] = &[
    "file", "files", "pdf", "audio", "image", "photo", "photos", "document", "export", "zip",
    "upload", "import", "drop",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddMoreCatalogStatus {
    ServiceChecking,
    ServiceUnavailable,
    Loading,
    Ok,
    Unpaired,
    Refused,
    Unsupported,
    Offline,
}

/// Project daemon reachability + pairing state + fetched catalog document into
/// the add-more pane's catalog status. Never reports `Unpaired` or blames the
/// journal while the local solstone app is checking, stopped, or unavailable.
#[must_use]
pub fn project_catalog_status(
    service_answering: bool,
    service_checking: bool,
    paired_confirmed: bool,
    doc: Option<&SourcesCatalogDocument>,
) -> AddMoreCatalogStatus {
    if !service_answering {
        return if service_checking {
            AddMoreCatalogStatus::ServiceChecking
        } else {
            AddMoreCatalogStatus::ServiceUnavailable
        };
    }
    if !paired_confirmed {
        return AddMoreCatalogStatus::Unpaired;
    }
    let Some(doc) = doc else {
        return AddMoreCatalogStatus::Loading;
    };
    match &doc.status {
        SourcesCatalogStatus::Ok { .. } => AddMoreCatalogStatus::Ok,
        SourcesCatalogStatus::Unpaired => AddMoreCatalogStatus::Unpaired,
        SourcesCatalogStatus::Refused => AddMoreCatalogStatus::Refused,
        SourcesCatalogStatus::Unsupported => AddMoreCatalogStatus::Unsupported,
        SourcesCatalogStatus::Offline => AddMoreCatalogStatus::Offline,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalSourceCandidate {
    pub id: TileId,
    pub name: String,
    pub word: StateWord,
    pub sub: Option<String>,
    pub active: bool,
    pub switch_on: Option<bool>,
    pub remote_heading: Option<String>,
    pub remote_sub: Option<String>,
    pub remote_labels: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddMoreLocalRow {
    pub id: TileId,
    pub name: String,
    pub description: String,
    pub word: StateWord,
    pub active: bool,
    pub switch_on: Option<bool>,
    pub needs_journal: bool,
    pub remote_heading: Option<String>,
    pub remote_sub: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddMoreImporterRow {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub scope_label: String,
    pub has_guide: bool,
    pub matched_family: Option<String>,
    pub href: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddMoreOtherDeviceRow {
    pub slug: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub scope_label: String,
    pub other_device_names: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddMoreInput {
    pub query: String,
    pub local_sources: Vec<LocalSourceCandidate>,
    pub catalog_status: AddMoreCatalogStatus,
    pub catalog: Option<SourcesCatalog>,
    pub self_cid: Option<String>,
    pub paired_confirmed: bool,
    pub service_answering: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddMoreModel {
    pub query: String,
    pub catalog_status: AddMoreCatalogStatus,
    pub paired_confirmed: bool,
    pub service_answering: bool,
    pub local_off: Vec<AddMoreLocalRow>,
    pub local_active: Vec<AddMoreLocalRow>,
    pub syncs: Vec<CatalogSync>,
    pub show_choose_files: bool,
    pub importers: Vec<AddMoreImporterRow>,
    pub show_browse_all: bool,
    pub browse_all_href: &'static str,
    pub other_devices: Vec<AddMoreOtherDeviceRow>,
    pub devices_unavailable: bool,
    pub has_any_match: bool,
}

#[must_use]
pub fn local_description(id: TileId) -> &'static str {
    match id {
        TileId::Screen => text!("linux.addmore.localscreendesc"),
        TileId::Audio => text!("linux.window.audioinputs"),
        TileId::Terminal => text!("linux.addmore.localterminaldesc"),
        TileId::Browsers => text!("linux.addmore.localbrowsersdesc"),
        TileId::Obsidian => text!("linux.addmore.localobsidiandesc"),
        TileId::Screenshots => text!("linux.addmore.localscreenshotsdesc"),
        TileId::Folders => text!("linux.addmore.localfoldersdesc"),
        TileId::ClaudeCode => text!("linux.addmore.localclaudecodedesc"),
        TileId::Codex => text!("linux.addmore.localcodexdesc"),
        TileId::Import => text!("linux.addmore.choosefilesdesc"),
    }
}

fn local_synonyms(id: TileId) -> &'static [&'static str] {
    match id {
        TileId::Screen => &["display", "apps", "windows", "activity"],
        TileId::Audio => &["audio", "microphone", "sound", "voice"],
        TileId::Terminal => &["shell", "cli", "tmux", "command line", "coding", "ssh"],
        TileId::Browsers => &[
            "chrome",
            "firefox",
            "edge",
            "brave",
            "web",
            "pages",
            "extension",
        ],
        TileId::Obsidian => &["vault", "markdown", "notes", "md", "wiki"],
        TileId::Screenshots => &["screen grabs", "images", "pictures", "snips"],
        TileId::Folders => &["files", "directory", "local folders", "documents", "drive"],
        TileId::ClaudeCode => &[
            "claude",
            "claude code",
            "coding",
            "agent",
            "sessions",
            "anthropic",
            "prompts",
        ],
        TileId::Codex => &["codex", "openai", "coding", "agent", "sessions", "prompts"],
        TileId::Import => CHOOSE_FILES_KEYWORDS,
    }
}

fn local_icon_token(id: TileId) -> &'static str {
    match id {
        TileId::Screen => "monitor",
        TileId::Audio => "mic",
        TileId::Terminal => "terminal",
        TileId::Browsers => "globe",
        TileId::Obsidian => "book-open",
        TileId::Screenshots => "image",
        TileId::Folders => "folder",
        TileId::ClaudeCode | TileId::Codex => "code",
        TileId::Import => "upload",
    }
}

/// Multi-token case-insensitive substring matcher across all candidate haystacks.
#[must_use]
pub fn matches_catalog_query(query: &str, haystacks: &[&str]) -> bool {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lowered: Vec<String> = haystacks
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase())
        .collect();
    trimmed
        .split_whitespace()
        .map(str::to_lowercase)
        .all(|token| lowered.iter().any(|hay| hay.contains(&token)))
}

#[must_use]
pub fn find_matched_family_member(query: &str, family: &[String]) -> Option<String> {
    let trimmed = query.trim();
    if trimmed.is_empty() || family.is_empty() {
        return None;
    }
    let tokens: Vec<String> = trimmed.split_whitespace().map(str::to_lowercase).collect();
    for member in family {
        let lower = member.to_lowercase();
        if tokens.iter().any(|tok| lower.contains(tok)) {
            return Some(member.clone());
        }
    }
    None
}

/// Pure derivation for all 4 sections of the Universal `+ add more` pane.
#[must_use]
pub fn derive_add_more_model(input: &AddMoreInput) -> AddMoreModel {
    let q = input.query.trim();
    let catalog = (input.catalog_status == AddMoreCatalogStatus::Ok)
        .then_some(input.catalog.as_ref())
        .flatten();

    // Section 1: on this computer (off/unconfigured first for 0-hop actionability).
    let mut local_off = Vec::new();
    let mut local_active = Vec::new();
    for src in &input.local_sources {
        let desc = local_description(src.id);
        let mut haystacks: Vec<&str> = vec![src.name.as_str(), desc];
        if let Some(sub) = src.sub.as_deref() {
            haystacks.push(sub);
        }
        if let Some(heading) = src.remote_heading.as_deref() {
            haystacks.push(heading);
        }
        if let Some(sub) = src.remote_sub.as_deref() {
            haystacks.push(sub);
        }
        haystacks.extend(local_synonyms(src.id).iter().copied());
        haystacks.extend(src.remote_labels.iter().map(String::as_str));
        if !matches_catalog_query(q, &haystacks) {
            continue;
        }
        let needs_journal = input.service_answering
            && !input.paired_confirmed
            && !src.active
            && matches!(src.id, TileId::Screenshots | TileId::Folders);
        let row = AddMoreLocalRow {
            id: src.id,
            name: src.name.clone(),
            description: if src.active {
                src.sub.clone().unwrap_or_else(|| desc.to_owned())
            } else {
                desc.to_owned()
            },
            word: src.word,
            active: src.active,
            switch_on: src.switch_on,
            needs_journal,
            remote_heading: src.remote_heading.clone(),
            remote_sub: src.remote_sub.clone(),
        };
        if src.active {
            local_active.push(row);
        } else {
            local_off.push(row);
        }
    }

    // Section 2: connect to your journal.
    let syncs: Vec<CatalogSync> = catalog
        .map(|cat| {
            cat.syncs
                .iter()
                .filter(|sync| {
                    let mut haystacks = vec![
                        sync.name.as_str(),
                        sync.description.as_str(),
                        sync.status_label.as_str(),
                        sync.slug.as_str(),
                    ];
                    haystacks.extend(sync.synonyms.iter().map(String::as_str));
                    matches_catalog_query(q, &haystacks)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();

    // Section 3: import from another app (file chooser needs the running local app).
    let choose_title = text!("linux.addmore.choosefiles");
    let choose_desc = text!("linux.addmore.choosefilesdesc");
    let mut choose_haystacks = vec![choose_title, choose_desc];
    choose_haystacks.extend(CHOOSE_FILES_KEYWORDS.iter().copied());
    let show_choose_files =
        input.service_answering && (q.is_empty() || matches_catalog_query(q, &choose_haystacks));

    let importers: Vec<AddMoreImporterRow> = catalog
        .map(|cat| {
            let filtered: Vec<_> = if !q.is_empty() {
                cat.importers
                    .iter()
                    .filter(|imp| {
                        let mut haystacks = vec![
                            imp.name.as_str(),
                            imp.description.as_str(),
                            imp.scope_label.as_str(),
                            imp.slug.as_str(),
                        ];
                        haystacks.extend(imp.categories.iter().map(String::as_str));
                        haystacks.extend(imp.synonyms.iter().map(String::as_str));
                        haystacks.extend(imp.family.iter().map(String::as_str));
                        matches_catalog_query(q, &haystacks)
                    })
                    .collect()
            } else {
                cat.importers
                    .iter()
                    .filter(|imp| imp.popular)
                    .take(6)
                    .collect()
            };
            filtered
                .into_iter()
                .map(|imp| AddMoreImporterRow {
                    slug: imp.slug.clone(),
                    name: imp.name.clone(),
                    description: imp.description.clone(),
                    icon: imp.icon.clone(),
                    scope_label: imp.scope_label.clone(),
                    has_guide: imp.has_guide,
                    matched_family: (!q.is_empty())
                        .then(|| find_matched_family_member(q, &imp.family))
                        .flatten(),
                    href: imp.href.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let show_browse_all = input.paired_confirmed
        && input.service_answering
        && !matches!(
            input.catalog_status,
            AddMoreCatalogStatus::Unpaired | AddMoreCatalogStatus::Refused
        );
    let browse_all_href = if input.catalog_status == AddMoreCatalogStatus::Unsupported {
        "/app/import/"
    } else {
        "/app/sources/#add"
    };

    // Section 4: available on your other devices (strictly excluding this computer's `self_cid`).
    // Fail closed when `self_cid` is `None`: never risk listing this computer as another device.
    let self_cid = input
        .self_cid
        .as_deref()
        .map(str::trim)
        .filter(|cid| !cid.is_empty());
    let mut non_self_labels: BTreeMap<&str, &str> = BTreeMap::new();
    if let (Some(cat), Some(mine)) = (catalog, self_cid) {
        for dev in &cat.devices {
            if dev.client_id.is_empty() || dev.client_id == mine {
                continue;
            }
            let label = dev.label.trim();
            if !label.is_empty() {
                non_self_labels.insert(dev.client_id.as_str(), label);
            }
        }
    }

    let mut other_devices = Vec::new();
    if let Some(cat) = catalog {
        for ds in &cat.device_sources {
            if ds
                .platforms
                .iter()
                .any(|platform| platform.eq_ignore_ascii_case("linux"))
                || matches!(
                    ds.slug.as_str(),
                    "screen"
                        | "audio"
                        | "terminal"
                        | "browsers"
                        | "obsidian"
                        | "screenshots"
                        | "folders"
                        | "claude_code"
                        | "codex"
                )
            {
                continue;
            }
            let mut other_names = Vec::new();
            if let Some(mine) = self_cid {
                let mut seen_names = BTreeSet::new();
                for cid in &ds.active_on {
                    if cid == mine {
                        continue;
                    }
                    if let Some(label) = non_self_labels.get(cid.as_str())
                        && seen_names.insert(*label)
                    {
                        other_names.push((*label).to_owned());
                    }
                }
            }
            let mut haystacks = vec![
                ds.name.as_str(),
                ds.description.as_str(),
                ds.scope_label.as_str(),
                ds.slug.as_str(),
            ];
            haystacks.extend(ds.synonyms.iter().map(String::as_str));
            haystacks.extend(other_names.iter().map(String::as_str));
            if !matches_catalog_query(q, &haystacks) {
                continue;
            }
            other_devices.push(AddMoreOtherDeviceRow {
                slug: ds.slug.clone(),
                name: ds.name.clone(),
                description: ds.description.clone(),
                icon: ds.icon.clone(),
                scope_label: ds.scope_label.clone(),
                other_device_names: other_names,
            });
        }
    }

    let has_any_match = !local_off.is_empty()
        || !local_active.is_empty()
        || !syncs.is_empty()
        || show_choose_files
        || !importers.is_empty()
        || !other_devices.is_empty();

    AddMoreModel {
        query: input.query.clone(),
        catalog_status: input.catalog_status,
        paired_confirmed: input.paired_confirmed,
        service_answering: input.service_answering,
        local_off,
        local_active,
        syncs,
        show_choose_files,
        importers,
        show_browse_all,
        browse_all_href,
        other_devices,
        devices_unavailable: catalog.is_some_and(|cat| cat.devices_unavailable),
        has_any_match,
    }
}

/// Map all 23 Lucide icon tokens emitted by `solstone-journal`'s catalog plus UI chrome
/// tokens to crisp 24x24 stroke SVG inner paths, with a safe fallback for any unknown token.
#[must_use]
pub fn catalog_icon_paths(token: &str) -> &'static str {
    match token.trim() {
        "mic" => {
            r#"<path d="M12 19v3" /><path d="M19 10v2a7 7 0 0 1-14 0v-2" /><rect x="9" y="2" width="6" height="13" rx="3" />"#
        }
        "monitor" => {
            r#"<rect width="20" height="14" x="2" y="3" rx="2" /><line x1="8" x2="16" y1="21" y2="21" /><line x1="12" x2="12" y1="17" y2="21" />"#
        }
        "code" => r#"<path d="M8 7l-5 5 5 5" /><path d="M16 7l5 5-5 5" /><path d="M14 4l-4 16" />"#,
        "map-pin" => {
            r#"<path d="M20 10c0 4.993-5.539 10.193-7.399 11.799a1 1 0 0 1-1.202 0C9.539 20.193 4 14.993 4 10a8 8 0 0 1 16 0" /><circle cx="12" cy="10" r="3" />"#
        }
        "calendar" => {
            r#"<path d="M8 2v4" /><path d="M16 2v4" /><rect width="18" height="18" x="3" y="4" rx="2" /><path d="M3 10h18" />"#
        }
        "camera" => {
            r#"<path d="M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z" /><circle cx="12" cy="13" r="3" />"#
        }
        "globe" => {
            r#"<circle cx="12" cy="12" r="10" /><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20" /><path d="M2 12h20" />"#
        }
        "watch" => {
            r#"<path d="M12 10v2.2l1.6 1" /><path d="m16.13 7.66-.81-4.05a2 2 0 0 0-2-1.61h-2.68a2 2 0 0 0-2 1.61l-.78 4.05" /><path d="m7.88 16.36.8 4a2 2 0 0 0 2 1.61h2.72a2 2 0 0 0 2-1.61l.81-4.05" /><circle cx="12" cy="12" r="6" />"#
        }
        "terminal" => r#"<path d="M12 19h8" /><path d="m4 17 6-6-6-6" />"#,
        "book-open" => {
            r#"<path d="M12 7v14" /><path d="M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z" />"#
        }
        "image" => {
            r#"<rect width="18" height="18" x="3" y="3" rx="2" ry="2" /><circle cx="9" cy="9" r="2" /><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21" />"#
        }
        "folder" => {
            r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" />"#
        }
        "mail" => {
            r#"<path d="m22 7-8.991 5.727a2 2 0 0 1-2.009 0L2 7" /><rect x="2" y="4" width="20" height="16" rx="2" />"#
        }
        "file-text" => {
            r#"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z" /><path d="M14 2v5a1 1 0 0 0 1 1h5" /><path d="M10 9H8" /><path d="M16 13H8" /><path d="M16 17H8" />"#
        }
        "message-square" => {
            r#"<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z" />"#
        }
        "message-circle" => {
            r#"<path d="M2.992 16.342a2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 1 0-4.777-4.719" />"#
        }
        "sparkles" => {
            r#"<path d="M11.017 2.814a1 1 0 0 1 1.966 0l1.051 5.558a2 2 0 0 0 1.594 1.594l5.558 1.051a1 1 0 0 1 0 1.966l-5.558 1.051a2 2 0 0 0-1.594 1.594l-1.051 5.558a1 1 0 0 1-1.966 0l-1.051-5.558a2 2 0 0 0-1.594-1.594l-5.558-1.051a1 1 0 0 1 0-1.966l5.558-1.051a2 2 0 0 0 1.594-1.594z" /><path d="M20 2v4" /><path d="M22 4h-4" /><circle cx="4" cy="20" r="2" />"#
        }
        "book" => {
            r#"<path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20" />"#
        }
        "archive" => {
            r#"<rect width="20" height="5" x="2" y="3" rx="1" /><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8" /><path d="M10 12h4" />"#
        }
        "activity" => {
            r#"<path d="M22 12h-2.48a2 2 0 0 0-1.93 1.46l-2.35 8.36a.25.25 0 0 1-.48 0L9.24 2.18a.25.25 0 0 0-.48 0l-2.35 8.36A2 2 0 0 1 4.49 12H2" />"#
        }
        "heart-pulse" => {
            r#"<path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5" /><path d="M3.22 13H9.5l.5-1 2 4.5 2-7 1.5 3.5h5.27" />"#
        }
        "rss" => {
            r#"<path d="M4 11a9 9 0 0 1 9 9" /><path d="M4 4a16 16 0 0 1 16 16" /><circle cx="5" cy="19" r="1" />"#
        }
        "zap" => {
            r#"<path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z" />"#
        }
        "external-link" => {
            r#"<path d="M15 3h6v6" /><path d="M10 14 21 3" /><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6" />"#
        }
        "upload" => {
            r#"<path d="M12 3v12" /><path d="m17 8-5-5-5 5" /><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />"#
        }
        "chevron-down" => r#"<path d="m6 9 6 6 6-6" />"#,
        "chevron-right" => r#"<path d="m9 18 6-6-6-6" />"#,
        // `"file"` and any unknown future catalog icon token resolve to a safe neutral document glyph.
        _ => {
            r#"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z" /><path d="M14 2v5a1 1 0 0 0 1 1h5" />"#
        }
    }
}

#[derive(Clone)]
pub struct AddMoreCallbacks {
    pub on_open_local: Rc<dyn Fn(TileId)>,
    pub on_toggle_local: Rc<dyn Fn(OwnerSwitch, bool, gtk::Switch)>,
    pub on_choose_files: Rc<dyn Fn()>,
    pub on_open_journal_path: Rc<dyn Fn(String)>,
    pub on_retry_catalog: Rc<dyn Fn()>,
    pub on_create_journal: Rc<dyn Fn()>,
    pub on_connect_journal: Rc<dyn Fn()>,
    pub on_open_journal_shelf: Rc<dyn Fn()>,
    pub on_close: Rc<dyn Fn()>,
}

#[derive(Clone)]
pub struct AddMorePage {
    pub root: gtk::Box,
    pub home: gtk::Button,
    pub search: gtk::SearchEntry,
    open_error: gtk::Label,
    results: gtk::Box,
    callbacks: Rc<RefCell<Option<AddMoreCallbacks>>>,
    last_input: Rc<RefCell<Option<AddMoreInput>>>,
    last_model: Rc<RefCell<Option<AddMoreModel>>>,
    painting_switches: Rc<Cell<bool>>,
}

impl AddMorePage {
    pub fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("sol-page");
        root.set_vexpand(true);
        root.set_visible(false);

        let home = gtk::Button::with_label(text!("linux.window.status.vaff1290e"));
        home.add_css_class("sol-back");
        home.set_has_frame(false);
        home.set_halign(gtk::Align::Start);
        root.append(&home);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let plus_glyph = glyph_widget_px(r#"<path d="M12 5v14M5 12h14"/>"#, 22);
        let title = gtk::Label::new(Some(text!("linux.window.addmore")));
        title.add_css_class("sol-name");
        title.add_css_class("sol-display");
        title.add_css_class("sol-ink");
        title.set_halign(gtk::Align::Start);
        title.set_hexpand(true);
        title.set_xalign(0.0);
        header.append(&plus_glyph);
        header.append(&title);
        root.append(&header);

        let search = gtk::SearchEntry::new();
        search.add_css_class("sol-addmore-search");
        search.set_placeholder_text(Some(text!("linux.addmore.searchplaceholder")));
        search.set_hexpand(true);
        search.set_tooltip_text(Some(text!("linux.addmore.searcharia")));
        root.append(&search);

        let open_error = note_label(None);
        open_error.remove_css_class("sol-faint");
        open_error.add_css_class("sol-attn");
        open_error.set_visible(false);
        root.append(&open_error);

        let results = gtk::Box::new(gtk::Orientation::Vertical, 10);
        results.set_margin_bottom(12);

        let scrolled = gtk::ScrolledWindow::new();
        scrolled.add_css_class("sol-page");
        scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scrolled.set_propagate_natural_height(false);
        scrolled.set_propagate_natural_width(false);
        scrolled.set_vexpand(true);
        scrolled.set_child(Some(&results));
        root.append(&scrolled);

        let page = Self {
            root,
            home,
            search,
            open_error,
            results,
            callbacks: Rc::default(),
            last_input: Rc::default(),
            last_model: Rc::default(),
            painting_switches: Rc::new(Cell::new(false)),
        };

        let page_changed = page.clone();
        page.search.connect_search_changed(move |entry| {
            page_changed.clear_open_error();
            let query = entry.text().to_string();
            let next_input = {
                let mut guard = page_changed.last_input.borrow_mut();
                if let Some(input) = guard.as_mut() {
                    input.query = query;
                    Some(input.clone())
                } else {
                    None
                }
            };
            if let Some(input) = next_input {
                page_changed.render_if_changed(&input);
            }
        });

        let page_stop = page.clone();
        page.search.connect_stop_search(move |entry| {
            if !entry.text().is_empty() {
                entry.set_text("");
            } else if let Some(callbacks) = page_stop.callbacks.borrow().as_ref() {
                (callbacks.on_close)();
            }
        });

        page
    }

    pub fn set_callbacks(&self, callbacks: AddMoreCallbacks) {
        *self.callbacks.borrow_mut() = Some(callbacks);
    }

    pub fn query(&self) -> String {
        self.search.text().to_string()
    }

    pub fn set_query(&self, text: &str) {
        if self.search.text().as_str() != text {
            self.search.set_text(text);
        }
    }

    pub fn set_switch_silent(&self, switch: &gtk::Switch, active: bool) {
        self.painting_switches.set(true);
        if switch.is_active() != active {
            switch.set_active(active);
        }
        self.painting_switches.set(false);
    }

    pub fn focus_search(&self) {
        let search = self.search.clone();
        glib::idle_add_local_once(move || {
            if search.is_mapped() {
                search.grab_focus();
            }
        });
    }

    pub fn show_open_error(&self) {
        self.open_error.set_text(text!("linux.addmore.openfailed"));
        self.open_error.set_visible(true);
    }

    pub fn clear_open_error(&self) {
        self.open_error.set_text("");
        self.open_error.set_visible(false);
    }

    pub fn update(&self, mut input: AddMoreInput) {
        input.query = self.query();
        *self.last_input.borrow_mut() = Some(input.clone());
        self.render_if_changed(&input);
    }

    fn render_if_changed(&self, input: &AddMoreInput) {
        let model = derive_add_more_model(input);
        if self.last_model.borrow().as_ref() == Some(&model) {
            return;
        }
        *self.last_model.borrow_mut() = Some(model.clone());
        self.rebuild(&model);
    }

    fn rebuild(&self, model: &AddMoreModel) {
        while let Some(child) = self.results.first_child() {
            self.results.remove(&child);
        }

        let searching = !model.query.trim().is_empty();
        if searching && !model.has_any_match {
            let empty = note_label(Some(&message!(
                "linux.addmore.empty",
                "query" => model.query.trim()
            )));
            empty.set_margin_top(8);
            self.results.append(&empty);
            if model.show_browse_all {
                self.results
                    .append(&self.build_browse_all_row(model.browse_all_href));
            }
            return;
        }

        // Section 1: on this computer.
        if !model.local_off.is_empty() || !model.local_active.is_empty() {
            self.results
                .append(&section_heading(text!("linux.addmore.sectionlocal")));
            for row in &model.local_off {
                self.results.append(&self.build_local_row(row));
            }
            if !model.local_active.is_empty() {
                let sub = gtk::Label::new(Some(text!("linux.addmore.sectionlocalactive")));
                sub.add_css_class("sol-section");
                sub.add_css_class("sol-faint");
                sub.set_halign(gtk::Align::Start);
                sub.set_xalign(0.0);
                sub.set_margin_top(6);
                self.results.append(&sub);
                for row in &model.local_active {
                    self.results.append(&self.build_local_row(row));
                }
            }
        }

        // Degraded / non-Ok catalog notice for Sections 2-4 (Section 1 & Choose Files stay instant).
        if model.catalog_status != AddMoreCatalogStatus::Ok && !searching {
            self.results.append(&self.build_catalog_fallback(model));
        }

        // Section 2: connect to your journal.
        if !model.syncs.is_empty() {
            self.results
                .append(&section_heading(text!("linux.addmore.sectionsyncs")));
            for sync in &model.syncs {
                self.results.append(&self.build_sync_row(sync));
            }
        }

        // Section 3: import from another app.
        let show_imports_section = model.show_choose_files
            || !model.importers.is_empty()
            || (!searching && model.show_browse_all);
        if show_imports_section {
            self.results
                .append(&section_heading(text!("linux.addmore.sectionimports")));
            if model.show_choose_files {
                self.results.append(&self.build_choose_files_row());
            }
            for imp in &model.importers {
                self.results.append(&self.build_importer_row(imp));
            }
            if model.show_browse_all && (!searching || !model.importers.is_empty()) {
                self.results
                    .append(&self.build_browse_all_row(model.browse_all_href));
            }
        }

        // Section 4: available on your other devices (strictly read-only, zero fake toggles).
        if !model.other_devices.is_empty() || (model.devices_unavailable && !searching) {
            self.results
                .append(&section_heading(text!("linux.addmore.sectionotherdevices")));
            if model.devices_unavailable {
                let note = note_label(Some(text!("linux.addmore.devicesunavailable")));
                note.add_css_class("sol-quiet");
                self.results.append(&note);
            }
            for ds in &model.other_devices {
                self.results.append(&self.build_other_device_row(ds));
            }
        }
    }

    fn build_local_row(&self, row: &AddMoreLocalRow) -> gtk::Widget {
        let container = gtk::Box::builder()
            .orientation(gtk::Orientation::Horizontal)
            .spacing(10)
            .accessible_role(gtk::AccessibleRole::Button)
            .focusable(true)
            .build();
        container.add_css_class("sol-addmore-row");
        container.set_hexpand(true);

        let glyph = glyph_widget_px(catalog_icon_paths(local_icon_token(row.id)), 20);
        glyph.set_valign(gtk::Align::Start);
        glyph.set_margin_top(2);
        container.append(&glyph);

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);

        let name = gtk::Label::new(Some(&row.name));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-import-name");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        name.set_wrap(true);
        text_col.append(&name);

        let desc = gtk::Label::new(Some(&row.description));
        desc.add_css_class("sol-faint");
        desc.add_css_class("sol-quiet");
        desc.set_halign(gtk::Align::Start);
        desc.set_xalign(0.0);
        desc.set_wrap(true);
        text_col.append(&desc);

        if let Some(heading) = &row.remote_heading {
            let remote_line = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let marker = mark_widget();
            apply_mark_kind(&marker, MarkKind::OtherDevice);
            marker.set_valign(gtk::Align::Start);
            marker.set_margin_top(3);
            let label_text = match &row.remote_sub {
                Some(sub) => format!("{heading}\u{a0}\u{b7} {sub}"),
                None => heading.clone(),
            };
            let remote_label = gtk::Label::new(Some(&label_text));
            remote_label.add_css_class("sol-faint");
            remote_label.add_css_class("sol-quiet");
            remote_label.set_halign(gtk::Align::Start);
            remote_label.set_xalign(0.0);
            remote_label.set_wrap(true);
            remote_line.append(&marker);
            remote_line.append(&remote_label);
            text_col.append(&remote_line);
        }

        container.append(&text_col);

        if let Some(on) = row.switch_on {
            let switch = gtk::Switch::new();
            switch.add_css_class("sol-switch");
            switch.set_valign(gtk::Align::Center);
            self.painting_switches.set(true);
            switch.set_active(on);
            self.painting_switches.set(false);
            let eat = gtk::GestureClick::new();
            eat.connect_pressed(|gesture, _, _, _| {
                gesture.set_state(gtk::EventSequenceState::Claimed);
            });
            switch.add_controller(eat);
            let which = match row.id {
                TileId::Screen => Some(OwnerSwitch::Screen),
                TileId::Audio => Some(OwnerSwitch::Audio),
                TileId::Terminal => Some(OwnerSwitch::Terminal),
                _ => None,
            };
            if let Some(which) = which {
                let callbacks = Rc::clone(&self.callbacks);
                let painting = Rc::clone(&self.painting_switches);
                switch.connect_state_set(move |switch, next| {
                    if painting.get() || !switch.is_sensitive() {
                        return glib::Propagation::Proceed;
                    }
                    if let Some(cb) = callbacks.borrow().as_ref() {
                        (cb.on_toggle_local)(which, next, switch.clone());
                    }
                    glib::Propagation::Proceed
                });
            }
            container.append(&switch);
        } else if row.active {
            let state_badge = gtk::Label::new(Some(shell_model::state_label(row.word)));
            state_badge.add_css_class("sol-addmore-badge");
            if row.word == StateWord::NeedsAttention {
                state_badge.add_css_class("sol-addmore-badge-attn");
            }
            state_badge.set_valign(gtk::Align::Center);
            container.append(&state_badge);
            let chevron = gtk::Label::new(Some("›"));
            chevron.add_css_class("sol-faint");
            chevron.set_valign(gtk::Align::Center);
            container.append(&chevron);
        } else if row.needs_journal {
            let badge = gtk::Label::new(Some(text!("linux.addmore.needsjournal")));
            badge.add_css_class("sol-addmore-badge");
            badge.add_css_class("sol-faint");
            badge.set_valign(gtk::Align::Center);
            container.append(&badge);
        } else {
            let setup = gtk::Label::new(Some(text!("linux.addmore.setup")));
            setup.add_css_class("sol-addmore-badge");
            setup.set_valign(gtk::Align::Center);
            container.append(&setup);
        }

        let id = row.id;
        let callbacks_click = Rc::clone(&self.callbacks);
        let click = gtk::GestureClick::new();
        click.connect_released(move |_, _, _, _| {
            if let Some(cb) = callbacks_click.borrow().as_ref() {
                (cb.on_open_local)(id);
            }
        });
        container.add_controller(click);

        let callbacks_key = Rc::clone(&self.callbacks);
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(move |_, key, _, _| {
            if matches!(
                key,
                gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter | gtk::gdk::Key::space
            ) {
                if let Some(cb) = callbacks_key.borrow().as_ref() {
                    (cb.on_open_local)(id);
                }
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
        container.add_controller(keys);

        container.upcast()
    }

    fn build_sync_row(&self, sync: &CatalogSync) -> gtk::Widget {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        content.set_hexpand(true);
        let glyph = glyph_widget_px(catalog_icon_paths(&sync.icon), 20);
        glyph.set_valign(gtk::Align::Start);
        glyph.set_margin_top(2);
        content.append(&glyph);

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let name = gtk::Label::new(Some(&sync.name));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-import-name");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        name.set_wrap(true);
        text_col.append(&name);

        if !sync.description.is_empty() {
            let desc = gtk::Label::new(Some(&sync.description));
            desc.add_css_class("sol-faint");
            desc.add_css_class("sol-quiet");
            desc.set_halign(gtk::Align::Start);
            desc.set_xalign(0.0);
            desc.set_wrap(true);
            text_col.append(&desc);
        }
        content.append(&text_col);

        if !sync.status_label.is_empty() {
            let badge = gtk::Label::new(Some(&sync.status_label));
            badge.add_css_class("sol-addmore-badge");
            if sync.status == "attention" {
                badge.add_css_class("sol-addmore-badge-attn");
            } else if sync.status == "connected" {
                badge.add_css_class("sol-addmore-badge-good");
            }
            badge.set_valign(gtk::Align::Center);
            content.append(&badge);
        }

        let jump = glyph_widget_px(catalog_icon_paths("external-link"), 14);
        jump.set_opacity(0.60);
        jump.set_valign(gtk::Align::Center);
        content.append(&jump);

        let button = gtk::Button::new();
        button.add_css_class("sol-addmore-btn");
        button.set_has_frame(false);
        button.set_halign(gtk::Align::Fill);
        button.set_child(Some(&content));
        let href = sync.href.clone();
        let page = self.clone();
        button.connect_clicked(move |_| page.trigger_journal_path(&href));
        button.upcast()
    }

    fn build_choose_files_row(&self) -> gtk::Widget {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        content.set_hexpand(true);
        let glyph = glyph_widget_px(catalog_icon_paths("upload"), 20);
        glyph.set_valign(gtk::Align::Start);
        glyph.set_margin_top(2);
        content.append(&glyph);

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let name = gtk::Label::new(Some(text!("linux.addmore.choosefiles")));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-import-name");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        name.set_wrap(true);
        let desc = gtk::Label::new(Some(text!("linux.addmore.choosefilesdesc")));
        desc.add_css_class("sol-faint");
        desc.add_css_class("sol-quiet");
        desc.set_halign(gtk::Align::Start);
        desc.set_xalign(0.0);
        desc.set_wrap(true);
        text_col.append(&name);
        text_col.append(&desc);
        content.append(&text_col);

        let chevron = gtk::Label::new(Some("›"));
        chevron.add_css_class("sol-faint");
        chevron.set_valign(gtk::Align::Center);
        content.append(&chevron);

        let button = gtk::Button::new();
        button.add_css_class("sol-addmore-btn");
        button.set_has_frame(false);
        button.set_halign(gtk::Align::Fill);
        button.set_child(Some(&content));
        let callbacks = Rc::clone(&self.callbacks);
        button.connect_clicked(move |_| {
            if let Some(cb) = callbacks.borrow().as_ref() {
                (cb.on_choose_files)();
            }
        });
        button.upcast()
    }

    fn build_importer_row(&self, imp: &AddMoreImporterRow) -> gtk::Widget {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        content.set_hexpand(true);
        let glyph = glyph_widget_px(catalog_icon_paths(&imp.icon), 20);
        glyph.set_valign(gtk::Align::Start);
        glyph.set_margin_top(2);
        content.append(&glyph);

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let name = gtk::Label::new(Some(&imp.name));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-import-name");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        name.set_wrap(true);
        text_col.append(&name);

        if !imp.description.is_empty() {
            let desc = gtk::Label::new(Some(&imp.description));
            desc.add_css_class("sol-faint");
            desc.add_css_class("sol-quiet");
            desc.set_halign(gtk::Align::Start);
            desc.set_xalign(0.0);
            desc.set_wrap(true);
            text_col.append(&desc);
        }

        let hint_text = if let Some(member) = &imp.matched_family {
            Some(message!("linux.addmore.includesfamily", "member" => member))
        } else if !imp.scope_label.is_empty() {
            Some(imp.scope_label.clone())
        } else {
            None
        };
        if let Some(hint) = hint_text {
            let label = gtk::Label::new(Some(&hint));
            label.add_css_class("sol-faint");
            label.add_css_class("sol-more-sub");
            label.set_halign(gtk::Align::Start);
            label.set_xalign(0.0);
            label.set_wrap(true);
            text_col.append(&label);
        }
        content.append(&text_col);

        if imp.has_guide {
            let badge = gtk::Label::new(Some(text!("linux.addmore.guide")));
            badge.add_css_class("sol-addmore-badge");
            badge.set_valign(gtk::Align::Center);
            content.append(&badge);
        }

        let jump = glyph_widget_px(catalog_icon_paths("external-link"), 14);
        jump.set_opacity(0.60);
        jump.set_valign(gtk::Align::Center);
        content.append(&jump);

        let button = gtk::Button::new();
        button.add_css_class("sol-addmore-btn");
        button.set_has_frame(false);
        button.set_halign(gtk::Align::Fill);
        button.set_child(Some(&content));
        let href = imp.href.clone();
        let page = self.clone();
        button.connect_clicked(move |_| page.trigger_journal_path(&href));
        button.upcast()
    }

    fn build_browse_all_row(&self, href: &'static str) -> gtk::Widget {
        let content = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        content.set_hexpand(true);
        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let name = gtk::Label::new(Some(text!("linux.addmore.browseall")));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-import-name");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        name.set_wrap(true);
        let desc = gtk::Label::new(Some(text!("linux.addmore.browsealldesc")));
        desc.add_css_class("sol-faint");
        desc.add_css_class("sol-quiet");
        desc.set_halign(gtk::Align::Start);
        desc.set_xalign(0.0);
        desc.set_wrap(true);
        text_col.append(&name);
        text_col.append(&desc);
        content.append(&text_col);

        let jump = glyph_widget_px(catalog_icon_paths("external-link"), 14);
        jump.set_opacity(0.60);
        jump.set_valign(gtk::Align::Center);
        content.append(&jump);

        let button = gtk::Button::new();
        button.add_css_class("sol-addmore-btn");
        button.set_has_frame(false);
        button.set_halign(gtk::Align::Fill);
        button.set_child(Some(&content));
        let page = self.clone();
        button.connect_clicked(move |_| page.trigger_journal_path(href));
        button.upcast()
    }

    fn build_other_device_row(&self, ds: &AddMoreOtherDeviceRow) -> gtk::Widget {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.add_css_class("sol-addmore-readonly");
        row.set_hexpand(true);
        row.set_can_focus(false);

        let glyph = glyph_widget_px(catalog_icon_paths(&ds.icon), 20);
        glyph.set_valign(gtk::Align::Start);
        glyph.set_margin_top(2);
        glyph.set_opacity(0.70);
        row.append(&glyph);

        let text_col = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_col.set_hexpand(true);
        let name = gtk::Label::new(Some(&ds.name));
        name.add_css_class("sol-ink");
        name.add_css_class("sol-import-name");
        name.set_halign(gtk::Align::Start);
        name.set_xalign(0.0);
        name.set_wrap(true);
        text_col.append(&name);

        if !ds.description.is_empty() {
            let desc = gtk::Label::new(Some(&ds.description));
            desc.add_css_class("sol-faint");
            desc.add_css_class("sol-quiet");
            desc.set_halign(gtk::Align::Start);
            desc.set_xalign(0.0);
            desc.set_wrap(true);
            text_col.append(&desc);
        }

        if !ds.other_device_names.is_empty() {
            let devices = ds.other_device_names.join(", ");
            let used = gtk::Label::new(Some(&message!(
                "linux.addmore.usedon",
                "devices" => devices
            )));
            used.add_css_class("sol-ink");
            used.add_css_class("sol-more-sub");
            used.set_halign(gtk::Align::Start);
            used.set_xalign(0.0);
            used.set_wrap(true);
            text_col.append(&used);
        }

        if !ds.scope_label.is_empty() {
            let scope = gtk::Label::new(Some(&ds.scope_label));
            scope.add_css_class("sol-faint");
            scope.add_css_class("sol-more-sub");
            scope.set_halign(gtk::Align::Start);
            scope.set_xalign(0.0);
            scope.set_wrap(true);
            text_col.append(&scope);
        }

        row.append(&text_col);
        row.upcast()
    }

    fn build_catalog_fallback(&self, model: &AddMoreModel) -> gtk::Widget {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        card.add_css_class("sol-addmore-fallback");
        card.set_margin_top(6);

        let message = match model.catalog_status {
            AddMoreCatalogStatus::ServiceChecking => text!("linux.addmore.checkingstatusnote"),
            AddMoreCatalogStatus::ServiceUnavailable => text!("linux.addmore.servicedownnote"),
            AddMoreCatalogStatus::Loading => text!("linux.addmore.loadingnote"),
            AddMoreCatalogStatus::Unpaired => text!("linux.addmore.unpairednote"),
            AddMoreCatalogStatus::Refused => text!("linux.addmore.refusednote"),
            AddMoreCatalogStatus::Unsupported => text!("linux.addmore.unsupportednote"),
            AddMoreCatalogStatus::Offline => text!("linux.addmore.offlinenote"),
            AddMoreCatalogStatus::Ok => "",
        };
        if !message.is_empty() {
            let note = note_label(Some(message));
            note.add_css_class("sol-quiet");
            card.append(&note);
        }

        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let mut has_action = false;
        match model.catalog_status {
            AddMoreCatalogStatus::Unpaired => {
                actions.set_orientation(gtk::Orientation::Vertical);
                actions.set_halign(gtk::Align::Start);
                let create_btn = gtk::Button::with_label(text!("linux.welcome.create"));
                create_btn.add_css_class("sol-action");
                create_btn.add_css_class("sol-primary");
                create_btn.set_halign(gtk::Align::Start);
                let callbacks_create = Rc::clone(&self.callbacks);
                create_btn.connect_clicked(move |_| {
                    if let Some(cb) = callbacks_create.borrow().as_ref() {
                        (cb.on_create_journal)();
                    }
                });
                let connect_btn = gtk::Button::with_label(text!("linux.welcome.connect"));
                connect_btn.add_css_class("sol-action");
                connect_btn.set_halign(gtk::Align::Start);
                let callbacks_connect = Rc::clone(&self.callbacks);
                connect_btn.connect_clicked(move |_| {
                    if let Some(cb) = callbacks_connect.borrow().as_ref() {
                        (cb.on_connect_journal)();
                    }
                });
                actions.append(&create_btn);
                actions.append(&connect_btn);
                has_action = true;
            }
            AddMoreCatalogStatus::Refused => {
                let btn = gtk::Button::with_label(text!("linux.copy.pairagain"));
                btn.add_css_class("sol-action");
                let callbacks = Rc::clone(&self.callbacks);
                btn.connect_clicked(move |_| {
                    if let Some(cb) = callbacks.borrow().as_ref() {
                        (cb.on_open_journal_shelf)();
                    }
                });
                actions.append(&btn);
                has_action = true;
            }
            AddMoreCatalogStatus::Offline => {
                if model.service_answering && model.paired_confirmed {
                    let retry = gtk::Button::with_label(text!("linux.copy.tryagain"));
                    retry.add_css_class("sol-action");
                    let callbacks = Rc::clone(&self.callbacks);
                    retry.connect_clicked(move |_| {
                        if let Some(cb) = callbacks.borrow().as_ref() {
                            (cb.on_retry_catalog)();
                        }
                    });
                    actions.append(&retry);
                    has_action = true;
                }
            }
            AddMoreCatalogStatus::ServiceChecking
            | AddMoreCatalogStatus::ServiceUnavailable
            | AddMoreCatalogStatus::Unsupported
            | AddMoreCatalogStatus::Loading
            | AddMoreCatalogStatus::Ok => {}
        }
        if has_action {
            card.append(&actions);
        }

        if model.service_answering
            && model.paired_confirmed
            && matches!(
                model.catalog_status,
                AddMoreCatalogStatus::Offline | AddMoreCatalogStatus::Unsupported
            )
        {
            let links = gtk::Box::new(gtk::Orientation::Vertical, 6);
            for (label_text, path) in [
                (text!("linux.addmore.opensources"), "/app/sources/"),
                (text!("linux.addmore.openimports"), "/app/import/"),
            ] {
                let btn = gtk::Button::with_label(label_text);
                btn.add_css_class("sol-back");
                btn.set_has_frame(false);
                btn.set_halign(gtk::Align::Start);
                let page = self.clone();
                btn.connect_clicked(move |_| page.trigger_journal_path(path));
                links.append(&btn);
            }
            card.append(&links);
        }

        card.upcast()
    }

    fn trigger_journal_path(&self, path: &str) {
        self.clear_open_error();
        if !solstone_linux::window_control::valid_sources_or_import_path(path) {
            self.show_open_error();
            return;
        }
        if let Some(cb) = self.callbacks.borrow().as_ref() {
            (cb.on_open_journal_path)(path.to_owned());
        }
    }
}

fn section_heading(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.add_css_class("sol-section");
    label.add_css_class("sol-faint");
    label.add_css_class("sol-rule");
    label.set_halign(gtk::Align::Fill);
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstone_linux::sources_catalog::{
        CatalogDevice, CatalogDeviceSource, CatalogImporter, CatalogSync, SourcesCatalog,
    };

    fn sample_catalog() -> SourcesCatalog {
        SourcesCatalog {
            version: 1,
            syncs: vec![CatalogSync {
                slug: "email".into(),
                name: "email".into(),
                description: "Messages from connected accounts".into(),
                icon: "mail".into(),
                status: "attention".into(),
                status_label: "needs reconnect".into(),
                href: "/app/sources/email".into(),
                synonyms: vec!["gmail".into(), "imap".into()],
            }],
            importers: vec![
                CatalogImporter {
                    slug: "old_blogs".into(),
                    name: "old blogs".into(),
                    description: "Blog posts and archives".into(),
                    icon: "rss".into(),
                    scope_label: "blog export".into(),
                    categories: vec!["blogs".into()],
                    synonyms: vec!["blog".into()],
                    family: vec!["WordPress".into(), "Blogger".into(), "Tumblr".into()],
                    popular: true,
                    heavy_desktop: false,
                    has_guide: true,
                    accept: Some(".xml,.zip".into()),
                    href: "/app/import/#guide/old_blogs".into(),
                },
                CatalogImporter {
                    slug: "day_one".into(),
                    name: "Day One".into(),
                    description: "Journal entries".into(),
                    icon: "book-open".into(),
                    scope_label: "journal export".into(),
                    categories: vec!["journals".into()],
                    synonyms: vec!["diary".into()],
                    family: Vec::new(),
                    popular: false,
                    heavy_desktop: false,
                    has_guide: false,
                    accept: Some(".zip".into()),
                    href: "/app/import/#guide/day_one".into(),
                },
            ],
            devices: vec![
                CatalogDevice {
                    client_id: "sha256:self".into(),
                    label: "This Linux Laptop".into(),
                    platform: "linux".into(),
                    kind: "computer".into(),
                    ..Default::default()
                },
                CatalogDevice {
                    client_id: "sha256:iphone".into(),
                    label: "My iPhone".into(),
                    platform: "ios".into(),
                    kind: "iphone".into(),
                    ..Default::default()
                },
                CatalogDevice {
                    client_id: "sha256:blank".into(),
                    label: "   ".into(),
                    platform: "android".into(),
                    kind: "phone".into(),
                    ..Default::default()
                },
            ],
            devices_unavailable: false,
            device_sources: vec![
                CatalogDeviceSource {
                    slug: "terminal".into(),
                    name: "terminal".into(),
                    description: "Shell sessions".into(),
                    icon: "terminal".into(),
                    platforms: vec!["macos".into(), "linux".into()],
                    scope_label: "mac and linux".into(),
                    synonyms: vec!["tmux".into()],
                    active_on: vec!["sha256:self".into()],
                },
                CatalogDeviceSource {
                    slug: "location".into(),
                    name: "location".into(),
                    description: "Places you visit".into(),
                    icon: "map-pin".into(),
                    platforms: vec!["ios".into(), "ipados".into(), "android".into()],
                    scope_label: "the solstone app on iphone, ipad, and android".into(),
                    synonyms: vec!["gps".into(), "places".into()],
                    active_on: vec![
                        "sha256:self".into(),
                        "sha256:iphone".into(),
                        "sha256:blank".into(),
                        "sha256:missing".into(),
                    ],
                },
            ],
            ..Default::default()
        }
    }

    fn sample_local() -> Vec<LocalSourceCandidate> {
        vec![
            LocalSourceCandidate {
                id: TileId::Screen,
                name: "screen".into(),
                word: StateWord::On,
                sub: Some("with audio and activity".into()),
                active: true,
                switch_on: Some(true),
                remote_heading: None,
                remote_sub: None,
                remote_labels: Vec::new(),
            },
            LocalSourceCandidate {
                id: TileId::Obsidian,
                name: "Obsidian".into(),
                word: StateWord::Off,
                sub: None,
                active: false,
                switch_on: None,
                remote_heading: Some("from another device".into()),
                remote_sub: Some("Work Mac · on".into()),
                remote_labels: vec!["Work Mac".into()],
            },
        ]
    }

    #[test]
    fn derives_four_sections_excludes_linux_and_self_cid_and_fails_closed_when_self_cid_none() {
        let base = AddMoreInput {
            query: String::new(),
            local_sources: sample_local(),
            catalog_status: AddMoreCatalogStatus::Ok,
            catalog: Some(sample_catalog()),
            self_cid: Some("sha256:self".into()),
            paired_confirmed: true,
            service_answering: true,
        };
        let model = derive_add_more_model(&base);
        // Off local sources come before already-active local sources.
        assert_eq!(model.local_off.len(), 1);
        assert_eq!(model.local_off[0].id, TileId::Obsidian);
        assert_eq!(model.local_active.len(), 1);
        assert_eq!(model.local_active[0].id, TileId::Screen);
        // Empty query shows popular importers only, preserving has_guide.
        assert_eq!(model.importers.len(), 1);
        assert_eq!(model.importers[0].slug, "old_blogs");
        assert!(model.importers[0].has_guide);
        // Section 4 excludes linux sources (terminal), excludes self_cid, skips blank/missing labels.
        assert_eq!(model.other_devices.len(), 1);
        assert_eq!(model.other_devices[0].slug, "location");
        assert_eq!(model.other_devices[0].other_device_names, vec!["My iPhone"]);
        assert_eq!(model.browse_all_href, "/app/sources/#add");

        // Structural fingerprint equality on identical repeated refresh inputs.
        assert_eq!(model, derive_add_more_model(&base));

        // Fail-closed when self_cid is None: never attributes any device name.
        let no_cid = derive_add_more_model(&AddMoreInput {
            self_cid: None,
            ..base.clone()
        });
        assert_eq!(no_cid.other_devices.len(), 1);
        assert!(no_cid.other_devices[0].other_device_names.is_empty());
    }

    #[test]
    fn search_matches_family_synonyms_and_gates_guide_badge() {
        let base = AddMoreInput {
            query: "wordpress".into(),
            local_sources: sample_local(),
            catalog_status: AddMoreCatalogStatus::Ok,
            catalog: Some(sample_catalog()),
            self_cid: Some("sha256:self".into()),
            paired_confirmed: true,
            service_answering: true,
        };
        let wp = derive_add_more_model(&base);
        assert_eq!(wp.importers.len(), 1);
        assert_eq!(wp.importers[0].slug, "old_blogs");
        assert_eq!(wp.importers[0].matched_family.as_deref(), Some("WordPress"));
        assert!(wp.importers[0].has_guide);

        // Non-popular importer appears when matched by synonym, with has_guide = false.
        let diary = derive_add_more_model(&AddMoreInput {
            query: "diary".into(),
            ..base.clone()
        });
        assert_eq!(diary.importers.len(), 1);
        assert_eq!(diary.importers[0].slug, "day_one");
        assert!(!diary.importers[0].has_guide);

        // Unsupported journal falls back browse_all_href to /app/import/.
        let older = derive_add_more_model(&AddMoreInput {
            query: String::new(),
            catalog_status: AddMoreCatalogStatus::Unsupported,
            catalog: None,
            ..base
        });
        assert!(older.show_browse_all);
        assert_eq!(older.browse_all_href, "/app/import/");
    }

    #[test]
    fn catalog_status_projection_and_icon_table_handle_degraded_states() {
        assert_eq!(
            project_catalog_status(false, true, false, None),
            AddMoreCatalogStatus::ServiceChecking
        );
        assert_eq!(
            project_catalog_status(false, false, false, None),
            AddMoreCatalogStatus::ServiceUnavailable
        );
        assert_eq!(
            project_catalog_status(true, false, false, None),
            AddMoreCatalogStatus::Unpaired
        );
        assert_eq!(
            project_catalog_status(true, false, true, None),
            AddMoreCatalogStatus::Loading
        );
        let offline_doc = SourcesCatalogDocument::new(SourcesCatalogStatus::Offline, None);
        assert_eq!(
            project_catalog_status(true, false, true, Some(&offline_doc)),
            AddMoreCatalogStatus::Offline
        );
        let down_model = derive_add_more_model(&AddMoreInput {
            query: String::new(),
            local_sources: Vec::new(),
            catalog_status: AddMoreCatalogStatus::ServiceUnavailable,
            catalog: None,
            self_cid: None,
            paired_confirmed: false,
            service_answering: false,
        });
        assert!(!down_model.show_choose_files);
        assert!(!down_model.show_browse_all);

        let local_gate_rows = vec![
            LocalSourceCandidate {
                id: TileId::Screenshots,
                name: "screenshots".into(),
                word: StateWord::ReadyToSetUp,
                sub: None,
                active: false,
                switch_on: None,
                remote_heading: None,
                remote_sub: None,
                remote_labels: Vec::new(),
            },
            LocalSourceCandidate {
                id: TileId::Folders,
                name: "folders".into(),
                word: StateWord::ReadyToSetUp,
                sub: None,
                active: false,
                switch_on: None,
                remote_heading: None,
                remote_sub: None,
                remote_labels: Vec::new(),
            },
            LocalSourceCandidate {
                id: TileId::Obsidian,
                name: "Obsidian".into(),
                word: StateWord::Off,
                sub: None,
                active: false,
                switch_on: None,
                remote_heading: None,
                remote_sub: None,
                remote_labels: Vec::new(),
            },
        ];
        // Answering + unpaired -> Screenshots and Folders badge "needs a journal"; Obsidian does not.
        let unpaired = derive_add_more_model(&AddMoreInput {
            query: String::new(),
            local_sources: local_gate_rows.clone(),
            catalog_status: AddMoreCatalogStatus::Unpaired,
            catalog: None,
            self_cid: None,
            paired_confirmed: false,
            service_answering: true,
        });
        assert!(
            unpaired
                .local_off
                .iter()
                .find(|r| r.id == TileId::Screenshots)
                .unwrap()
                .needs_journal
        );
        assert!(
            unpaired
                .local_off
                .iter()
                .find(|r| r.id == TileId::Folders)
                .unwrap()
                .needs_journal
        );
        assert!(
            !unpaired
                .local_off
                .iter()
                .find(|r| r.id == TileId::Obsidian)
                .unwrap()
                .needs_journal
        );

        // Checking / stopped (service_answering == false) must NEVER show "needs a journal".
        let checking = derive_add_more_model(&AddMoreInput {
            query: String::new(),
            local_sources: local_gate_rows.clone(),
            catalog_status: AddMoreCatalogStatus::ServiceChecking,
            catalog: None,
            self_cid: None,
            paired_confirmed: false,
            service_answering: false,
        });
        assert!(checking.local_off.iter().all(|r| !r.needs_journal));

        // Paired machine never shows "needs a journal".
        let paired = derive_add_more_model(&AddMoreInput {
            query: String::new(),
            local_sources: local_gate_rows,
            catalog_status: AddMoreCatalogStatus::Ok,
            catalog: Some(sample_catalog()),
            self_cid: Some("sha256:self".into()),
            paired_confirmed: true,
            service_answering: true,
        });
        assert!(paired.local_off.iter().all(|r| !r.needs_journal));

        let shipped_tokens = [
            "mic",
            "monitor",
            "map-pin",
            "calendar",
            "camera",
            "globe",
            "watch",
            "terminal",
            "book-open",
            "image",
            "folder",
            "mail",
            "file-text",
            "message-square",
            "message-circle",
            "sparkles",
            "book",
            "archive",
            "file",
            "activity",
            "heart-pulse",
            "rss",
            "zap",
        ];
        for token in shipped_tokens {
            assert!(!catalog_icon_paths(token).is_empty(), "token={token}");
        }
        assert_eq!(
            catalog_icon_paths("unknown-future-icon"),
            catalog_icon_paths("file")
        );
    }

    #[test]
    fn section_four_excludes_undetected_local_coding_agents_and_hidden_terminal() {
        let catalog = SourcesCatalog {
            version: 1,
            devices: vec![CatalogDevice {
                client_id: "mac-1".into(),
                label: "Work Mac".into(),
                platform: "macos".into(),
                kind: "desktop".into(),
                ..Default::default()
            }],
            devices_unavailable: false,
            device_sources: vec![
                CatalogDeviceSource {
                    slug: "terminal".into(),
                    name: "terminal".into(),
                    description: "tmux".into(),
                    icon: "terminal".into(),
                    platforms: vec!["macos".into()],
                    scope_label: "macOS".into(),
                    synonyms: vec![],
                    active_on: vec!["mac-1".into()],
                },
                CatalogDeviceSource {
                    slug: "claude_code".into(),
                    name: "Claude Code".into(),
                    description: "sessions".into(),
                    icon: "code".into(),
                    platforms: vec!["macos".into()],
                    scope_label: "Desktop".into(),
                    synonyms: vec![],
                    active_on: vec!["mac-1".into()],
                },
                CatalogDeviceSource {
                    slug: "codex".into(),
                    name: "Codex".into(),
                    description: "sessions".into(),
                    icon: "code".into(),
                    platforms: vec!["macos".into()],
                    scope_label: "Desktop".into(),
                    synonyms: vec![],
                    active_on: vec!["mac-1".into()],
                },
                CatalogDeviceSource {
                    slug: "location".into(),
                    name: "location".into(),
                    description: "places".into(),
                    icon: "map-pin".into(),
                    platforms: vec!["ios".into()],
                    scope_label: "iOS".into(),
                    synonyms: vec![],
                    active_on: vec!["mac-1".into()],
                },
            ],
            ..Default::default()
        };
        let model = derive_add_more_model(&AddMoreInput {
            query: String::new(),
            local_sources: Vec::new(),
            catalog_status: AddMoreCatalogStatus::Ok,
            catalog: Some(catalog),
            self_cid: Some("linux-1".into()),
            paired_confirmed: true,
            service_answering: true,
        });
        let slugs: Vec<&str> = model
            .other_devices
            .iter()
            .map(|row| row.slug.as_str())
            .collect();
        assert_eq!(slugs, vec!["location"]);
        assert!(!catalog_icon_paths("code").is_empty());
    }
}
