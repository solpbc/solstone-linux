// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Deterministic file sorting, partial-download / junk filtering, symlink
//! confinement, and folder overlap detection.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::types::{DeliveryMode, FileKind, FolderKinds, OverlapTarget, SupportedList};

const PARTIAL_SUFFIXES: [&str; 6] = [
    ".crdownload",
    ".part",
    ".download",
    ".opdownload",
    ".filepart",
    ".tmp",
];

const JUNK_NAMES: [&str; 4] = ["thumbs.db", "desktop.ini", "ehthumbs.db", ".ds_store"];

/// Whether a filename looks like an in-progress download or temporary save
/// that must wait until finished.
#[must_use]
pub fn is_partial_download(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    PARTIAL_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
}

/// Whether a directory entry is a hidden dot entry, OS metadata junk, or an
/// office temporary lock file that is always skipped.
#[must_use]
pub fn is_junk_entry(file_name: &str) -> bool {
    if file_name.starts_with('.') || file_name.starts_with("~$") || file_name.ends_with('~') {
        return true;
    }
    let lower = file_name.to_ascii_lowercase();
    JUNK_NAMES.contains(&lower.as_str())
}

/// Whether a symlink resolves inside `canonical_root`. Broken symlinks or
/// targets escaping the chosen folder return `false`.
#[must_use]
pub fn symlink_stays_inside(canonical_root: &Path, entry_path: &Path) -> bool {
    let Ok(target) = std::fs::canonicalize(entry_path) else {
        return false;
    };
    target.starts_with(canonical_root)
}

/// Whether a `.md` or `.txt` file crosses triage's document threshold
/// (`long_prose`: >= 5,000 words with >= 70% prose; `structured_prose`: >= 1,500
/// words with >= 70% prose and >= 2 heading levels) or exceeds the note size cap.
#[must_use]
pub fn classify_text_file(bytes: &[u8], supported: &SupportedList) -> FileKind {
    if bytes.len() as u64 > supported.max_note_bytes {
        return FileKind::Document;
    }
    let Ok(text) = std::str::from_utf8(bytes) else {
        return FileKind::Other;
    };
    let mut total_words = 0usize;
    let mut prose_lines = 0usize;
    let mut non_empty_lines = 0usize;
    let mut heading_levels: BTreeSet<usize> = BTreeSet::new();
    let mut in_fence = false;

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("```") || line.starts_with("~~~") {
            in_fence = !in_fence;
            non_empty_lines += 1;
            continue;
        }
        non_empty_lines += 1;
        if in_fence {
            continue;
        }
        let hashes = line.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
            heading_levels.insert(hashes);
            let rest = line[hashes + 1..].trim();
            total_words += rest.split_whitespace().count();
            prose_lines += 1;
            continue;
        }
        let words = line.split_whitespace().count();
        total_words += words;
        let is_list_or_table = line.starts_with("- ")
            || line.starts_with("* ")
            || line.starts_with("|")
            || line.starts_with("> ");
        if !is_list_or_table || words >= 6 {
            prose_lines += 1;
        }
    }

    let prose_ok = non_empty_lines > 0 && prose_lines * 100 >= non_empty_lines * 70;
    let long_prose = prose_ok && total_words >= supported.note_long_words;
    let structured_prose = prose_ok
        && total_words >= supported.note_structured_words
        && heading_levels.len() >= supported.note_heading_levels;

    if long_prose || structured_prose {
        FileKind::Document
    } else {
        FileKind::Note
    }
}

fn export_clock(value: &str, leading_digits: std::ops::RangeInclusive<usize>) -> bool {
    let mut fields = value.split(':');
    let Some(first) = fields.next() else {
        return false;
    };
    let valid_minutes = |field: &str| {
        field.len() == 2 && field.bytes().all(|b| b.is_ascii_digit()) && field.as_bytes()[0] <= b'5'
    };
    leading_digits.contains(&first.len())
        && first.bytes().all(|b| b.is_ascii_digit())
        && fields.next().is_some_and(valid_minutes)
        && fields.next().is_none_or(valid_minutes)
        && fields.next().is_none()
}

fn text_export_layout(text: &str) -> bool {
    let lines: Vec<_> = text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(257)
        .collect();
    let mut roles = BTreeSet::new();
    let mut irc_speakers = BTreeSet::new();
    let mut irc_turns = 0;
    let mut irc_context = 0;
    for (idx, line) in lines.iter().take(256).enumerate() {
        let role_line = line.trim_start_matches('#').trim_start();
        if let Some((name, body)) = role_line.split_once(':') {
            let role = name.trim_matches('*').to_ascii_lowercase();
            let inline = !body.trim_matches('*').trim().is_empty();
            let heading_body = line.starts_with('#')
                && lines
                    .get(idx + 1)
                    .is_some_and(|body| !body.starts_with('#'));
            if (inline || heading_body)
                && matches!(
                    role.as_str(),
                    "you"
                        | "user"
                        | "assistant"
                        | "human"
                        | "system"
                        | "chatgpt"
                        | "claude"
                        | "gemini"
                )
            {
                roles.insert(role);
            }
        }

        if line.starts_with("--- Log ") || line.starts_with("--- Day changed ") {
            irc_context += 1;
        } else if let Some((clock, rest)) = line.split_once(char::is_whitespace)
            && export_clock(clock, 2..=2)
        {
            if rest.starts_with("-!- ") {
                irc_context += 1;
            } else if let Some((nick, body)) = rest
                .trim_start()
                .strip_prefix('<')
                .and_then(|s| s.split_once("> "))
            {
                let nick = nick.trim_start_matches([' ', '@', '+', '%', '~', '&']);
                if !nick.is_empty()
                    && nick.len() <= 40
                    && !nick.contains(char::is_whitespace)
                    && !body.trim().is_empty()
                {
                    irc_turns += 1;
                    irc_speakers.insert(nick);
                }
            }
        }
    }
    if roles.len() >= 2
        || (irc_turns >= 3
            && irc_speakers.len() >= 2
            && (irc_turns + irc_context) * 3 >= lines.len() * 2)
    {
        return true;
    }
    // The branded exports below require the real footer; a bounded prefix cannot prove it.
    let tail: Vec<_> = text
        .lines()
        .rev()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(3)
        .collect();
    let border = "==============================================================";
    if lines.len() >= 9
        && lines[0] == border
        && lines[1].starts_with("Guild: ")
        && lines[2].starts_with("Channel: ")
        && tail[0] == border
        && tail[2] == border
        && tail[1].starts_with("Exported ")
        && tail[1].ends_with(" message(s)")
        && lines[3..]
            .iter()
            .any(|line| line.starts_with('[') && line.contains("] "))
    {
        return true;
    }
    if tail.first() != Some(&"Transcribed by https://otter.ai") {
        return false;
    }
    let mut turns = 0;
    let mut has_body = false;
    for line in lines
        .iter()
        .take_while(|line| **line != "Transcribed by https://otter.ai")
    {
        let clock = line.rsplit_once("  ").map_or(*line, |(_, clock)| clock);
        if export_clock(clock, 1..=3) {
            if turns > 0 && !has_body {
                return false;
            }
            turns += 1;
            has_body = false;
        } else if turns == 0 {
            return false;
        } else {
            has_body = true;
        }
    }
    turns >= 2 && has_body
}

// Journal-advertised transcript extensions overlap notes and ordinary files.
// Admit structured exports only when their conversation layout is present.
fn transcript_layout(ext: &str, bytes: Option<&[u8]>) -> Option<FileKind> {
    use solstone_core_structured_exports::{Recognition, recognize};
    let matched = match ext {
        "srt" | "vtt" => true,
        "md" | "markdown" | "txt" | "log" => {
            let text = solstone_core_structured_exports::decode_structured_utf8(bytes?)?;
            text_export_layout(text)
        }
        _ => match recognize(ext, bytes?) {
            Recognition::NoMatch => false,
            // Never offer a known but unreadable transcript as a document.
            Recognition::Unreadable => return Some(FileKind::Other),
            Recognition::Transcript => true,
        },
    };
    matched.then_some(FileKind::Transcript)
}

/// Deterministic sorting table: assigns a file kind and decides whether file
/// bytes are sent (`Content`), only metadata goes (`MetadataOnly`), or the
/// file is ignored (`Ignore`).
#[must_use]
pub fn classify_file(
    extension: Option<&str>,
    size_bytes: u64,
    is_screenshot: bool,
    note_bytes: Option<&[u8]>,
    kinds: FolderKinds,
    supported: &SupportedList,
) -> (FileKind, DeliveryMode) {
    let ext = extension.map(str::to_ascii_lowercase);
    let ext_str = ext.as_deref().unwrap_or("");

    let is_image = supported.accepted_image_extensions.contains(ext_str)
        || supported.convertible_image_extensions.contains(ext_str);

    let file_kind = if is_screenshot && is_image {
        FileKind::Screenshot
    } else if supported.transcript_extensions.contains(ext_str)
        && let Some(kind) = transcript_layout(ext_str, note_bytes)
    {
        kind
    } else if supported.note_extensions.contains(ext_str) {
        if size_bytes > supported.max_note_bytes {
            FileKind::Document
        } else if let Some(bytes) = note_bytes {
            classify_text_file(bytes, supported)
        } else {
            FileKind::Note
        }
    } else if supported.document_extensions.contains(ext_str) {
        FileKind::Document
    } else if is_image {
        FileKind::Photo
    } else {
        FileKind::Other
    };

    let within_size = size_bytes <= supported.max_content_bytes;
    let delivery = if file_kind == FileKind::Other {
        if kinds.other {
            DeliveryMode::MetadataOnly
        } else {
            DeliveryMode::Ignore
        }
    } else if kinds.enabled_for(file_kind) && within_size {
        DeliveryMode::Content
    } else if kinds.enabled_for(file_kind) || kinds.other {
        DeliveryMode::MetadataOnly
    } else {
        DeliveryMode::Ignore
    };

    (file_kind, delivery)
}

/// Whether a file on a non-local mount could come in as content once read,
/// decided from extension, size, recents-only screenshot hint, enabled kinds,
/// and the journal's supported list before reading any byte.
#[must_use]
pub fn could_be_content(
    extension: Option<&str>,
    size_bytes: u64,
    is_screenshot_from_recents: bool,
    kinds: FolderKinds,
    supported: &SupportedList,
) -> bool {
    could_be_content_for_photo_path(
        extension,
        size_bytes,
        is_screenshot_from_recents,
        kinds,
        supported,
        false,
    )
}

/// Like [`could_be_content`], but when `shared_photo_path` is active, excludes
/// non-screenshot photos from inline folder mount reads so photo pixels travel
/// only through the shared photo selection path. Non-recents `.png` files remain
/// eligible only when `kinds.screenshots` is enabled because a mount PNG may
/// carry a GNOME screenshot mark.
#[must_use]
pub fn could_be_content_for_photo_path(
    extension: Option<&str>,
    size_bytes: u64,
    is_screenshot_from_recents: bool,
    kinds: FolderKinds,
    supported: &SupportedList,
    shared_photo_path: bool,
) -> bool {
    if size_bytes > supported.max_content_bytes {
        return false;
    }
    let ext = extension.map(str::to_ascii_lowercase);
    let ext_str = ext.as_deref().unwrap_or("");

    let is_image = supported.accepted_image_extensions.contains(ext_str)
        || supported.convertible_image_extensions.contains(ext_str);
    if is_image {
        if is_screenshot_from_recents {
            return kinds.screenshots;
        }
        if shared_photo_path {
            return ext_str == "png" && kinds.screenshots;
        }
        if ext_str == "png" {
            return kinds.photos || kinds.screenshots;
        }
        return kinds.photos;
    }

    if supported.transcript_extensions.contains(ext_str) {
        let within_transcript_cap = if matches!(ext_str, "vtt" | "srt") {
            true
        } else if matches!(ext_str, "json" | "csv" | "tsv" | "html") {
            size_bytes <= solstone_core_structured_exports::MAX_STRUCTURED_EXPORT_BYTES as u64
        } else if matches!(ext_str, "md" | "markdown" | "txt" | "log") {
            size_bytes <= supported.max_note_bytes
        } else {
            false
        };
        if within_transcript_cap && kinds.transcripts {
            return true;
        }
    }

    if supported.note_extensions.contains(ext_str) {
        if size_bytes > supported.max_note_bytes {
            return kinds.documents;
        }
        if kinds.notes || kinds.documents {
            return true;
        }
    }

    if supported.document_extensions.contains(ext_str) && kinds.documents {
        return true;
    }

    false
}

/// Best metadata-only estimate of the kind a not-yet-read mount file will
/// classify as, for preview counts without opening file contents.
#[must_use]
pub fn expected_mount_kind(
    extension: Option<&str>,
    size_bytes: u64,
    is_screenshot_from_recents: bool,
    kinds: FolderKinds,
    supported: &SupportedList,
) -> FileKind {
    let ext = extension.map(str::to_ascii_lowercase);
    let ext_str = ext.as_deref().unwrap_or("");
    let is_image = supported.accepted_image_extensions.contains(ext_str)
        || supported.convertible_image_extensions.contains(ext_str);
    if is_image {
        if is_screenshot_from_recents {
            return FileKind::Screenshot;
        }
        return if kinds.photos || !kinds.screenshots {
            FileKind::Photo
        } else {
            FileKind::Screenshot
        };
    }
    if supported.transcript_extensions.contains(ext_str)
        && matches!(ext_str, "vtt" | "srt" | "json" | "csv" | "tsv" | "html")
        && kinds.transcripts
    {
        return FileKind::Transcript;
    }
    if supported.note_extensions.contains(ext_str) {
        if size_bytes > supported.max_note_bytes {
            return FileKind::Document;
        }
        if kinds.notes {
            return FileKind::Note;
        }
        if kinds.documents {
            return FileKind::Document;
        }
        if supported.transcript_extensions.contains(ext_str) && kinds.transcripts {
            return FileKind::Transcript;
        }
    }
    if supported.document_extensions.contains(ext_str) {
        return FileKind::Document;
    }
    FileKind::Other
}

/// Whether two canonical paths overlap (equal, ancestor, or descendant).
#[must_use]
pub fn paths_overlap(a: &Path, b: &Path) -> bool {
    a == b || a.starts_with(b) || b.starts_with(a)
}

/// Overlap check against Obsidian, screenshots, and already-added folders.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OverlapOutcome {
    None,
    AlreadyAdded { id: String, name: String },
    Overlap(OverlapTarget),
}

/// Pure overlap check over already-normalized paths (zero filesystem syscalls,
/// safe to run inside the folder worker state lock even if a mount is stalled).
#[must_use]
pub fn detect_overlap_canonical(
    canonical: &Path,
    obsidian: Option<(&Path, &str)>,
    screenshots: Option<(&Path, &str)>,
    existing_folders: &[(&str, &Path, &str)],
) -> OverlapOutcome {
    for (id, path, name) in existing_folders {
        if canonical == *path {
            return OverlapOutcome::AlreadyAdded {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
            };
        }
        if paths_overlap(canonical, path) {
            return OverlapOutcome::Overlap(OverlapTarget::Folder {
                id: (*id).to_owned(),
                name: (*name).to_owned(),
            });
        }
    }
    if let Some((path, name)) = obsidian
        && paths_overlap(canonical, path)
    {
        return OverlapOutcome::Overlap(OverlapTarget::Obsidian {
            name: name.to_owned(),
        });
    }
    if let Some((path, name)) = screenshots
        && paths_overlap(canonical, path)
    {
        return OverlapOutcome::Overlap(OverlapTarget::Screenshots {
            name: name.to_owned(),
        });
    }
    OverlapOutcome::None
}

#[must_use]
pub fn detect_overlap(
    candidate: &Path,
    obsidian: Option<(&Path, &str)>,
    screenshots: Option<(&Path, &str)>,
    existing_folders: &[(&str, &Path, &str)],
) -> OverlapOutcome {
    let canonical = std::fs::canonicalize(candidate).unwrap_or_else(|_| candidate.to_path_buf());
    let norm = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let existing_norm: Vec<(&str, PathBuf, &str)> = existing_folders
        .iter()
        .map(|(id, path, name)| (*id, norm(path), *name))
        .collect();
    let existing_refs: Vec<(&str, &Path, &str)> = existing_norm
        .iter()
        .map(|(id, path, name)| (*id, path.as_path(), *name))
        .collect();
    let obs_norm = obsidian.map(|(p, n)| (norm(p), n));
    let shots_norm = screenshots.map(|(p, n)| (norm(p), n));
    detect_overlap_canonical(
        &canonical,
        obs_norm.as_ref().map(|(p, n)| (p.as_path(), *n)),
        shots_norm.as_ref().map(|(p, n)| (p.as_path(), *n)),
        &existing_refs,
    )
}

/// Friendly folder label relative to `home` using ` › ` separators.
#[must_use]
pub fn folder_label(folder: &Path, home: &Path) -> String {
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

/// Short display name for a folder path (its final path component).
#[must_use]
pub fn folder_name(folder: &Path) -> String {
    let raw = folder
        .file_name()
        .unwrap_or(folder.as_os_str())
        .to_string_lossy();
    bounded_folder_name(&raw)
}

pub(super) fn bounded_folder_name(raw: &str) -> String {
    let mut name = String::new();
    for ch in raw.trim().chars().filter(|ch| !ch.is_control()) {
        if name.len() + ch.len_utf8() > 128 {
            break;
        }
        name.push(ch);
    }
    if name.trim().is_empty() {
        "folder".into()
    } else {
        name
    }
}

/// Canonicalize a candidate path, preserving it verbatim if canonicalize fails.
#[must_use]
pub fn normalize_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_delivery_requires_readable_rows_and_negotiation() {
        let mut rules = super::super::wire::parse_supported_list(br#"{"kinds":{"documents":{"extensions":["pdf","csv","tsv","html"]},"transcripts":{"extensions":["vtt","json","tsv","csv","html"]}}}"#).unwrap();
        let all = FolderKinds::default();
        let off = FolderKinds {
            transcripts: false,
            ..all
        };
        let only = FolderKinds {
            documents: false,
            ..all
        };
        let classify = |ext: &str, input: &str, kinds, supported: &SupportedList| {
            classify_file(
                Some(ext),
                input.len() as u64,
                false,
                Some(input.as_bytes()),
                kinds,
                supported,
            )
        };
        let valid = " start\tend\ttext \n0\t1\tready";
        for (ext, input) in [
            ("tsv", valid),
            (
                "csv",
                "Speaker,Start Time,End Time,Sentence\nA,00:01,00:03,Hi",
            ),
            (
                "html",
                r#"<div class="page_body chat_page"><div class="history"><div class="message default"><div class="text">Hi</div></div></div></div>"#,
            ),
        ] {
            for kinds in [all, only] {
                assert_eq!(
                    classify(ext, input, kinds, &rules),
                    (FileKind::Transcript, DeliveryMode::Content)
                );
            }
            assert_eq!(
                classify(ext, input, off, &rules),
                (FileKind::Transcript, DeliveryMode::MetadataOnly)
            );
        }
        assert_eq!(
            classify(
                "csv",
                "Speaker, \"Start Time\", \"End Time\", Sentence\nA,00:01,00:03,Hi",
                off,
                &rules
            ),
            (FileKind::Other, DeliveryMode::MetadataOnly)
        );
        for suffix in [0, 0xff] {
            let mut damaged = valid.as_bytes().to_vec();
            damaged.push(suffix);
            assert_eq!(
                classify_file(
                    Some("tsv"),
                    damaged.len() as u64,
                    false,
                    Some(&damaged),
                    off,
                    &rules
                ),
                (FileKind::Other, DeliveryMode::MetadataOnly)
            );
        }
        let too_long = format!("start\tend\ttext\n0\t1\t{}", "x".repeat(8180));
        for kinds in [all, off] {
            assert_eq!(
                classify("tsv", "start\tend\ttext\n0\t1\t   ", kinds, &rules),
                (FileKind::Other, DeliveryMode::MetadataOnly)
            );
            assert_eq!(
                classify("tsv", &too_long, kinds, &rules),
                (FileKind::Other, DeliveryMode::MetadataOnly)
            );
            assert_eq!(
                classify("tsv", "item\tcount\ncup\t1", kinds, &rules),
                (FileKind::Document, DeliveryMode::Content)
            );
        }
        rules.transcript_extensions.remove("tsv");
        assert_eq!(
            classify("tsv", valid, only, &rules),
            (FileKind::Document, DeliveryMode::MetadataOnly)
        );
    }

    #[test]
    fn partials_and_junk_are_filtered_deterministically() {
        assert!(is_partial_download("firefox.tar.xz.part"));
        assert!(is_partial_download("installer.exe.crdownload"));
        assert!(is_partial_download("movie.mp4.download"));
        assert!(!is_partial_download("report.pdf"));

        assert!(is_junk_entry(".DS_Store"));
        assert!(is_junk_entry(".git"));
        assert!(is_junk_entry("Thumbs.db"));
        assert!(is_junk_entry("~$contract.docx"));
        assert!(!is_junk_entry("todo.md"));
    }

    #[test]
    fn sorting_table_routes_each_kind_and_respects_64_mib_and_switches() {
        let supported = SupportedList::default();
        let all_on = FolderKinds::default();

        assert_eq!(
            classify_file(
                Some("md"),
                120,
                false,
                Some(b"short note"),
                all_on,
                &supported
            ),
            (FileKind::Note, DeliveryMode::Content)
        );
        assert_eq!(
            classify_file(Some("pdf"), 400_000, false, None, all_on, &supported),
            (FileKind::Document, DeliveryMode::Content)
        );
        assert_eq!(
            classify_file(Some("vtt"), 8_000, false, None, all_on, &supported),
            (FileKind::Transcript, DeliveryMode::Content)
        );
        assert_eq!(
            classify_file(Some("png"), 50_000, true, None, all_on, &supported),
            (FileKind::Screenshot, DeliveryMode::Content)
        );
        assert_eq!(
            classify_file(Some("png"), 50_000, false, None, all_on, &supported),
            (FileKind::Photo, DeliveryMode::Content)
        );
        // Unsupported / audio / video -> metadata only when `other` is on.
        assert_eq!(
            classify_file(Some("exe"), 58_000_000, false, None, all_on, &supported),
            (FileKind::Other, DeliveryMode::MetadataOnly)
        );
        assert_eq!(
            classify_file(Some("mp4"), 10_000_000, false, None, all_on, &supported),
            (FileKind::Other, DeliveryMode::MetadataOnly)
        );
        // Over 64 MiB -> metadata only even for supported document.
        assert_eq!(
            classify_file(
                Some("pdf"),
                supported.max_content_bytes + 1,
                false,
                None,
                all_on,
                &supported
            ),
            (FileKind::Document, DeliveryMode::MetadataOnly)
        );
        // Turning off documents with `other` on falls back to metadata only.
        let mut no_docs = all_on;
        no_docs.documents = false;
        assert_eq!(
            classify_file(Some("pdf"), 10_000, false, None, no_docs, &supported),
            (FileKind::Document, DeliveryMode::MetadataOnly)
        );
        // Turning off both documents and `other` ignores PDFs completely.
        no_docs.other = false;
        assert_eq!(
            classify_file(Some("pdf"), 10_000, false, None, no_docs, &supported),
            (FileKind::Document, DeliveryMode::Ignore)
        );
    }

    #[test]
    fn structured_and_long_markdown_promote_to_document() {
        let supported = SupportedList::default();
        let mut structured = String::from("# Chapter One\n\n## Section A\n\n");
        for _ in 0..1_500 {
            structured.push_str("prose ");
        }
        assert_eq!(
            classify_text_file(structured.as_bytes(), &supported),
            FileKind::Document
        );

        let short = b"# Todo\n\n- send redlines\n- test build\n";
        assert_eq!(classify_text_file(short, &supported), FileKind::Note);
    }

    #[test]
    fn overlap_detects_obsidian_screenshots_parent_child_and_exact_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let vault = dir.path().join("Vault");
        let sub = vault.join("notes");
        let shots = dir.path().join("Pictures/Screenshots");
        let dl = dir.path().join("Downloads");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&shots).unwrap();
        std::fs::create_dir_all(&dl).unwrap();

        assert_eq!(
            detect_overlap(&sub, Some((&vault, "field notes")), None, &[]),
            OverlapOutcome::Overlap(OverlapTarget::Obsidian {
                name: "field notes".into()
            })
        );
        assert_eq!(
            detect_overlap(
                &dir.path().join("Pictures"),
                None,
                Some((&shots, "Screenshots")),
                &[]
            ),
            OverlapOutcome::Overlap(OverlapTarget::Screenshots {
                name: "Screenshots".into()
            })
        );
        assert_eq!(
            detect_overlap(&dl, None, None, &[("f1", &dl, "Downloads")]),
            OverlapOutcome::AlreadyAdded {
                id: "f1".into(),
                name: "Downloads".into()
            }
        );
    }

    #[test]
    fn symlink_escaping_root_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("chosen");
        let outside = dir.path().join("secret.txt");
        let inside = root.join("ok.txt");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&outside, "secret").unwrap();
        std::fs::write(&inside, "ok").unwrap();
        let esc_link = root.join("escape.txt");
        let ok_link = root.join("local.txt");
        std::os::unix::fs::symlink(&outside, &esc_link).unwrap();
        std::os::unix::fs::symlink(&inside, &ok_link).unwrap();

        let canon_root = std::fs::canonicalize(&root).unwrap();
        assert!(!symlink_stays_inside(&canon_root, &esc_link));
        assert!(symlink_stays_inside(&canon_root, &ok_link));
    }

    #[test]
    fn could_be_content_decides_from_extension_size_and_kinds_without_reading() {
        let mut supported = SupportedList::default();
        supported
            .transcript_extensions
            .extend(["json".into(), "csv".into(), "md".into()]);
        let all_on = FolderKinds::default();

        // Eligible supported kinds under limit.
        assert!(could_be_content(Some("md"), 512, false, all_on, &supported));
        assert!(could_be_content(
            Some("pdf"),
            10_000,
            false,
            all_on,
            &supported
        ));
        assert!(could_be_content(
            Some("vtt"),
            2_000,
            false,
            all_on,
            &supported
        ));
        assert!(could_be_content(
            Some("jpg"),
            50_000,
            false,
            all_on,
            &supported
        ));
        assert!(could_be_content(
            Some("heic"),
            50_000,
            false,
            all_on,
            &supported
        ));
        assert!(could_be_content(
            Some("json"),
            10_000,
            false,
            all_on,
            &supported
        ));

        // Details-only / unsupported extensions never read.
        assert!(!could_be_content(
            Some("bin"),
            100,
            false,
            all_on,
            &supported
        ));
        assert!(!could_be_content(
            Some("mp4"),
            100,
            false,
            all_on,
            &supported
        ));
        assert!(!could_be_content(
            Some("dmg"),
            100,
            false,
            all_on,
            &supported
        ));
        assert!(!could_be_content(None, 100, false, all_on, &supported));

        // Over content size limit never reads.
        assert!(!could_be_content(
            Some("pdf"),
            supported.max_content_bytes + 1,
            false,
            all_on,
            &supported
        ));
        // Structured export over 32 MiB never reads.
        assert!(!could_be_content(
            Some("json"),
            solstone_core_structured_exports::MAX_STRUCTURED_EXPORT_BYTES as u64 + 1,
            false,
            all_on,
            &supported
        ));

        // Kind switches gate eligibility precisely.
        let mut only_docs = FolderKinds {
            notes: false,
            documents: true,
            transcripts: false,
            screenshots: false,
            photos: false,
            other: true,
        };
        assert!(could_be_content(
            Some("pdf"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        // Markdown can promote to Document via prose thresholds or size > max_note_bytes.
        assert!(could_be_content(
            Some("md"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        assert!(could_be_content(
            Some("md"),
            supported.max_note_bytes + 1,
            false,
            only_docs,
            &supported
        ));
        assert!(!could_be_content(
            Some("vtt"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        assert!(!could_be_content(
            Some("json"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        assert!(!could_be_content(
            Some("jpg"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        assert!(!could_be_content(
            Some("png"),
            1_000,
            false,
            only_docs,
            &supported
        ));

        // Screenshots-only: PNG could carry GNOME mark; JPG cannot unless in recents.
        only_docs.documents = false;
        only_docs.screenshots = true;
        assert!(could_be_content(
            Some("png"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        assert!(!could_be_content(
            Some("jpg"),
            1_000,
            false,
            only_docs,
            &supported
        ));
        assert!(could_be_content(
            Some("jpg"),
            1_000,
            true,
            only_docs,
            &supported
        ));
        assert!(!could_be_content(
            Some("md"),
            1_000,
            false,
            only_docs,
            &supported
        ));

        // Transcripts-only: > max_note_bytes .md cannot be read for transcript layout.
        let transcripts_only = FolderKinds {
            notes: false,
            documents: false,
            transcripts: true,
            screenshots: false,
            photos: false,
            other: true,
        };
        assert!(could_be_content(
            Some("md"),
            1_000,
            false,
            transcripts_only,
            &supported
        ));
        assert!(!could_be_content(
            Some("md"),
            supported.max_note_bytes + 1,
            false,
            transcripts_only,
            &supported
        ));
        assert_eq!(
            expected_mount_kind(Some("pdf"), 1_000, false, all_on, &supported),
            FileKind::Document
        );
        assert_eq!(
            expected_mount_kind(Some("png"), 1_000, false, only_docs, &supported),
            FileKind::Screenshot
        );
        assert_eq!(
            expected_mount_kind(Some("md"), 1_000, false, transcripts_only, &supported),
            FileKind::Transcript
        );
    }
}

#[cfg(test)]
mod advertised_layout_tests {
    use super::*;
    #[test]
    fn text_conversation_layouts() {
        let bar = "=".repeat(62);
        for (text, expected) in [
            (
                "--- Log opened Tue Sep 3 00:00:00 2024\n00:00 -!- lio has joined\n00:01 <@lio> Ready.\n00:01 < val> Over here.\n00:02 <@lio> Coming.\n",
                true,
            ),
            (
                &format!(
                    "{bar}\nGuild: Potters\nChannel: firing\n{bar}\n\n[4/7/2025 10:02 AM] lio\nReady.\n\n[4/7/2025 10:03 AM] val\nComing.\n\n{bar}\nExported 2 message(s)\n{bar}\n"
                ),
                true,
            ),
            (
                "Unknown Speaker  0:04\nThe wind is picking up.\nUnknown Speaker  2:13\nThe smaller boats have tied up.\nTranscribed by https://otter.ai\n",
                true,
            ),
            (
                "---\ntitle: Kiln\n---\n\n# First firing\n\n#### You:\nIs the glaze dry?\n\n#### ChatGPT:\nIt takes a day.\n",
                true,
            ),
            (
                "I meant to find this later.\nTranscribed by https://otter.ai\n",
                false,
            ),
        ] {
            assert_eq!(text_export_layout(text), expected);
        }
    }

    #[test]
    fn structured_files_require_an_advertised_transcript_layout() {
        let mut list = SupportedList::default();
        let selected = FolderKinds {
            other: false,
            ..Default::default()
        };
        assert_eq!(
            classify_file(
                Some("pdf"),
                list.max_content_bytes + 1,
                false,
                None,
                selected,
                &list
            )
            .1,
            DeliveryMode::MetadataOnly
        );
        list.transcript_extensions
            .extend(["json".into(), "tsv".into()]);
        for (ext, bytes, expected) in [
            (
                "tsv",
                "start\tend\ttext\n0\t1000\tHello\n",
                FileKind::Transcript,
            ),
            ("tsv", "id\tvalue\n1\twidget\n", FileKind::Other),
            (
                "json",
                r#"{"text":"Hi","language":"en","segments":[{"start":0,"end":1,"text":"Hi"}]}"#,
                FileKind::Transcript,
            ),
            ("json", r#"{"name":"Hi","values":[1]}"#, FileKind::Other),
        ] {
            assert_eq!(
                classify_file(
                    Some(ext),
                    bytes.len() as u64,
                    false,
                    Some(bytes.as_bytes()),
                    FolderKinds::default(),
                    &list
                )
                .0,
                expected
            );
        }
    }
}
