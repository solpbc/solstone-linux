// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! What `status` and `doctor` say about the browser path. The running app writes a
//! small status file; everything else is read from disk.

use super::custody::{self, Layout};
use serde::{Deserialize, Serialize};
use solstone_i18n::{message, text};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

const RUNNING_FILE: &str = "status.json";

/// Where an owner gets the solstone extension, by the browsers each store page
/// serves. Edge installs from the Chrome Web Store item.
pub fn store_links() -> [(&'static str, &'static str); 2] {
    [
        (
            text!("linux.browser.status.chromeedge"),
            "https://chromewebstore.google.com/detail/solstone/eibbeeoifjoabddfmgeggnageolkcnim",
        ),
        (
            "Firefox",
            "https://addons.mozilla.org/firefox/addon/solstone/",
        ),
    ]
}
/// The running app rewrites its status when it changes, and at least every
/// [`RUNNING_HEARTBEAT_MS`]. Older than this, the host is down.
pub const RUNNING_STALE_MS: i64 = 30_000;
/// How old an unchanged status may get before it is written again.
pub(crate) const RUNNING_HEARTBEAT_MS: i64 = RUNNING_STALE_MS / 2;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    pub updated_at_ms: i64,
    pub capture: String,
    pub delivery: String,
    pub failure: Option<String>,
    pub held_bytes: u64,
    pub full: bool,
    pub browsers: Vec<String>,
}

/// Write the status, unless the file already says the same and is fresh enough.
pub fn write_running(layout: &Layout, status: &Running) -> io::Result<()> {
    write_running_returning_timestamp(layout, status).map(|_| ())
}

/// Like [`write_running`], returning the `updated_at_ms` actually persisted on
/// disk (the existing timestamp when skipped as fresh, or `status.updated_at_ms`
/// when written).
pub(crate) fn write_running_returning_timestamp(
    layout: &Layout,
    status: &Running,
) -> io::Result<i64> {
    let path = layout.root.join(RUNNING_FILE);
    if let Some(written) = load_running(&path) {
        let age = status.updated_at_ms - written.updated_at_ms;
        let same = Running {
            updated_at_ms: status.updated_at_ms,
            ..written
        } == *status;
        if same && (0..RUNNING_HEARTBEAT_MS).contains(&age) {
            return Ok(written.updated_at_ms);
        }
    }
    let temporary = layout.root.join(format!(".{RUNNING_FILE}.tmp"));
    fs::write(
        &temporary,
        serde_json::to_vec(status).map_err(io::Error::other)?,
    )?;
    fs::rename(temporary, path)?;
    Ok(status.updated_at_ms)
}

pub fn clear_running(layout: &Layout) {
    let _ = fs::remove_file(layout.root.join(RUNNING_FILE));
}

pub fn running_path(root: &Path) -> PathBuf {
    root.join(RUNNING_FILE)
}

/// The status file as written, including one older than [`RUNNING_STALE_MS`].
/// Missing or unreadable is `None`.
pub fn load_running(path: &Path) -> Option<Running> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub(crate) fn read_running(layout: &Layout, now_ms: i64) -> Option<Running> {
    let status: Running =
        serde_json::from_slice(&fs::read(layout.root.join(RUNNING_FILE)).ok()?).ok()?;
    (now_ms - status.updated_at_ms < RUNNING_STALE_MS).then_some(status)
}

fn size(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        message!("linux.browser.status.n0kb", "value1" => format!("{:.0}", (bytes as f64 / 1024.0).ceil()))
    } else {
        message!("linux.browser.status.n1mb", "value1" => crate::shell_model::decimal(bytes as f64 / (1024.0 * 1024.0), 1))
    }
}

/// A browser's own name, in its own case, for the brand id it sends.
fn brand_name(brand: &str) -> &str {
    match brand {
        "chrome" => "Chrome",
        "edge" => "Edge",
        "firefox" => "Firefox",
        other => other,
    }
}

/// Lines for `solstone-linux status`.
pub fn status_lines(base_dir: &Path, now_ms: i64) -> Vec<String> {
    status_lines_for_pairing(base_dir, now_ms, None, None)
}

/// Lines for `solstone-linux status`, scoped to the current pairing so refused
/// and already-acknowledged browser segments are excluded from waiting bytes.
pub fn status_lines_for_pairing(
    base_dir: &Path,
    now_ms: i64,
    current_identity: Option<&str>,
    current_pairing: Option<&str>,
) -> Vec<String> {
    let layout = Layout::new(base_dir);
    let waiting_bytes = custody::sealed_waiting_bytes(&layout, current_identity, current_pairing);
    let mut lines = Vec::new();
    match read_running(&layout, now_ms) {
        Some(running) => {
            let mut browsers = running.browsers.clone();
            browsers.sort();
            browsers.dedup();
            if browsers.is_empty() {
                lines.push(text!("linux.status.browsernobrowserconnected").to_owned());
                for (served, url) in store_links() {
                    lines.push(message!("linux.browser.status.ifyouhaventyet", "served" => served, "url" => url));
                }
            } else {
                let names: Vec<&str> = browsers.iter().map(|b| brand_name(b)).collect();
                lines.push(
                    message!("linux.browser.status.browserconnected", "value1" => names.join(", ")),
                );
            }
            if running.full {
                lines.push(text!("linux.status.theroomforbrowserpagesonthis").to_owned());
            } else if running.capture == "paused" {
                lines.push(text!("linux.status.pausedsononewpagesaretaken").to_owned());
            }
            if waiting_bytes > 0 {
                lines.push(message!("linux.browser.status.browserpagesthiscomputerwaiting", "value1" => size(waiting_bytes)));
            }
        }
        None => {
            lines.push(text!("linux.status.browserthesolstoneappisnotrunning").to_owned());
            if waiting_bytes > 0 {
                lines.push(message!("linux.browser.status.browserpagesthiscomputerwaiting", "value1" => size(waiting_bytes)));
            }
        }
    }
    lines
}

/// What a browser install can and cannot do, for `doctor`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserInstalls {
    pub chromium_snap: bool,
    pub firefox_snap: bool,
    /// What the owner answered when snap Firefox asked to start the solstone app.
    pub firefox_snap_decision: SnapDecision,
    pub flatpak_chromium_family: Vec<String>,
}

/// Snap Firefox reaches the app through the desktop's WebExtensions portal, which
/// asks the owner once and remembers the answer in the portal permission store.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SnapDecision {
    #[default]
    NotAsked,
    /// The answer could not be read on this desktop.
    Unknown,
    Allowed,
    Refused,
}

/// The portal permission store, as `gdbus` reaches it.
pub const PERMISSION_STORE: [&str; 6] = [
    "call",
    "--session",
    "--dest",
    "org.freedesktop.impl.portal.PermissionStore",
    "--object-path",
    "/org/freedesktop/impl/portal/PermissionStore",
];
pub const PERMISSION_TABLE: &str = "webextensions";
pub const SNAP_FIREFOX: &str = "snap.firefox";

/// Read the answer out of a `PermissionStore.Lookup` reply such as
/// `({'snap.firefox': ['no']}, <byte 0x00>)`. No reply means it never asked.
pub fn parse_snap_decision(lookup: Option<&str>) -> SnapDecision {
    let Some(reply) = lookup else {
        return SnapDecision::NotAsked;
    };
    let Some(start) = reply.find(&format!("'{SNAP_FIREFOX}'")) else {
        return SnapDecision::NotAsked;
    };
    let rest = &reply[start..];
    let answer = &rest[..rest.find(']').unwrap_or(rest.len())];
    if answer.contains("'yes'") {
        SnapDecision::Allowed
    } else if answer.contains("'no'") {
        SnapDecision::Refused
    } else {
        SnapDecision::NotAsked
    }
}

pub fn detect_installs(snap_root: &Path, flatpak_roots: &[PathBuf]) -> BrowserInstalls {
    let flatpak_ids = [
        "com.google.Chrome",
        "org.chromium.Chromium",
        "com.microsoft.Edge",
        "com.brave.Browser",
    ];
    let mut flatpak_chromium_family = Vec::new();
    for id in flatpak_ids {
        if flatpak_roots.iter().any(|root| root.join(id).is_dir()) {
            flatpak_chromium_family.push(id.to_owned());
        }
    }
    BrowserInstalls {
        chromium_snap: snap_root.join("chromium").is_dir(),
        firefox_snap: snap_root.join("firefox").is_dir(),
        firefox_snap_decision: SnapDecision::NotAsked,
        flatpak_chromium_family,
    }
}

/// Lines for `solstone-linux doctor`: whether each registration is in place, and the
/// browser installs that cannot reach the app by construction.
pub fn doctor_lines(home: &Path, binary: &Path, installs: &BrowserInstalls) -> Vec<String> {
    let mut lines = Vec::new();
    let checks = super::registration::check(home, binary);
    let missing: Vec<_> = checks
        .iter()
        .filter(|(_, ok)| !ok)
        .map(|(browser, _)| *browser)
        .collect();
    if missing.is_empty() {
        lines.push(text!("linux.doctor.okbrowserregistrationchromechromiumedgeandfir").to_owned());
    } else {
        lines.push(message!("linux.doctor.warnbrowserregistrationmissingoroutofdatefor", "value1" => missing.join(", ")));
    }
    if installs.firefox_snap {
        lines.push(match installs.firefox_snap_decision {
            SnapDecision::NotAsked => {
                text!("linux.doctor.okfirefoxsnapasksyouoncetoletitstarttheso").to_owned()
            }
            SnapDecision::Unknown => {
                text!("linux.doctor.warnfirefoxsnapasksyouoncetoletitstartthe").to_owned()
            }
            SnapDecision::Allowed => {
                text!("linux.doctor.okfirefoxsnapallowedtostartthesolstoneapp").to_owned()
            }
            SnapDecision::Refused => {
                text!("linux.doctor.warnfirefoxsnaprefusedaskagain").to_owned()
            }
        });
    }
    if installs.chromium_snap {
        lines.push(text!("linux.doctor.warnchromiumsnapcantreachthesolstoneappasn").to_owned());
    }
    for id in &installs.flatpak_chromium_family {
        lines.push(message!("linux.doctor.warnxcantreachthesolstoneappfrominsideafl", "id" => format!("{:<28}", id)));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reads_the_running_app_and_falls_back_to_disk() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout::new(temp.path());
        fs::create_dir_all(&layout.root).unwrap();
        assert_eq!(
            status_lines(temp.path(), 1_000_000),
            vec!["browser: the solstone app is not running".to_owned()]
        );
        let sealed = layout
            .captures
            .join("20261214")
            .join(super::super::STREAM_DIR)
            .join("120000_300");
        fs::create_dir_all(&sealed).unwrap();
        fs::write(sealed.join(super::super::PAGES_FILENAME), vec![b'x'; 2048]).unwrap();
        write_running(
            &layout,
            &Running {
                updated_at_ms: 1_000_000,
                capture: "permitted".into(),
                delivery: "kept_locally".into(),
                failure: None,
                held_bytes: 2048,
                full: false,
                browsers: vec!["firefox".into(), "chrome".into(), "chrome".into()],
            },
        )
        .unwrap();
        assert_eq!(
            status_lines(temp.path(), 1_005_000),
            vec![
                "browser: Chrome, Firefox connected".to_owned(),
                "        2 KB of browser pages on this computer, waiting to go into your journal"
                    .to_owned(),
            ]
        );
        // With no browser connected, every store link is offered, and only then.
        fs::remove_dir_all(&sealed).unwrap();
        let mut none = read_running(&layout, 1_005_000).unwrap();
        none.browsers.clear();
        none.held_bytes = 0;
        write_running(&layout, &none).unwrap();
        let lines = status_lines(temp.path(), 1_005_000);
        assert_eq!(lines.len(), 1 + store_links().len());
        assert!(
            lines
                .iter()
                .any(|line| line.ends_with("https://addons.mozilla.org/firefox/addon/solstone/"))
        );
        for (line, (_, url)) in lines[1..].iter().zip(store_links()) {
            assert!(line.ends_with(url));
        }
        // A status file the app stopped refreshing is not a running app.
        assert_eq!(
            status_lines(temp.path(), 1_000_000 + RUNNING_STALE_MS)[0],
            "browser: the solstone app is not running"
        );
    }

    #[test]
    fn an_unchanged_status_is_rewritten_only_to_stay_fresh() {
        use std::os::unix::fs::MetadataExt;
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout::new(temp.path());
        fs::create_dir_all(&layout.root).unwrap();
        let inode = || fs::metadata(layout.root.join(RUNNING_FILE)).unwrap().ino();
        let mut status = Running {
            updated_at_ms: 1_000_000,
            capture: "permitted".into(),
            delivery: "kept_locally".into(),
            ..Running::default()
        };
        write_running(&layout, &status).unwrap();
        let mut writes = 0;
        let mut last = inode();
        for _ in 0..100 {
            status.updated_at_ms += 5_000;
            write_running(&layout, &status).unwrap();
            if inode() != last {
                writes += 1;
                last = inode();
            }
            // Never stale to a reader at the time of the write.
            let read = read_running(&layout, status.updated_at_ms).unwrap();
            assert!(status.updated_at_ms - read.updated_at_ms <= RUNNING_STALE_MS / 2);
        }
        assert!(writes <= 34, "{writes} rewrites of an unchanged status");
        // A change is written at once.
        status.updated_at_ms += 5_000;
        status.browsers = vec!["firefox".into()];
        write_running(&layout, &status).unwrap();
        assert_eq!(read_running(&layout, status.updated_at_ms).unwrap(), status);
    }

    #[test]
    fn the_snap_firefox_answer_is_read_from_the_portal_store() {
        assert_eq!(parse_snap_decision(None), SnapDecision::NotAsked);
        assert_eq!(
            parse_snap_decision(Some("({'snap.firefox': ['no']}, <byte 0x00>)")),
            SnapDecision::Refused
        );
        assert_eq!(
            parse_snap_decision(Some("({'snap.firefox': ['yes']}, <byte 0x00>)")),
            SnapDecision::Allowed
        );
        assert_eq!(
            parse_snap_decision(Some("({'snap.other': ['yes']}, <byte 0x00>)")),
            SnapDecision::NotAsked
        );
        let refused = BrowserInstalls {
            firefox_snap: true,
            firefox_snap_decision: SnapDecision::Refused,
            ..Default::default()
        };
        let lines = doctor_lines(
            Path::new("/nonexistent"),
            Path::new("/usr/bin/solstone-linux"),
            &refused,
        );
        assert!(lines[1].starts_with("warn  firefox (snap)"));
        // The catalog holds the command as one fixed value; it has to name the same store,
        // table, app and snap this module reads.
        assert!(lines[1].ends_with(&format!(
            "gdbus {} --method {}.DeletePermission {PERMISSION_TABLE} {} {SNAP_FIREFOX}",
            PERMISSION_STORE.join(" "),
            PERMISSION_STORE[3],
            native_browser_frame::PROD_HOST,
        )));
    }

    #[test]
    fn doctor_names_installs_that_cannot_reach_the_app() {
        let temp = tempfile::tempdir().unwrap();
        let snap = temp.path().join("snap");
        fs::create_dir_all(snap.join("chromium")).unwrap();
        fs::create_dir_all(snap.join("firefox")).unwrap();
        let flatpak = temp.path().join("flatpak");
        fs::create_dir_all(flatpak.join("com.brave.Browser")).unwrap();
        let installs = detect_installs(&snap, &[flatpak]);
        assert!(installs.chromium_snap && installs.firefox_snap);
        assert_eq!(installs.flatpak_chromium_family, vec!["com.brave.Browser"]);
        let home = temp.path().join("home");
        let binary = Path::new("/usr/bin/solstone-linux");
        let lines = doctor_lines(&home, binary, &installs);
        assert!(lines[0].starts_with("warn  browser registration"));
        assert!(lines.iter().any(|line| line.contains("chromium (snap)")));
        assert!(lines.iter().any(|line| line.contains("com.brave.Browser")));
        crate::browser::registration::write_all(&home, binary, false).unwrap();
        assert!(doctor_lines(&home, binary, &BrowserInstalls::default())[0].starts_with("ok"));
    }

    #[test]
    fn status_lines_exclude_open_and_refused_browser_dirs_without_changing_held_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let layout = Layout::new(temp.path());
        fs::create_dir_all(&layout.root).unwrap();
        let stream_dir = layout
            .captures
            .join("20261214")
            .join(super::super::STREAM_DIR);

        // Open browser period dir: included in held_bytes quota, excluded from waiting.
        let open_dir = layout.root.join("open").join("120000_300");
        fs::create_dir_all(&open_dir).unwrap();
        fs::write(
            open_dir.join(super::super::PAGES_FILENAME),
            vec![b'a'; 4096],
        )
        .unwrap();

        // Refused sealed browser dir for current pairing: included in held_bytes, excluded from waiting.
        let refused_dir = stream_dir.join("120500_300");
        fs::create_dir_all(&refused_dir).unwrap();
        fs::write(
            refused_dir.join(super::super::PAGES_FILENAME),
            vec![b'b'; 8192],
        )
        .unwrap();
        fs::write(
            refused_dir.join(".ingest_retry.json"),
            r#"{"identity_key":"jid-1","pairing_id":"pair-1","status_code":413,"refused":true}"#,
        )
        .unwrap();

        let held = crate::browser::custody::held_bytes(&layout);
        assert!(held >= 4096 + 8192);
        assert_eq!(
            crate::browser::custody::sealed_waiting_bytes(&layout, Some("jid-1"), Some("pair-1")),
            0
        );
        write_running(
            &layout,
            &Running {
                updated_at_ms: 1_000_000,
                capture: "permitted".into(),
                delivery: "kept_locally".into(),
                failure: None,
                held_bytes: held,
                full: false,
                browsers: vec!["firefox".into()],
            },
        )
        .unwrap();
        let lines = status_lines_for_pairing(temp.path(), 1_005_000, Some("jid-1"), Some("pair-1"));
        assert_eq!(lines, vec!["browser: Firefox connected".to_owned()]);
    }
}
