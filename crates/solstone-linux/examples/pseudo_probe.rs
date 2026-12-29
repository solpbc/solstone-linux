// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Dev/test-only pure-Rust pseudo-locale probe (`en-XA`).
//! Prints JSON covering all compiled catalog messages, every plural selector
//! pair (`[one]` and `*[other]`), and core presentation models in
//! `solstone-linux` without reading host state or touching D-Bus.

use ksni::Tray;
use ksni::menu::MenuItem;
use serde_json::{Value as Json, json};
use solstone_i18n::Value as I18nValue;
use solstone_linux::{
    about::{About, AboutBlock, HostFacts},
    browser::status as browser_status,
    capture_stats::{QuarantineStats, format_quarantine_line},
    copy::{self, PluralKey, ValueKey},
    doctor::{self, CheckResult, DoctorChecks, Severity},
    notices,
    observer::{Mode, ScreenStartFailure, ScreenStartFailureKind, StateSnapshot},
    panel_icon::{self, SetupOutcome},
    shell_model::{self, AgentSessionId, BrowserHost, PauseLeft, ScreenSub, StateWord, TileId},
    sync_health::{ErrorType, SyncFacts, derive_health},
    takeout_photos_model,
    tray::KsniTray,
    tray_model,
};
use std::collections::BTreeMap;
use std::sync::mpsc;

fn synth_value<'a>(name: &str, tag: char, cardinal_override: i64) -> I18nValue<'a> {
    match tag {
        'c' => I18nValue::Cardinal(cardinal_override),
        'i' => I18nValue::Integer(cardinal_override),
        'b' => I18nValue::Boolean(true),
        _ => match name {
            "count" | "value1" | "value2" | "done" | "total" | "percent" => I18nValue::String("3"),
            "display" | "formatted" | "doneDisplay" | "totalDisplay" | "inJournal" | "selected"
            | "thoughtsDisplay" | "daysDisplay" => {
                I18nValue::String(if cardinal_override == 1 { "1" } else { "3" })
            }
            "address" => I18nValue::String("192.0.2.10:5015"),
            "path" => I18nValue::String("/tmp/solstone-sample"),
            "folder" => I18nValue::String("FixtureFolder"),
            "agent" => I18nValue::String("Claude Code"),
            "handle" => I18nValue::String("example.invalid"),
            "devices" => I18nValue::String("FixtureDevice"),
            "member" => I18nValue::String("FixtureMember"),
            "missing" | "parts" => I18nValue::String("2, 3"),
            "error" | "errorMessage" | "reason" | "detail" => I18nValue::String("FixtureErr"),
            "sent" => I18nValue::String("12 MB"),
            "size" => I18nValue::String("48 MB"),
            "when" | "age" => I18nValue::String("4m"),
            "name" | "vault" | "device" => I18nValue::String("FixtureVault"),
            "date" | "start" | "end" => I18nValue::String("2026-12-20"),
            "version" => I18nValue::String("2.0.76"),
            "build" => I18nValue::String("FixtureBuild"),
            "os" => I18nValue::String("linux"),
            "osversion" => I18nValue::String("6.12"),
            "arch" => I18nValue::String("x86_64"),
            "spoken" | "paired" => I18nValue::String("FixtureMarkA·FixtureMarkB"),
            "elements" => I18nValue::String("pipewiresrc"),
            "session" => I18nValue::String("3"),
            "answer" => I18nValue::String("FixtureValue"),
            "footer" => I18nValue::String("\n  FixtureValue"),
            "current" => I18nValue::String("300"),
            "progress" => I18nValue::String("2 / 5"),
            "elementsDisplay" => I18nValue::String("pipewiresrc"),
            "ws1" | "ws2" | "ws3" | "ws4" | "ws5" | "ws6" | "ws7" | "ws8" | "ws9" => {
                I18nValue::String(" ")
            }
            _ => I18nValue::String("FixtureValue"),
        },
    }
}

fn collect_menu_labels(items: &[MenuItem<KsniTray>], out: &mut Vec<String>) {
    for item in items {
        match item {
            MenuItem::Standard(s) => out.push(s.label.clone()),
            MenuItem::SubMenu(sub) => {
                out.push(sub.label.clone());
                collect_menu_labels(&sub.submenu, out);
            }
            MenuItem::Checkmark(c) => out.push(c.label.clone()),
            MenuItem::RadioGroup(r) => {
                for opt in &r.options {
                    out.push(opt.label.clone());
                }
            }
            MenuItem::Separator => {}
        }
    }
}

struct FakeDoctor {
    severity: Severity,
}

impl FakeDoctor {
    fn mk(&self, name: &'static str) -> CheckResult {
        CheckResult {
            name,
            severity: self.severity,
            detail: "FixtureDetail".into(),
        }
    }
}

impl DoctorChecks for FakeDoctor {
    fn session_type(&mut self) -> CheckResult {
        self.mk("session type")
    }
    fn desktop_session(&mut self) -> CheckResult {
        self.mk("desktop session")
    }
    fn portal(&mut self) -> CheckResult {
        self.mk("xdg-desktop-portal")
    }
    fn pulse(&mut self) -> CheckResult {
        self.mk("pipewire (pulse)")
    }
    fn gstreamer(&mut self) -> CheckResult {
        self.mk("gstreamer")
    }
    fn x11(&mut self) -> CheckResult {
        self.mk("x11 capture")
    }
    fn systemd(&mut self) -> CheckResult {
        self.mk("systemd --user")
    }
    fn panel_icon(&mut self) -> CheckResult {
        self.mk("panel icon")
    }
    fn windows(&mut self) -> CheckResult {
        self.mk("app windows")
    }
    fn sync_health(&mut self) -> CheckResult {
        self.mk("sync health")
    }
    fn quarantine(&mut self) -> Option<String> {
        format_quarantine_line(&QuarantineStats {
            count: 2,
            oldest_age_seconds: Some(5.0 * 86_400.0),
        })
    }
}

fn snap(mode: Mode, paused: bool, pause_until: Option<f64>) -> StateSnapshot {
    StateSnapshot {
        mode,
        paused,
        segment_open: mode == Mode::Screencast,
        captures_today: 4,
        total_size_mb: 12,
        pause_until,
        segment_start_mono: Some(10.0),
        process_start_mono: 0.0,
        session: Default::default(),
        activity_through_pause: false,
        away: false,
        screen_starting: false,
        screen_start_failure: None,
        screen_retry_seq: 0,
        audio_available: true,
        screen_lock_unseen: None,
    }
}

fn main() {
    let locale = solstone_i18n::locale();
    if locale != solstone_i18n::pseudo::PSEUDO_LOCALE {
        eprintln!(
            "error: expected pseudo-locale {}, got {locale}",
            solstone_i18n::pseudo::PSEUDO_LOCALE
        );
        std::process::exit(2);
    }

    let entries = solstone_i18n::pseudo::catalog_entries();
    let plural_ids = solstone_i18n::pseudo::plural_catalog_ids();
    let mut catalog_all: BTreeMap<String, String> = BTreeMap::new();
    let mut plural_checks: Vec<Json> = Vec::new();

    for (id, args) in &entries {
        let has_cardinal = args.iter().any(|(_, tag)| *tag == 'c');
        let rendered_args: Vec<(&str, I18nValue<'_>)> = args
            .iter()
            .map(|(n, tag)| (n.as_str(), synth_value(n, *tag, 2)))
            .collect();
        let text = solstone_i18n::render(locale, id, &rendered_args);
        catalog_all.insert(id.clone(), text.clone());
        if has_cardinal {
            let one_args: Vec<(&str, I18nValue<'_>)> = args
                .iter()
                .map(|(n, tag)| (n.as_str(), synth_value(n, *tag, 1)))
                .collect();
            let one_text = solstone_i18n::render(locale, id, &one_args);
            plural_checks.push(json!({
                "id": id,
                "one": one_text,
                "other": text,
            }));
        }
    }

    // Pure-Rust presentation surfaces.
    let mut surfaces: BTreeMap<String, Vec<String>> = BTreeMap::new();

    let all_tiles = [
        TileId::Screen,
        TileId::Audio,
        TileId::Terminal,
        TileId::Browsers,
        TileId::Obsidian,
        TileId::Screenshots,
        TileId::Folders,
        TileId::ClaudeCode,
        TileId::Codex,
        TileId::Import,
    ];
    let mut shell_strings = Vec::new();
    for word in [
        StateWord::On,
        StateWord::Off,
        StateWord::Paused,
        StateWord::Checking,
        StateWord::SettingUp,
        StateWord::ReadyToSetUp,
        StateWord::NeedsAttention,
        StateWord::NotRunning,
        StateWord::Unavailable,
    ] {
        shell_strings.push(shell_model::state_label(word).to_owned());
    }
    for tile in all_tiles {
        shell_strings.push(shell_model::tile_name(tile).to_owned());
        shell_strings.push(shell_model::attention_label(tile));
    }
    for sub in [
        ScreenSub::None,
        ScreenSub::WithAudioAndActivity,
        ScreenSub::WithAudio,
        ScreenSub::WithActivityOnly,
        ScreenSub::ActivityStillOn,
        ScreenSub::ActivityFailed,
        ScreenSub::MissingPlugin,
        ScreenSub::SharingNotAllowed,
        ScreenSub::StartFailed,
        ScreenSub::DesktopUnreachable,
        ScreenSub::LoginUnavailable,
    ] {
        if let Some(label) = shell_model::screen_sub_label(sub) {
            shell_strings.push(label.to_owned());
        }
    }
    for pause in [
        PauseLeft::Seconds(30),
        PauseLeft::Seconds(60),
        PauseLeft::Seconds(300),
        PauseLeft::UntilResume,
    ] {
        shell_strings.push(shell_model::pause_line(pause));
    }
    for waiting in [None, Some(0), Some(1), Some(4)] {
        shell_strings.push(shell_model::offline_line(waiting));
    }
    for count in [1_u64, 3] {
        shell_strings.push(shell_model::agent_session_waiting_label(count));
    }
    for hour in [8, 14, 20] {
        shell_strings.push(shell_model::greeting(hour).to_owned());
    }
    shell_strings.push(shell_model::intake_unreadable().to_owned());
    if let Some(sub) = shell_model::browsers_subline(&["chrome", "edge", "firefox"]) {
        shell_strings.push(sub);
    }
    let bh = BrowserHost {
        updated_at_ms: Some(1_000),
        now_ms: 2_000,
        seen_report: true,
        room_full: true,
        capture_paused: false,
        configured: true,
        daemon_answering: true,
        stale_grace_elapsed: false,
    };
    if let Some(r) = shell_model::browser_host_reason(bh) {
        shell_strings.push(r.to_owned());
    }
    if let Some(r) = shell_model::browser_detail_reason(bh) {
        shell_strings.push(r.to_owned());
    }
    let _ = AgentSessionId::ClaudeCode;
    surfaces.insert("shell_model".into(), shell_strings);

    // Tray menus & tooltips across states.
    let mut tray_strings = Vec::new();
    let base_health = derive_health(&SyncFacts::default(), 1_000.0, 600.0);
    let mut err_facts = SyncFacts::default();
    err_facts.last_error_class = Some(ErrorType::Auth);
    let err_health = derive_health(&err_facts, 1_000.0, 600.0);
    let mut offline_facts = SyncFacts::default();
    offline_facts.last_successful_contact = Some(100.0);
    offline_facts.pending_confirmed = Some(3);
    let offline_health = derive_health(&offline_facts, 1_000.0, 600.0);
    let mut attn_snap = snap(Mode::Idle, false, None);
    attn_snap.screen_start_failure = Some(ScreenStartFailure {
        kind: ScreenStartFailureKind::PortalDeclined,
        consecutive_failures: 1,
    });
    for (s, h, now) in [
        (snap(Mode::Screencast, false, None), &base_health, 100.0),
        (snap(Mode::Idle, true, Some(159.0)), &base_health, 100.0),
        (snap(Mode::Idle, true, Some(400.0)), &base_health, 100.0),
        (snap(Mode::Idle, true, None), &base_health, 100.0),
        (snap(Mode::Screencast, false, None), &offline_health, 100.0),
        (snap(Mode::Screencast, false, None), &err_health, 100.0),
        (attn_snap, &offline_health, 100.0),
    ] {
        let mut model = tray_model::build_with_open_journal(&s, now, h, true);
        model.set_attention_sources(all_tiles.to_vec(), h);
        let (tx, _rx) = mpsc::channel();
        let tray = KsniTray {
            model,
            commands: tx,
            watcher: None,
        };
        tray_strings.push(tray.title());
        let tip = tray.tool_tip();
        tray_strings.push(tip.title);
        tray_strings.push(tip.description);
        collect_menu_labels(&tray.menu(), &mut tray_strings);
    }
    surfaces.insert("tray".into(), tray_strings);

    // About block.
    let host = HostFacts {
        os: "linux".into(),
        os_version: "6.12".into(),
        arch: "x86_64".into(),
    };
    let unknown_about = AboutBlock::unknown(host.clone());
    let saved = solstone_linux::sync_health::PairedJournalVersion {
        identity_key: "k".into(),
        version: "2.0.76".into(),
        name: None,
        observed_at: 1_000.0,
        about: Some(About {
            protocol_version: 1,
            version: "2.0.76".into(),
            build: Some("FixtureBuild".into()),
            os: "linux".into(),
            os_version: "6.12".into(),
            arch: "x86_64".into(),
            about: "FixtureJournalAbout 2.0.76 (FixtureBuild) · linux 6.12 · x86_64".into(),
        }),
        about_observed_at: Some(1_000.0),
    };
    let known_about = AboutBlock::from_version(host, Some(&saved), false, 1_300);
    surfaces.insert("about".into(), vec![unknown_about.text, known_about.text]);

    // Browser status lines using an isolated synthetic temp dir.
    if let Ok(temp) = tempfile::tempdir() {
        let lines = browser_status::status_lines_for_pairing(temp.path(), 2_000, None, None);
        surfaces.insert("browser_status".into(), lines);
    }

    // Panel icon offer and results.
    let mut panel_strings = vec![
        panel_icon::offer_summary().to_owned(),
        panel_icon::offer_body().to_owned(),
        panel_icon::offer_label_set_up().to_owned(),
        panel_icon::offer_label_later().to_owned(),
        panel_icon::offer_label_dismiss().to_owned(),
    ];
    for outcome in [
        SetupOutcome::Installed,
        SetupOutcome::AcceptedNotYetRunning,
        SetupOutcome::NeedsRelogin,
        SetupOutcome::Failed("FixtureErr".into()),
    ] {
        if let Some(body) = panel_icon::offer_result_body(&outcome) {
            panel_strings.push(body);
        }
    }
    surfaces.insert("panel_icon".into(), panel_strings);

    // Notices & copy helpers.
    let notice_strings = [
        notices::COPY_OFFLINE,
        notices::COPY_UNSUPPORTED,
        notices::COPY_API_ONLY,
        notices::COPY_LOCKED,
        notices::COPY_DENIED,
    ]
    .into_iter()
    .map(|id| solstone_i18n::render(locale, id, &[]))
    .collect();
    surfaces.insert("notices".into(), notice_strings);

    let copy_helpers = vec![
        copy::plural_copy(PluralKey::Attention, 1, "1"),
        copy::plural_copy(PluralKey::Attention, 3, "3"),
        copy::plural_copy(PluralKey::OmittedBytes, 1, "1"),
        copy::plural_copy(PluralKey::OmittedBytes, 3, "3"),
        copy::value_copy(ValueKey::Waiting, "3"),
        copy::value_copy(ValueKey::LastDelivery, "4m"),
        copy::value_copy(ValueKey::Version, "2.0.76"),
        copy::unknown_journal_seen_at("192.0.2.10:5015"),
        copy::unknown_journal_body_direct("192.0.2.10:5015"),
        copy::folders::mount_confirm_body(0, "0 MB"),
        copy::folders::mount_confirm_body(1, "4 MB"),
        copy::folders::mount_confirm_body(3, "12 MB"),
        copy::folders::cant_read(1),
        copy::folders::cant_read(3),
        copy::folders::photos_status(2, 1),
        copy::folders::photos_status(2, 4),
    ];
    surfaces.insert("copy_helpers".into(), copy_helpers);

    // Doctor summary + quarantine output.
    let mut doctor_buf = Vec::new();
    let _ = doctor::run_doctor(
        &mut FakeDoctor {
            severity: Severity::Warn,
        },
        &mut doctor_buf,
    );
    let doctor_lines: Vec<String> = String::from_utf8_lossy(&doctor_buf)
        .lines()
        .map(str::to_owned)
        .collect();
    surfaces.insert("doctor".into(), doctor_lines);

    // Takeout photos tile signals.
    let mut takeout_strings = Vec::new();
    for raw in [
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"hashing","done":1,"total":1}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"scanning","stage":"hashing","done":2,"total":5}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"selection","ready_to_review":true}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"transferring","sent":1,"total":3,"paused":true}}"#,
        r#"{"service_available":true,"availability":"ready","phase":{"kind":"failed","input_kind":"archives","has_tgz":false,"reason":"corrupt_archive","can_retry":false}}"#,
    ] {
        let doc = takeout_photos_model::parse_state(raw);
        if let Some(sig) = takeout_photos_model::tile_signal(&doc) {
            takeout_strings.push(solstone_i18n::render(locale, sig.word_key, &[]));
            if !sig.subline_key.is_empty() {
                let args = match (sig.done_count, sig.total_count) {
                    (Some(done), Some(total)) => {
                        let d = done.to_string();
                        let t = total.to_string();
                        solstone_i18n::cardinal(
                            sig.subline_key,
                            total as i64,
                            &[
                                ("doneDisplay", I18nValue::String(&d)),
                                ("totalDisplay", I18nValue::String(&t)),
                            ],
                        )
                    }
                    _ => solstone_i18n::render(locale, sig.subline_key, &[]),
                };
                takeout_strings.push(args);
            }
        }
    }
    surfaces.insert("takeout_photos_model".into(), takeout_strings);

    let output = json!({
        "meta": {
            "locale": locale,
            "catalog_count": entries.len(),
            "plural_count": plural_ids.len(),
            "plural_checked": plural_checks.len(),
        },
        "catalog_all": catalog_all,
        "plural_checks": plural_checks,
        "surfaces": surfaces,
    });
    println!(
        "{}",
        serde_json::to_string(&output).expect("serialize JSON")
    );
}
