// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use serde_json::json;

const TILE_A: &str = "tl_0123456789abcdef01234567";
const TILE_B: &str = "tl_76543210fedcba9876543210";

fn base32_lower(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn raw_cid(bytes: &[u8]) -> String {
    let mut prefixed = vec![0x01, 0x55, 0x12, 0x20];
    prefixed.extend_from_slice(&Sha256::digest(bytes));
    format!("b{}", base32_lower(&prefixed))
}

const MANIFEST: &str = "bafyreigh2akiscaildcqabsyg3dfr6chu3fgpregiymsck7e7aqa4s52zy";
const MANIFEST_2: &str = "bafyreidfr6chu3fgpregiymsck7e7aqa4s52zyigh2akiscaildcqabsyg3";

fn package(tile_id: &str, manifest: &str, files: &[(&str, &[u8])]) -> serde_json::Value {
    json!({
        "tile_id": tile_id,
        "manifest_cid": manifest,
        "name": "who i talked with",
        "origin": {"kind": "agent", "label": "Claude"},
        "resources": files.iter().map(|(path, bytes)| json!({
            "path": path,
            "cid": raw_cid(bytes),
            "size": bytes.len(),
            "content_type": "text/html",
            "headers": {"Content-Security-Policy": "img-src 'none'"},
        })).collect::<Vec<_>>(),
    })
}

// ---------------------------------------------------------------------------
// answers, locks and checks

#[test]
fn answers_have_the_bridge_shape() {
    assert_eq!(Answer::Opened.json(), r#"{"status":"opened"}"#);
    assert_eq!(
        Answer::Unsupported(Some("platform_gate")).json(),
        r#"{"reason":"platform_gate","status":"unsupported"}"#
    );
    assert_eq!(
        Answer::Unavailable("busy").json(),
        r#"{"reason":"busy","status":"unavailable"}"#
    );
    assert!(answer_is_handled(&Answer::Opened.json()));
    assert!(answer_is_handled(&Answer::Unavailable("locked").json()));
    assert!(answer_is_handled(
        &Answer::Unsupported(Some("platform_gate")).json()
    ));
    assert!(!answer_is_handled(&Answer::Unsupported(None).json()));
    assert!(!answer_is_handled("not json"));
}

#[test]
fn locks_let_only_the_right_entries_through() {
    let off = LockRevision::Value(json!("off"));
    let value = LockRevision::Value(json!("0123456789abcdef0123456789abcdef"));
    for entry in [Entry::Card, Entry::Link] {
        assert!(lock_allows(entry, &off));
        assert!(!lock_allows(entry, &value));
        assert!(!lock_allows(entry, &LockRevision::Null));
        assert!(!lock_allows(entry, &LockRevision::Absent));
    }
    assert!(lock_allows(Entry::Dashboard, &off));
    assert!(lock_allows(Entry::Dashboard, &value));
    for invalid in [json!(""), json!(true), json!(12), json!({})] {
        assert!(!lock_allows(
            Entry::Dashboard,
            &LockRevision::Value(invalid)
        ));
    }
    assert!(!lock_allows(Entry::Dashboard, &LockRevision::Null));
    assert!(!lock_allows(Entry::Dashboard, &LockRevision::Absent));
}

#[test]
fn failures_before_the_window_map_to_one_answer_and_one_line() {
    assert_eq!(api_stop(&TilesApiOutcome::Transport), Stop::Offline);
    assert_eq!(
        api_stop(&TilesApiOutcome::Rejected {
            status: 429,
            reason_code: Some("session_limit".into())
        }),
        Stop::Busy
    );
    for other in [
        TilesApiOutcome::Forbidden,
        TilesApiOutcome::Invalid,
        TilesApiOutcome::Rejected {
            status: 404,
            reason_code: Some("tile_not_found".into()),
        },
        TilesApiOutcome::Rejected {
            status: 503,
            reason_code: None,
        },
    ] {
        assert_eq!(api_stop(&other), Stop::NotAvailable);
    }
    assert_eq!(Stop::Busy.answer(), Answer::Unavailable("busy"));
    assert_eq!(Stop::Busy.notice(), Some(Notice::Busy));
    assert_eq!(
        Stop::Offline.answer(),
        Answer::Unavailable("journal_offline")
    );
    assert_eq!(Stop::NotAvailable.notice(), Some(Notice::Closed));
    assert_eq!(
        Stop::CantOpenHere.answer(),
        Answer::Unsupported(Some("platform_gate"))
    );
    assert_eq!(Stop::Gone.notice(), None);
}

#[test]
fn a_package_is_checked_before_any_byte_is_fetched() {
    let body = |v: serde_json::Value| serde_json::to_vec(&v).unwrap();
    let ok = parse_package(TILE_A, &body(package(TILE_A, MANIFEST, &[("/", b"<p>")]))).unwrap();
    assert_eq!(ok.name, "who i talked with");
    assert_eq!(ok.resources[0].csp.as_deref(), Some("img-src 'none'"));
    assert!(matches!(ok.origin, Some(PinOrigin::Agent { .. })));

    // Another tile's package, or none of its files.
    assert_eq!(
        parse_package(TILE_B, &body(package(TILE_A, MANIFEST, &[("/a", b"x")]))).unwrap_err(),
        PackageError::Shape
    );
    assert_eq!(
        parse_package(TILE_A, &body(package(TILE_A, MANIFEST, &[]))).unwrap_err(),
        PackageError::Bounds
    );
    // A file over the bound.
    let mut big = package(TILE_A, MANIFEST, &[("/a", b"x")]);
    big["resources"][0]["size"] = json!(MAX_ASSET + 1);
    assert_eq!(
        parse_package(TILE_A, &body(big)).unwrap_err(),
        PackageError::Bounds
    );
    // Not a raw-codec CID, a repeated path, a control byte in a path.
    let mut dag = package(TILE_A, MANIFEST, &[("/a", b"x")]);
    dag["resources"][0]["cid"] = json!(MANIFEST);
    assert_eq!(
        parse_package(TILE_A, &body(dag)).unwrap_err(),
        PackageError::Shape
    );
    assert_eq!(
        parse_package(
            TILE_A,
            &body(package(TILE_A, MANIFEST, &[("/a", b"x"), ("/a", b"y")]))
        )
        .unwrap_err(),
        PackageError::Shape
    );
    assert_eq!(
        parse_package(TILE_A, &body(package(TILE_A, MANIFEST, &[("a\nb", b"x")]))).unwrap_err(),
        PackageError::Shape
    );
    // An origin shape we don't know never stops the tile.
    let mut odd = package(TILE_A, MANIFEST, &[("/a", b"x")]);
    odd["origin"] = json!({"kind": "something_new"});
    assert!(parse_package(TILE_A, &body(odd)).unwrap().origin.is_none());
    // Paths and policies the window would refuse are refused here, before
    // a byte is fetched.
    for bad in [
        "a",
        "/a/../b",
        "/a//b",
        "/.well-known/web-tiles/data.js",
        "/.well-known/web-tiles/solstone.js",
        "/a b",
        "/é",
    ] {
        assert_eq!(
            parse_package(TILE_A, &body(package(TILE_A, MANIFEST, &[(bad, b"x")]))).unwrap_err(),
            PackageError::Shape,
            "{bad}"
        );
    }
    let mut reporting = package(TILE_A, MANIFEST, &[("/", b"x")]);
    reporting["resources"][0]["headers"] =
        json!({"content-security-policy": "img-src 'none'; report-uri /r"});
    assert!(
        parse_package(TILE_A, &body(reporting)).unwrap().resources[0]
            .csp
            .is_none()
    );
    // The bar's name: bidi, zero-width and other invisible marks go; a name
    // left empty is refused.
    let mut tricky = package(TILE_A, MANIFEST, &[("/", b"x")]);
    tricky["name"] = json!("\u{202E}lanruoj\u{200B} ok");
    tricky["short_name"] = json!(null);
    assert_eq!(
        parse_package(TILE_A, &body(tricky)).unwrap().name,
        "lanruoj ok"
    );
    let mut blank = package(TILE_A, MANIFEST, &[("/", b"x")]);
    blank["name"] = json!("\u{2066}\u{3164}\u{FE0F}\u{E0041}\u{2069} ");
    blank["short_name"] = json!("\u{200B}\u{115F}");
    assert_eq!(
        parse_package(TILE_A, &body(blank)).unwrap_err(),
        PackageError::Shape
    );
}

#[test]
fn a_locked_tile_goes_once_its_deadline_passes() {
    // The deadline is the last input plus the interval; the clock is the
    // caller's, so any instant can be checked.
    let start = tokio::time::Instant::now();
    let deadline = start + Duration::from_secs(60);
    assert!(!idle_expired(deadline, start));
    assert!(!idle_expired(deadline, start + Duration::from_secs(59)));
    assert!(idle_expired(deadline, start + Duration::from_secs(60)));
    assert!(idle_expired(deadline, start + Duration::from_secs(3600)));
    assert_eq!(LOCKED_IDLE, Duration::from_secs(60));
}

#[test]
fn a_read_answer_never_carries_host_action_to_the_tile() {
    let ok = |v: serde_json::Value| TilesApiOutcome::Ok {
        body: serde_json::to_vec(&v).unwrap(),
    };
    let (answer, record) = read_answer(&ok(json!({
        "tile_reply": {"rows": [1]},
        "host_action": {"kind": "open_record", "dashboard_path": "/app/entities/x?y=1#z"},
    })));
    assert_eq!(answer, ReadAnswer::Reply(br#"{"rows":[1]}"#.to_vec()));
    assert_eq!(record.as_deref(), Some("/app/entities/x?y=1#z"));
    for bad in [
        "https://evil.example/",
        "//evil",
        "/app/../settings",
        "/app/x?u=http://e",
    ] {
        let (_, record) = read_answer(&ok(json!({
            "tile_reply": {},
            "host_action": {"kind": "open_record", "dashboard_path": bad},
        })));
        assert_eq!(record, None, "{bad}");
    }
    assert_eq!(
        read_answer(&TilesApiOutcome::Rejected {
            status: 404,
            reason_code: Some("session_not_found".into())
        })
        .0,
        ReadAnswer::SessionGone
    );
    assert_eq!(
        read_answer(&TilesApiOutcome::Rejected {
            status: 503,
            reason_code: Some("store_unavailable".into())
        })
        .0,
        ReadAnswer::Error("unavailable")
    );
    assert_eq!(
        read_answer(&TilesApiOutcome::Transport).0,
        ReadAnswer::Error("unavailable")
    );
    assert_eq!(
        read_answer(&ok(json!({"other": 1}))).0,
        ReadAnswer::Error("denied")
    );
    let action = json!({"kind":"open_record","dashboard_path":"/app/entities/x"});
    assert_eq!(read_answer(&ok(json!({"host_action":action}))).1, None);
    let huge = "x".repeat(MAX_TILE_JSON + 1);
    assert_eq!(
        read_answer(&ok(json!({"host_action":action, "tile_reply": huge}))).1,
        None
    );
    assert_eq!(
        read_answer(&ok(json!({"tile_reply": huge}))).0,
        ReadAnswer::Error("denied")
    );
}

#[test]
fn record_paths_are_journal_paths_only() {
    for ok in [
        "/app/",
        "/app/entities/abc",
        "/app/x/y?q=1&r=2",
        "/app/x#frag",
        "/app/a.b~c-d_e",
    ] {
        assert!(valid_tile_record_path(ok), "{ok}");
    }
    for bad in [
        "",
        "/",
        "/apps/x",
        "app/x",
        "/app//x",
        "/app/./x",
        "/app/../x",
        "/app/x\\y",
        "/app/x y",
        "/app/x\n",
        "/app/x?a=javascript:1",
        "/app/x#a#b",
        "/app/é",
    ] {
        assert!(!valid_tile_record_path(bad), "{bad:?}");
    }
    assert!(!valid_tile_record_path(&format!(
        "/app/{}",
        "a".repeat(MAX_RECORD_PATH)
    )));
}

#[test]
fn expiry_reopens_only_an_unchanged_unlocked_tile() {
    let on = |lock: LockRevision| crate::tiles::StatusReading {
        availability: Availability::On { rev: "r".into() },
        lock_revision: lock,
        tiles_advertised: true,
    };
    let off = LockRevision::Value(json!("off"));
    let value = LockRevision::Value(json!("0123456789abcdef0123456789abcdef"));
    let same = TilesApiOutcome::Ok {
        body: serde_json::to_vec(&package(TILE_A, MANIFEST, &[("/a", b"x")])).unwrap(),
    };
    let changed = TilesApiOutcome::Ok {
        body: serde_json::to_vec(&package(TILE_A, MANIFEST_2, &[("/a", b"x")])).unwrap(),
    };
    let gone = TilesApiOutcome::Rejected {
        status: 404,
        reason_code: Some("tile_not_found".into()),
    };
    let judge = |lock: &LockRevision, status: Option<&crate::tiles::StatusReading>, p| {
        judge_expiry(lock, MANIFEST, status, p, TILE_A)
    };
    assert_eq!(judge(&off, Some(&on(off.clone())), &same), Expiry::Reopen);
    assert_eq!(
        judge(&off, Some(&on(off.clone())), &changed),
        Expiry::CloseWith(Notice::Closed)
    );
    assert_eq!(
        judge(&off, Some(&on(off.clone())), &gone),
        Expiry::CloseWith(Notice::Closed)
    );
    assert_eq!(
        judge(&off, Some(&on(off.clone())), &TilesApiOutcome::Transport),
        Expiry::CloseWith(Notice::Offline)
    );
    assert_eq!(judge(&off, None, &same), Expiry::CloseWith(Notice::Offline));
    // The lock moved, or went unreadable, or tiles went off: silently.
    assert_eq!(
        judge(&off, Some(&on(value.clone())), &same),
        Expiry::CloseSilently
    );
    assert_eq!(
        judge(&off, Some(&on(LockRevision::Null)), &same),
        Expiry::CloseSilently
    );
    let tiles_off = crate::tiles::StatusReading {
        availability: Availability::Off,
        lock_revision: off.clone(),
        tiles_advertised: false,
    };
    assert_eq!(judge(&off, Some(&tiles_off), &same), Expiry::CloseSilently);
    // Opened behind the dashboard's lock: never reopened on Linux (D5).
    assert_eq!(
        judge(&value, Some(&on(value.clone())), &same),
        Expiry::CloseSilently
    );
}

#[test]
fn base64_matches_glib() {
    for sample in [
        &b""[..],
        b"f",
        b"fo",
        b"foo",
        b"foob",
        b"fooba",
        b"foobar",
        &[0, 255, 7],
    ] {
        assert_eq!(b64_decode(&b64_encode(sample)).as_deref(), Some(sample));
    }
    assert_eq!(b64_encode(b"foob"), "Zm9vYg==");
    for bad in ["Zm9", "Zm9v=g==", "Zm=v", "Z===", "Zm9v!A=="] {
        assert_eq!(b64_decode(bad), None, "{bad}");
    }
}

#[tokio::test]
async fn an_over_long_window_line_ends_the_channel() {
    let long = format!("data 1 {}\nnext\n", "A".repeat(MAX_HELPER_LINE + 1));
    let mut reader = BufReader::new(long.as_bytes());
    assert!(
        read_bounded_line(&mut reader, MAX_HELPER_LINE)
            .await
            .is_err()
    );
    let mut reader = BufReader::new(&b"sealed\nopened"[..]);
    assert_eq!(
        read_bounded_line(&mut reader, MAX_HELPER_LINE)
            .await
            .unwrap()
            .as_deref(),
        Some("sealed")
    );
    // A last line with no newline is a broken channel, not a word.
    assert!(
        read_bounded_line(&mut reader, MAX_HELPER_LINE)
            .await
            .is_err()
    );
}

#[test]
fn package_check_verdict_matches_contract() {
    let tile_a = "tl_0123456789abcdef01234567";
    let cid1 = "bafyreiaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let cid2 = "bafyreibbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    assert_eq!(
        package_check_verdict(&TilesApiOutcome::Forbidden, tile_a, cid1),
        PollVerdict::LockClose
    );
    assert_eq!(
        package_check_verdict(
            &TilesApiOutcome::Rejected {
                status: 404,
                reason_code: Some("tile_not_found".into()),
            },
            tile_a,
            cid1
        ),
        PollVerdict::Changed
    );
    assert_eq!(
        package_check_verdict(
            &TilesApiOutcome::Rejected {
                status: 409,
                reason_code: Some("invalid_state".into()),
            },
            tile_a,
            cid1
        ),
        PollVerdict::Changed
    );
    assert_eq!(
        package_check_verdict(
            &TilesApiOutcome::Ok {
                body: format!(r#"{{"tile_id":"{tile_a}","manifest_cid":"{cid2}"}}"#).into_bytes(),
            },
            tile_a,
            cid1
        ),
        PollVerdict::Changed
    );
    for benign in [
        TilesApiOutcome::Ok {
            body: format!(r#"{{"tile_id":"{tile_a}","manifest_cid":"{cid1}"}}"#).into_bytes(),
        },
        TilesApiOutcome::Rejected {
            status: 404,
            reason_code: None,
        },
        TilesApiOutcome::Rejected {
            status: 404,
            reason_code: Some("invalid_state".into()),
        },
        TilesApiOutcome::Rejected {
            status: 409,
            reason_code: Some("tile_not_found".into()),
        },
        TilesApiOutcome::Rejected {
            status: 503,
            reason_code: None,
        },
        TilesApiOutcome::Transport,
        TilesApiOutcome::Ok {
            body: b"not json".to_vec(),
        },
        TilesApiOutcome::Ok {
            body: format!(r#"{{"tile_id":"{tile_a}","manifest_cid":""}}"#).into_bytes(),
        },
        TilesApiOutcome::Ok {
            body: format!(r#"{{"tile_id":"{tile_a}","manifest_cid":" "}}"#).into_bytes(),
        },
        TilesApiOutcome::Ok {
            body: format!(r#"{{"tile_id":"tl_ffffffffffffffffffffffff","manifest_cid":"{cid2}"}}"#)
                .into_bytes(),
        },
    ] {
        assert_eq!(
            package_check_verdict(&benign, tile_a, cid1),
            PollVerdict::Keep,
            "expected Keep for {benign:?}"
        );
    }
    assert_eq!(parse_data_id("data 42 e30="), Some(42));
    assert_eq!(parse_data_id("failed boom"), None);
    assert_eq!(parse_data_id("opened"), None);
    assert_eq!(parse_data_id("data nope e30="), None);
}

#[test]
fn system_launcher_command_and_spawn_offload_blocking_work_off_two_worker_runtime() {
    use std::sync::mpsc as std_mpsc;

    struct BlockingLauncher {
        entered: std_mpsc::Sender<()>,
        release: Mutex<std_mpsc::Receiver<()>>,
    }

    impl Launcher for BlockingLauncher {
        fn check(&self) -> BoxFuture<'_, Result<(), Obstacle>> {
            Box::pin(async { Ok(()) })
        }

        fn spawn(&self) -> io::Result<HelperIo> {
            let _ = self.entered.send(());
            let _ = self
                .release
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(10));
            let (app_write, _test_read) = tokio::io::duplex(64);
            let (_test_write, app_read) = tokio::io::duplex(64);
            Ok(HelperIo {
                input: Box::pin(app_write),
                output: Box::pin(BufReader::new(app_read)),
                child: None,
            })
        }
    }

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();

    // Part A: hold 2 concurrent `SystemLauncher::command_with_env_async` probes on a
    // 2-worker runtime; probe from outside Tokio's timer driver so starvation fails cleanly.
    let (entered_tx, entered_rx) = std_mpsc::channel();
    let (rel1_tx, rel1_rx) = std_mpsc::channel();
    let (rel2_tx, rel2_rx) = std_mpsc::channel();
    let e1 = entered_tx.clone();
    let e2 = entered_tx;
    let t1 = rt.spawn(SystemLauncher::command_with_env_async(move || {
        let _ = e1.send(());
        let _ = rel1_rx.recv_timeout(Duration::from_secs(10));
        Vec::new()
    }));
    let t2 = rt.spawn(SystemLauncher::command_with_env_async(move || {
        let _ = e2.send(());
        let _ = rel2_rx.recv_timeout(Duration::from_secs(10));
        Vec::new()
    }));
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (probe_tx, probe_rx) = std_mpsc::channel();
    rt.spawn(async move {
        let _ = probe_tx.send(());
    });
    let probe_result = probe_rx.recv_timeout(Duration::from_secs(2));
    let _ = rel1_tx.send(());
    let _ = rel2_tx.send(());
    probe_result.expect("async workers were starved by command_with_env_async");
    rt.block_on(async {
        t1.await.unwrap().unwrap();
        t2.await.unwrap().unwrap();
    });

    // Part B: hold 2 concurrent `spawn_launcher` calls on a 2-worker runtime; probe from
    // outside Tokio's timer driver so starvation fails cleanly.
    let (s_entered_tx, s_entered_rx) = std_mpsc::channel();
    let (s_rel1_tx, s_rel1_rx) = std_mpsc::channel();
    let (s_rel2_tx, s_rel2_rx) = std_mpsc::channel();
    let l1: Arc<dyn Launcher> = Arc::new(BlockingLauncher {
        entered: s_entered_tx.clone(),
        release: Mutex::new(s_rel1_rx),
    });
    let l2: Arc<dyn Launcher> = Arc::new(BlockingLauncher {
        entered: s_entered_tx,
        release: Mutex::new(s_rel2_rx),
    });
    let st1 = rt.spawn(spawn_launcher(l1));
    let st2 = rt.spawn(spawn_launcher(l2));
    s_entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    s_entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (s_probe_tx, s_probe_rx) = std_mpsc::channel();
    rt.spawn(async move {
        let _ = s_probe_tx.send(());
    });
    let s_probe_result = s_probe_rx.recv_timeout(Duration::from_secs(2));
    let _ = s_rel1_tx.send(());
    let _ = s_rel2_tx.send(());
    s_probe_result.expect("async workers were starved by spawn_launcher");
    rt.block_on(async {
        st1.await.unwrap().unwrap();
        st2.await.unwrap().unwrap();
    });
}

// ---------------------------------------------------------------------------
// the whole open, against a fake journal and a fake window

#[cfg(feature = "full-tests")]
mod live {
    use super::*;
    use crate::config::Config;
    use crate::private_link::start_private_link_for_test;
    use crate::private_link_test_peer::{PeerRequest, PeerResponse, PrivateLinkPeer};
    use crate::test_support::MutableClock;
    use std::collections::VecDeque;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, DuplexStream};

    const STATUS: &str = "/api/system/status";
    const REV: &str = "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";
    const SID: &str = "ts_0123456789abcdef0123456789abcdef";
    const SID_2: &str = "ts_fedcba9876543210fedcba9876543210";
    const PAGE: &[u8] = b"<!doctype html><p>hello</p>";

    /// What the fake journal answers, changed by each test as it goes.
    struct Journal {
        lock: serde_json::Value,
        tiles_on: bool,
        manifest: &'static str,
        session_status: u16,
        sessions: VecDeque<&'static str>,
        /// Answers to `data`, in order; when empty, an echo.
        data: VecDeque<(u16, serde_json::Value)>,
    }

    impl Default for Journal {
        fn default() -> Self {
            Self {
                lock: json!("off"),
                tiles_on: true,
                manifest: MANIFEST,
                session_status: 200,
                sessions: VecDeque::from([SID, SID_2]),
                data: VecDeque::new(),
            }
        }
    }

    fn respond(journal: &Mutex<Journal>, request: &PeerRequest) -> Option<PeerResponse> {
        let mut j = journal.lock().unwrap();
        let reply = |status: u16, v: serde_json::Value| {
            Some(PeerResponse::plain(status, serde_json::to_vec(&v).unwrap()))
        };
        let path = request.path.as_str();
        if path == STATUS {
            let mut status = json!({"capabilities": ["shared_sources"]});
            if j.tiles_on {
                status = json!({
                    "capabilities": ["shared_sources", "tiles"],
                    "tiles_pins_rev": REV,
                    "dashboard_lock_revision": j.lock,
                });
            }
            return reply(200, status);
        }
        if path == "/app/tiles/api/pins" {
            return reply(200, json!({"pins_rev": REV, "items": []}));
        }
        if let Some(rest) = path.strip_prefix("/app/tiles/api/tiles/") {
            let tile = rest.strip_suffix("/package")?;
            return reply(200, package(tile, j.manifest, &[("/", PAGE)]));
        }
        if path.starts_with("/app/tiles/api/blobs/") {
            return Some(PeerResponse::plain(200, PAGE.to_vec()));
        }
        if path == "/app/tiles/api/sessions/open" {
            if j.session_status != 200 {
                let code = if j.session_status == 429 {
                    "session_limit"
                } else {
                    "x"
                };
                return reply(
                    j.session_status,
                    json!({"error": "x", "reason_code": code, "detail": "x"}),
                );
            }
            let sid = j.sessions.pop_front().unwrap_or(SID_2);
            return reply(
                200,
                json!({"session_id": sid, "tile_id": TILE_A, "manifest_cid": j.manifest,
                       "ready": {"hello": true}}),
            );
        }
        if path.ends_with("/data") {
            return match j.data.pop_front() {
                // 599: the journal never answers.
                Some((599, _)) => Some(
                    PeerResponse::plain(200, b"{}".to_vec())
                        .with_nonblocking_gate(Arc::new(AtomicBool::new(false))),
                ),
                Some((status, body)) => reply(status, body),
                None => {
                    let sent: serde_json::Value = serde_json::from_slice(&request.body).ok()?;
                    reply(200, json!({"tile_reply": {"echo": sent}}))
                }
            };
        }
        if path.ends_with("/close") {
            return reply(200, json!({}));
        }
        None
    }

    #[derive(Default)]
    struct FakeDesk {
        notices: Mutex<Vec<Notice>>,
        notified: tokio::sync::Notify,
        opened: Mutex<Vec<String>>,
        hold_records: AtomicBool,
        pending: Mutex<Vec<RecordDestination>>,
    }

    impl Desk for FakeDesk {
        fn notify(&self, notice: Notice) {
            self.notices.lock().unwrap().push(notice);
            self.notified.notify_one();
        }
        fn open_record(&self, destination: RecordDestination) {
            if self.hold_records.load(Ordering::SeqCst) {
                self.pending.lock().unwrap().push(destination);
            } else if let Some(path) = destination() {
                self.open_journal(path);
            }
        }

        fn open_journal(&self, path: String) {
            self.opened.lock().unwrap().push(path);
        }
    }

    /// The test's end of one window.
    struct FakeWindow {
        from_app: tokio::io::Lines<BufReader<DuplexStream>>,
        to_app: DuplexStream,
    }

    impl FakeWindow {
        async fn say(&mut self, line: &str) {
            self.to_app
                .write_all(format!("{line}\n").as_bytes())
                .await
                .unwrap();
        }

        /// Lines from the app up to and including the first starting `verb`.
        async fn until(&mut self, verb: &str) -> Vec<String> {
            let mut seen = Vec::new();
            loop {
                let line = tokio::time::timeout(Duration::from_secs(20), self.from_app.next_line())
                    .await
                    .unwrap_or_else(|_| panic!("no {verb} after {seen:?}"))
                    .unwrap()
                    .unwrap_or_else(|| panic!("window ended before {verb}: {seen:?}"));
                let done = line.split(' ').next() == Some(verb);
                seen.push(line);
                if done {
                    return seen;
                }
            }
        }

        /// The app ended this window: its input closed.
        async fn ended(&mut self) -> Vec<String> {
            let mut seen = Vec::new();
            loop {
                match tokio::time::timeout(Duration::from_secs(20), self.from_app.next_line())
                    .await
                    .expect("the window should end")
                {
                    Ok(Some(line)) => seen.push(line),
                    _ => return seen,
                }
            }
        }

        /// Seal, then answer the loading window and the shown tile.
        async fn open(&mut self) -> Vec<String> {
            self.say("sealed").await;
            let seen = self.until("show").await;
            self.say("opened").await;
            self.until("ready").await;
            seen
        }
    }

    struct FakeLauncher {
        check: Mutex<Result<(), Obstacle>>,
        spawned: Mutex<Option<mpsc::UnboundedSender<FakeWindow>>>,
        count: AtomicU64,
    }

    impl Launcher for FakeLauncher {
        fn check(&self) -> BoxFuture<'_, Result<(), Obstacle>> {
            let answer = self.check.lock().unwrap().clone();
            Box::pin(async move { answer })
        }

        fn spawn(&self) -> io::Result<HelperIo> {
            // Two one-way pipes, as a child's stdin and stdout are.
            let (app_write, test_read) = tokio::io::duplex(1 << 20);
            let (test_write, app_read) = tokio::io::duplex(1 << 20);
            self.count.fetch_add(1, Ordering::SeqCst);
            let window = FakeWindow {
                from_app: BufReader::new(test_read).lines(),
                to_app: test_write,
            };
            if let Some(tx) = self.spawned.lock().unwrap().as_ref() {
                let _ = tx.send(window);
            }
            Ok(HelperIo {
                input: Box::pin(app_write),
                output: Box::pin(BufReader::new(app_read)),
                child: None,
            })
        }
    }

    struct Rig {
        peer: PrivateLinkPeer,
        journal: Arc<Mutex<Journal>>,
        view: TileViewHandle,
        tiles: TilesHandle,
        desk: Arc<FakeDesk>,
        launcher: Arc<FakeLauncher>,
        windows: mpsc::UnboundedReceiver<FakeWindow>,
        cap: PrivateLinkCapability,
        _link: tempfile::TempDir,
        _owner: crate::private_link::PrivateLinkOwner,
        _temp: tempfile::TempDir,
    }

    impl Rig {
        async fn start() -> Self {
            let peer = PrivateLinkPeer::start().await;
            let journal = Arc::new(Mutex::new(Journal::default()));
            let shared = Arc::clone(&journal);
            peer.set_handler(move |request| respond(&shared, request));
            let (link, owner) = start_private_link_for_test(peer.credential(), "desktop").await;
            let temp = tempfile::tempdir().unwrap();
            let config = Config {
                base_dir: temp.path().join("data"),
                config_dir: temp.path().join("config"),
                ..Config::default()
            };
            let upload = Arc::new(UploadClient::new(
                &config,
                owner.capability(),
                Arc::new(MutableClock::new(0.0, 0.0)),
            ));
            let state = temp.path().join("state");
            let tiles = TilesHandle::new(Arc::clone(&upload), state.clone());
            let desk = Arc::new(FakeDesk::default());
            let (tx, windows) = mpsc::unbounded_channel();
            let launcher = Arc::new(FakeLauncher {
                check: Mutex::new(Ok(())),
                spawned: Mutex::new(Some(tx)),
                count: AtomicU64::new(0),
            });
            let cap = upload.capture_association().capability.clone().unwrap();
            let view = TileViewHandle::with_parts(
                tiles.clone(),
                upload,
                state,
                Arc::clone(&launcher) as Arc<dyn Launcher>,
                Arc::clone(&desk) as Arc<dyn Desk>,
            );
            Self {
                peer,
                journal,
                view,
                tiles,
                desk,
                launcher,
                windows,
                cap,
                _link: link,
                _owner: owner,
                _temp: temp,
            }
        }

        fn set(&self, f: impl FnOnce(&mut Journal)) {
            f(&mut self.journal.lock().unwrap());
            self.cap.forget_tiles_status();
        }

        async fn window(&mut self) -> FakeWindow {
            tokio::time::timeout(Duration::from_secs(20), self.windows.recv())
                .await
                .expect("a window should start")
                .unwrap()
        }

        fn posts(&self, suffix: &str) -> Vec<PeerRequest> {
            self.peer
                .requests()
                .into_iter()
                .filter(|r| r.path.ends_with(suffix))
                .collect()
        }

        async fn wait_closed(&self, sid: &str) {
            let path = format!("/app/tiles/api/sessions/{sid}/close");
            for _ in 0..200 {
                if self.peer.requests().iter().any(|r| r.path == path) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
            panic!("session {sid} was never closed");
        }

        fn notices(&self) -> Vec<Notice> {
            self.desk.notices.lock().unwrap().clone()
        }
    }

    fn data_line(id: u64, value: &serde_json::Value) -> String {
        format!(
            "data {id} {}",
            b64_encode(&serde_json::to_vec(value).unwrap())
        )
    }

    fn reply_of(line: &str) -> serde_json::Value {
        let b64 = line.split(' ').nth(3).unwrap();
        serde_json::from_slice(&b64_decode(b64).unwrap()).unwrap()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_card_opens_reads_through_and_closes_its_session() {
        let mut rig = Rig::start().await;
        assert_eq!(rig.view.open(TILE_A, Entry::Card).await, Answer::Opened);
        let mut window = rig.window().await;
        let setup = window.open().await;
        // The bar's words, then the title, then the verified page.
        assert!(setup.iter().any(|l| l.starts_with("text reload ")));
        let title = setup.iter().find(|l| l.starts_with("title ")).unwrap();
        let name = b64_decode(title.split(' ').nth(1).unwrap()).unwrap();
        assert_eq!(name, b"who i talked with");
        let res = setup.iter().find(|l| l.starts_with("res ")).unwrap();
        assert!(res.ends_with(&format!(" {}", PAGE.len())));

        // A read goes to the journal unchanged and its answer comes back;
        // the record link opens the journal window and never reaches the tile.
        let read = json!({"op": "store.get", "key": "k"});
        rig.set(|j| {
            j.data.push_back((
                200,
                json!({"tile_reply": {"v": 1},
                       "host_action": {"kind": "open_record", "dashboard_path": "/app/entities/e1"}}),
            ));
        });
        window.say(&data_line(7, &read)).await;
        let lines = window.until("reply").await;
        let reply = lines.last().unwrap();
        assert!(reply.starts_with("reply 7 ok "));
        assert_eq!(reply_of(reply), json!({"v": 1}));
        let sent = rig.posts(&format!("/sessions/{SID}/data"));
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&sent[0].body).unwrap(),
            read
        );
        assert_eq!(
            *rig.desk.opened.lock().unwrap(),
            vec!["/app/entities/e1".to_owned()]
        );

        // The bar.
        window.say("bar manage").await;
        window.say(&data_line(8, &json!({}))).await;
        window.until("reply").await;
        assert!(
            rig.desk
                .opened
                .lock()
                .unwrap()
                .contains(&"/app/tiles/".to_owned())
        );

        // The dashboard locks: the window goes, the session closes, no word.
        rig.view.close();
        window.ended().await;
        rig.wait_closed(SID).await;
        assert!(rig.notices().is_empty());
        assert!(!rig.view.is_open());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_dashboard_hears_back_once_the_window_is_up() {
        let mut rig = Rig::start().await;
        let view = rig.view.clone();
        let answer = tokio::spawn(async move { view.open(TILE_A, Entry::Dashboard).await });
        let mut window = rig.window().await;
        window.say("sealed").await;
        window.until("title").await;
        assert_eq!(answer.await.unwrap(), Answer::Opened);
        window.until("show").await;
        window.say("opened").await;
        window.until("ready").await;
        // The owner closes it: no notice, the session closes.
        window.say("closed 0 0 0 0 0").await;
        drop(window);
        rig.wait_closed(SID).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(rig.notices().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_full_journal_says_busy_and_no_window_starts() {
        let rig = Rig::start().await;
        rig.set(|j| j.session_status = 429);
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Unavailable("busy")
        );
        assert_eq!(rig.posts("/sessions/open").len(), 1);
        assert!(rig.notices().is_empty());

        // Recreate the interval after the dashboard got its answer but
        // before show dropped its receiver and released the failed slot.
        let inner = rig.view.inner.as_ref().unwrap();
        let (control, _controls) = mpsc::unbounded_channel();
        let (outcome, _) = watch::channel(None);
        let outcome = Arc::new(outcome);
        *inner.slot.lock().unwrap() = Some(Slot {
            generation: inner.generation.fetch_add(1, Ordering::SeqCst) + 1,
            tile_id: TILE_A.to_owned(),
            control,
            ended: Arc::new(AtomicBool::new(false)),
            window: Arc::new(WindowKill::default()),
            outcome: Arc::clone(&outcome),
        });
        assert!(inner.same_tile(TILE_A).is_some());
        assert!(settle(&outcome, Answer::Unavailable("busy")));
        assert!(inner.same_tile(TILE_A).is_none());
        assert_eq!(rig.view.open(TILE_A, Entry::Card).await, Answer::Opened);
        tokio::time::timeout(Duration::from_secs(10), rig.desk.notified.notified())
            .await
            .expect("a card open should report the second refusal");
        let requests = rig.posts("/sessions/open");
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|request| request.method == "POST"));
        assert_eq!(rig.notices(), vec![Notice::Busy]);
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn locks_gates_and_dark_journals_answer_before_anything_starts() {
        let rig = Rig::start().await;
        // Behind the dashboard's lock: card and link go to tiles in the journal.
        rig.set(|j| j.lock = json!("0123456789abcdef0123456789abcdef"));
        assert_eq!(
            rig.view.open(TILE_A, Entry::Link).await,
            Answer::Unavailable("locked")
        );
        assert_eq!(
            *rig.desk.opened.lock().unwrap(),
            vec!["/app/tiles/".to_owned()]
        );
        rig.set(|j| j.lock = serde_json::Value::Null);
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Unavailable("locked")
        );
        // A computer that can't seal a window.
        rig.set(|j| j.lock = json!("off"));
        let missing = Obstacle {
            missing: vec!["libxslt.so.1".into()],
            ..Obstacle::default()
        };
        let why = missing.notice();
        assert!(why.is_some());
        *rig.launcher.check.lock().unwrap() = Err(missing);
        assert_eq!(
            rig.view.open(TILE_A, Entry::Card).await,
            Answer::Unsupported(Some("platform_gate"))
        );
        assert_eq!(rig.notices(), vec![Notice::CantOpenHere(why)]);
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Unsupported(Some("platform_gate"))
        );
        assert_eq!(rig.notices().len(), 1);
        // Tiles off: the link is just not one we take.
        rig.set(|j| j.tiles_on = false);
        assert_eq!(
            rig.view.open(TILE_A, Entry::Link).await,
            Answer::Unsupported(None)
        );
        // Not a tile id.
        assert_eq!(
            rig.view.open("tl_NOTANID", Entry::Card).await,
            Answer::Unavailable("not_available")
        );
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn unreachable_says_offline_only_where_tiles_were_seen() {
        let rig = Rig::start().await;
        rig.set(|j| j.tiles_on = true);
        rig.peer.set_route(STATUS, 500, Vec::new());
        let unreachable = {
            let shared = Arc::clone(&rig.journal);
            move |request: &PeerRequest| {
                (request.path != STATUS)
                    .then(|| respond(&shared, request))
                    .flatten()
            }
        };
        rig.peer.set_handler(unreachable);
        rig.cap.forget_tiles_status();
        // Never seen on: dark.
        assert_eq!(
            rig.view.open(TILE_A, Entry::Card).await,
            Answer::Unsupported(None)
        );
        // Seen on (a kept list), then unreachable: offline, said once.
        let shared = Arc::clone(&rig.journal);
        rig.peer
            .set_handler(move |request| respond(&shared, request));
        rig.cap.forget_tiles_status();
        rig.tiles.pins_document().await;
        rig.peer.set_handler({
            let shared = Arc::clone(&rig.journal);
            move |request: &PeerRequest| {
                (request.path != STATUS)
                    .then(|| respond(&shared, request))
                    .flatten()
            }
        });
        rig.cap.forget_tiles_status();
        assert_eq!(
            rig.view.open(TILE_A, Entry::Card).await,
            Answer::Unavailable("journal_offline")
        );
        assert_eq!(rig.notices(), vec![Notice::Offline]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn the_same_tile_again_comes_forward() {
        let mut rig = Rig::start().await;
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Opened
        );
        window.until("present").await;
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 1);
        // Another tile replaces it.
        rig.view.open(TILE_B, Entry::Card).await;
        window.ended().await;
        rig.wait_closed(SID).await;
        let mut second = rig.window().await;
        second.say("sealed").await;
        second.until("title").await;
        rig.view.close();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_pending_dashboard_open_hears_why_it_stopped() {
        let rig = Rig::start().await;
        let gate = Arc::new(AtomicBool::new(false));
        let shared = Arc::clone(&rig.journal);
        let held = Arc::clone(&gate);
        rig.peer.set_handler(move |request| {
            if request.path.ends_with("/package") {
                let response = respond(&shared, request)?;
                return Some(response.with_nonblocking_gate(Arc::clone(&held)));
            }
            respond(&shared, request)
        });
        let view = rig.view.clone();
        let first = tokio::spawn(async move { view.open(TILE_A, Entry::Dashboard).await });
        tokio::time::sleep(Duration::from_millis(500)).await;
        rig.view.close();
        assert_eq!(first.await.unwrap(), Answer::Unavailable("locked"));

        let view = rig.view.clone();
        let second = tokio::spawn(async move { view.open(TILE_A, Entry::Dashboard).await });
        tokio::time::sleep(Duration::from_millis(500)).await;
        let view = rig.view.clone();
        tokio::spawn(async move { view.open(TILE_B, Entry::Card).await });
        assert_eq!(second.await.unwrap(), Answer::Unavailable("not_available"));
        gate.store(true, Ordering::SeqCst);
        rig.peer.notify_response_gates();
        rig.view.close();
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn an_idle_session_reopens_once_and_a_changed_tile_says_so() {
        let mut rig = Rig::start().await;
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let gone = json!({"error": "x", "reason_code": "session_not_found", "detail": "x"});
        // Idle expiry on an unchanged, unlocked tile: a new session, same read.
        rig.set(|j| j.data.push_back((404, gone.clone())));
        window.say(&data_line(1, &json!({"q": 1}))).await;
        let reply = window.until("reply").await.pop().unwrap();
        assert_eq!(reply_of(&reply), json!({"echo": {"q": 1}}));
        assert_eq!(rig.posts(&format!("/sessions/{SID_2}/data")).len(), 1);

        // It expires again and the tile changed meanwhile: the line shows in
        // the window, the window stays, and no session is left open.
        rig.set(|j| {
            j.data.push_back((404, gone.clone()));
            j.manifest = MANIFEST_2;
        });
        window.say(&data_line(2, &json!({}))).await;
        let lines = window.until("notice").await;
        let notice = b64_decode(lines.last().unwrap().split(' ').nth(1).unwrap()).unwrap();
        assert_eq!(notice, Notice::Closed.text().as_bytes());
        // The journal already forgot that session: nothing left to close.
        assert_eq!(
            window.until("reply").await.pop().unwrap(),
            "reply 2 err closed"
        );
        assert_eq!(rig.posts("/sessions/open").len(), 2);
        // Reads after it answer closed; the owner closes it.
        window.say(&data_line(3, &json!({}))).await;
        assert_eq!(
            window.until("reply").await.pop().unwrap(),
            "reply 3 err closed"
        );
        // The same tile again starts afresh.
        rig.set(|j| j.manifest = MANIFEST);
        rig.view.open(TILE_A, Entry::Card).await;
        window.ended().await;
        let mut again = rig.window().await;
        again.say("sealed").await;
        again.until("title").await;
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 2);
        rig.view.close();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_dashboard_tile_behind_the_lock_never_reopens() {
        let mut rig = Rig::start().await;
        let value = json!("0123456789abcdef0123456789abcdef");
        rig.set(|j| j.lock = value.clone());
        let view = rig.view.clone();
        let answer = tokio::spawn(async move { view.open(TILE_A, Entry::Dashboard).await });
        let mut window = rig.window().await;
        window.open().await;
        assert_eq!(answer.await.unwrap(), Answer::Opened);
        rig.set(|j| {
            j.data.push_back((
                404,
                json!({"error": "x", "reason_code": "session_not_found", "detail": "x"}),
            ));
        });
        window.say(&data_line(1, &json!({}))).await;
        let rest = window.ended().await;
        assert!(rest.iter().all(|l| !l.starts_with("notice")), "{rest:?}");
        assert_eq!(rig.posts("/sessions/open").len(), 1);
        assert!(rig.notices().is_empty());
    }

    /// Open TILE_A from the dashboard behind `lock`, with the no-input
    /// interval shortened to `idle`.
    async fn dashboard_open(rig: &mut Rig, lock: serde_json::Value, idle: Duration) -> FakeWindow {
        rig.view.set_locked_idle(idle);
        rig.set(|j| j.lock = lock);
        let view = rig.view.clone();
        let answer = tokio::spawn(async move { view.open(TILE_A, Entry::Dashboard).await });
        let mut window = rig.window().await;
        window.open().await;
        assert_eq!(answer.await.unwrap(), Answer::Opened);
        window
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn behind_the_lock_a_tile_nobody_touches_closes() {
        let mut rig = Rig::start().await;
        let idle = Duration::from_millis(600);
        let mut window = dashboard_open(&mut rig, json!("rev-1"), idle).await;
        let shown = tokio::time::Instant::now();
        // Input keeps it: three intervals' worth, touched every 200 ms.
        let mut quiet = shown;
        while shown.elapsed() < idle * 3 {
            window.say("input").await;
            quiet = tokio::time::Instant::now();
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        assert!(rig.view.is_open());
        // Then nothing: it goes, an interval after the last input, without a
        // word, and its session closes.
        let rest = window.ended().await;
        assert!(
            quiet.elapsed() >= idle - Duration::from_millis(50),
            "{:?}",
            quiet.elapsed()
        );
        assert!(rest.iter().all(|l| !l.starts_with("notice")), "{rest:?}");
        rig.wait_closed(SID).await;
        assert!(rig.notices().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_read_waiting_on_the_journal_doesnt_hold_a_locked_tile_open() {
        let mut rig = Rig::start().await;
        let mut window = dashboard_open(&mut rig, json!("rev-1"), Duration::from_millis(600)).await;
        // The journal never answers this read.
        rig.set(|j| j.data.push_back((599, json!(null))));
        window.say(&data_line(1, &json!({}))).await;
        let rest = window.ended().await;
        assert!(rest.iter().all(|l| !l.starts_with("notice")), "{rest:?}");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn without_the_lock_an_untouched_tile_stays() {
        let mut rig = Rig::start().await;
        let mut window = dashboard_open(&mut rig, json!("off"), Duration::from_millis(300)).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
        assert!(rig.view.is_open());
        window.say(&data_line(1, &json!({}))).await;
        assert!(
            window
                .until("reply")
                .await
                .last()
                .unwrap()
                .starts_with("reply 1 ok ")
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn reopened_right_after_the_owner_closes_it_a_new_window_starts() {
        let mut rig = Rig::start().await;
        assert_eq!(rig.view.open(TILE_A, Entry::Card).await, Answer::Opened);
        let mut first = rig.window().await;
        first.open().await;
        first.say("closed 0 0 0 0 0").await;
        // Before the old window has finished going.
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(rig.view.open(TILE_A, Entry::Card).await, Answer::Opened);
        let mut second = rig.window().await;
        second.open().await;
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn nobody_at_the_desk_means_no_tile_opens() {
        let rig = Rig::start().await;
        let (tx, rx) = tokio::sync::watch::channel(crate::observer::StateSnapshot {
            mode: crate::observer::Mode::Idle,
            paused: false,
            segment_open: false,
            captures_today: 0,
            total_size_mb: 0,
            pause_until: None,
            segment_start_mono: None,
            process_start_mono: 0.0,
            session: Default::default(),
            activity_through_pause: false,
            away: false,
            screen_starting: false,
            screen_start_failure: None,
            screen_retry_seq: 0,
            audio_available: true,
            screen_lock_unseen: None,
        });
        rig.view.watch_away(rx);
        tx.send_modify(|s| s.away = true);
        tokio::time::sleep(Duration::from_millis(50)).await;
        for entry in [Entry::Card, Entry::Link, Entry::Dashboard] {
            assert_eq!(
                rig.view.open(TILE_A, entry).await,
                Answer::Unavailable("locked")
            );
        }
        assert_eq!(rig.launcher.count.load(Ordering::SeqCst), 0);
        tx.send_modify(|s| s.away = false);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(rig.view.open(TILE_A, Entry::Card).await, Answer::Opened);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn reads_left_by_a_reload_are_dropped() {
        let mut rig = Rig::start().await;
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        window.say(&data_line(5, &json!({"n": 5}))).await;
        assert!(
            window
                .until("reply")
                .await
                .pop()
                .unwrap()
                .starts_with("reply 5 ok")
        );
        window.say("reload").await;
        window.say(&data_line(3, &json!({"n": 3}))).await;
        window.say(&data_line(9, &json!({"n": 9}))).await;
        let reply = window.until("reply").await.pop().unwrap();
        assert!(reply.starts_with("reply 9 ok"), "{reply}");
        let sent: Vec<serde_json::Value> = rig
            .posts("/data")
            .iter()
            .map(|r| serde_json::from_slice(&r.body).unwrap())
            .collect();
        assert_eq!(sent, vec![json!({"n": 5}), json!({"n": 9})]);
        rig.view.close();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_window_that_dies_unasked_is_never_silent() {
        let mut rig = Rig::start().await;
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        drop(window);
        rig.wait_closed(SID).await;
        for _ in 0..200 {
            if !rig.notices().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(rig.notices(), vec![Notice::Closed]);

        // A line too long is a broken window too.
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        window
            .say(&format!("data 1 {}", "A".repeat(MAX_HELPER_LINE + 8)))
            .await;
        window.ended().await;
        rig.wait_closed(SID_2).await;
        for _ in 0..200 {
            if rig.notices().len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert_eq!(rig.notices(), vec![Notice::Closed, Notice::Closed]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_failed_load_shows_its_line_in_the_window() {
        let mut rig = Rig::start().await;
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.say("sealed").await;
        window.until("show").await;
        window.say("failed host").await;
        let lines = window.until("notice").await;
        let notice = b64_decode(lines.last().unwrap().split(' ').nth(1).unwrap()).unwrap();
        assert_eq!(notice, Notice::Closed.text().as_bytes());
        rig.wait_closed(SID).await;
        // The window stays until the owner closes it.
        window.say("closed 0 0 0 0 0").await;
        drop(window);
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(rig.notices().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn admission_checks_the_actual_response_after_the_session_opens() {
        for (code, body) in [
            (200, json!({"capabilities":["tiles"],"tiles_pins_rev":REV,"dashboard_lock_revision":"locked"}).to_string()),
            (200, json!({"capabilities":["tiles"],"tiles_pins_rev":REV,"dashboard_lock_revision":null}).to_string()),
            (200, json!({"capabilities":["tiles"],"tiles_pins_rev":REV}).to_string()),
            (200, "{}".into()),
            (200, "{".into()),
            (500, String::new()),
        ] {
            let mut rig=Rig::start().await;
            assert_eq!(rig.view.open(TILE_A, Entry::Card).await, Answer::Opened);
            let mut window=rig.window().await;
            let journal=rig.journal.clone();
            // Don't call Rig::set: the cached answer must still be "off".
            rig.peer.set_handler(move |req| {
                if req.path==STATUS {Some(PeerResponse::plain(code,body.as_bytes().to_vec()))}
                else {respond(&journal,req)}
            });
            window.say("sealed").await;
            let lines=if code==500 {
                let lines=window.until("notice").await;
                assert_eq!(b64_decode(lines.last().unwrap().split(' ').nth(1).unwrap()).unwrap(),Notice::Offline.text().as_bytes());
                rig.view.close();
                lines
            } else {window.ended().await};
            assert!(!lines.iter().any(|line| line=="show" || line.starts_with("res ")));
            rig.wait_closed(SID).await;
            assert_eq!(rig.posts("/close").len(),1);
            assert!(rig.posts("/data").is_empty());
            assert_eq!(rig.posts(STATUS).len(),2);
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn replacement_admission_follows_the_new_session() {
        for offline in [false, true] {
            let mut rig = Rig::start().await;
            rig.view.open(TILE_A, Entry::Card).await;
            let mut window = rig.window().await;
            window.open().await;
            rig.journal.lock().unwrap().data.push_back((
                404,
                json!({"error":"x","reason_code":"session_not_found","detail":"x"}),
            ));
            let journal = rig.journal.clone();
            let renewed = AtomicBool::new(false);
            rig.peer.set_handler(move |req| {
                if req.path.ends_with("/sessions/open") {
                    renewed.store(true, Ordering::SeqCst);
                }
                if req.path == STATUS && renewed.load(Ordering::SeqCst) {
                    if offline {
                        return Some(PeerResponse::plain(500, Vec::new()));
                    }
                    journal.lock().unwrap().lock = json!("locked");
                }
                respond(&journal, req)
            });
            window.say(&data_line(1, &json!({}))).await;
            if offline {
                window.until("notice").await;
                rig.view.close();
            } else {
                window.ended().await;
            }
            rig.wait_closed(SID_2).await;
            assert_eq!(rig.posts("/close").len(), 1);
            assert_eq!(rig.posts("/data").len(), 1);
            assert!(rig.desk.opened.lock().unwrap().is_empty());
        }
    }

    fn hold_record(rig: &Rig) -> Arc<AtomicBool> {
        let gate = Arc::new(AtomicBool::new(false));
        let hold = gate.clone();
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req|{
            if req.path.ends_with("/data") && req.path.contains(SID_2) {
                let body=json!({"tile_reply":{"ok":true},"host_action":{"kind":"open_record","dashboard_path":"/app/entities/e1"}});
                return Some(PeerResponse::plain(200,body.to_string().into_bytes()).with_nonblocking_gate(hold.clone()));
            }
            respond(&journal,req)
        });
        gate
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_retired_read_cannot_navigate_after_renewal() {
        for action in ["reload", "close", "lock"] {
            let mut rig = Rig::start().await;
            rig.view.open(TILE_A, Entry::Card).await;
            let mut window = rig.window().await;
            window.open().await;
            rig.journal.lock().unwrap().data.push_back((
                404,
                json!({"error":"x","reason_code":"session_not_found","detail":"x"}),
            ));
            let gate = hold_record(&rig);
            window.say(&data_line(1, &json!({}))).await;
            wait_for(|| rig.posts("/data").len() == 2).await;
            match action {
                "reload" => window.say("reload").await,
                "close" => window.say("closed").await,
                _ => rig.view.close(),
            }
            if action == "reload" {
                window.say("input").await;
                window.say(&data_line(2, &json!({}))).await;
                tokio::time::sleep(Duration::from_millis(100)).await;
            } else {
                wait_for(|| rig.view.inner.as_ref().unwrap().same_tile(TILE_A).is_none()).await;
            }
            gate.store(true, Ordering::SeqCst);
            rig.peer.notify_response_gates();
            if action == "reload" {
                let lines = window.until("reply").await;
                assert!(lines.last().unwrap().starts_with("reply 2 ok"));
                assert_eq!(*rig.desk.opened.lock().unwrap(), vec!["/app/entities/e1"]);
                rig.view.close();
            } else {
                assert!(!window.ended().await.iter().any(|l| l.starts_with("reply ")));
                assert!(rig.desk.opened.lock().unwrap().is_empty());
            }
            rig.wait_closed(SID_2).await;
        }
    }

    async fn wait_for(ready: impl Fn() -> bool) {
        tokio::time::timeout(Duration::from_secs(10), async {
            while !ready() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_due_status_check_precedes_queued_reads() {
        let mut rig = Rig::start().await;
        Arc::get_mut(rig.view.inner.as_mut().unwrap())
            .unwrap()
            .status_every = Duration::from_millis(200);
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let journal = rig.journal.clone();
        let gate = Arc::new(AtomicBool::new(false));
        let hold = gate.clone();
        rig.peer.set_handler(move |req| {
            let answer = respond(&journal, req)?;
            Some(if req.path.ends_with("/data") {
                answer.with_nonblocking_gate(hold.clone())
            } else {
                answer
            })
        });
        for n in 1..=8 {
            window.say(&data_line(n, &json!({}))).await;
        }
        wait_for(|| !rig.posts("/data").is_empty()).await;
        rig.set(|j| j.lock = json!("locked"));
        tokio::time::sleep(Duration::from_millis(350)).await;
        gate.store(true, Ordering::SeqCst);
        rig.peer.notify_response_gates();
        window.ended().await;
        rig.wait_closed(SID).await;
        assert_eq!(rig.posts("/data").len(), 1);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn an_interrupted_package_prunes_and_reuses_verified_blobs() {
        let mut rig = Rig::start().await;
        let state = rig.view.inner.as_ref().unwrap().state_dir.clone();
        assert!(crate::tiles::ensure_blobs_dir(&state));
        let old = cache_path(&state, &raw_cid(b"old")).unwrap();
        std::fs::File::create(&old)
            .unwrap()
            .set_len(CACHE_CAP)
            .unwrap();
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| {
            if req.path.ends_with("/package") {
                let body = package(TILE_A, MANIFEST, &[("/", PAGE), ("/second", b"xx")]);
                return Some(PeerResponse::plain(200, body.to_string().into_bytes()));
            }
            respond(&journal, req)
        });
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.say("sealed").await;
        window.until("notice").await;
        assert!(!old.exists());
        let cid = raw_cid(PAGE);
        assert_eq!(
            std::fs::read(cache_path(&state, &cid).unwrap()).unwrap(),
            PAGE
        );
        rig.view.close();
        rig.wait_closed(SID).await;
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| respond(&journal, req));
        rig.view.open(TILE_A, Entry::Card).await;
        rig.window().await.open().await;
        assert_eq!(rig.posts(&cid).len(), 1);
        rig.view.close();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn a_new_installation_cannot_inherit_pending_admission_or_assets() {
        let mut rig = Rig::start().await;
        let inner = rig.view.inner.clone().unwrap();
        let old = inner.upload.capture_association();
        inner.upload.install_capability(rig.cap.clone());
        assert!(
            inner
                .take_slot(
                    TILE_A,
                    Entry::Card,
                    LockRevision::Value(json!("off")),
                    None,
                    0,
                    old
                )
                .is_none()
        );
        assert!(rig.posts("/sessions/open").is_empty());
        let gate = Arc::new(AtomicBool::new(false));
        let hold = gate.clone();
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| {
            let answer = respond(&journal, req)?;
            Some(if req.path.contains("/blobs/") {
                answer.with_nonblocking_gate(hold.clone())
            } else {
                answer
            })
        });
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.say("sealed").await;
        wait_for(|| !rig.posts(&raw_cid(PAGE)).is_empty()).await;
        inner.upload.install_capability(rig.cap.clone());
        crate::tiles::forget(&inner.state_dir);
        gate.store(true, Ordering::SeqCst);
        rig.peer.notify_response_gates();
        window.ended().await;
        rig.wait_closed(SID).await;
        assert!(!crate::tiles::blobs_dir(&inner.state_dir).exists());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn queued_records_resolve_only_for_the_original_live_view() {
        let mut rig = Rig::start().await;
        rig.desk.hold_records.store(true, Ordering::SeqCst);
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let record = json!({"tile_reply":{"ok":true},"host_action":{"kind":"open_record","dashboard_path":"/app/entities/e1"}});
        for (i, action) in ["reload", "current", "replace", "close"]
            .into_iter()
            .enumerate()
        {
            if action == "close" {
                rig.view.close();
                window.ended().await;
                rig.view.open(TILE_A, Entry::Card).await;
                window = rig.window().await;
                window.open().await;
            }
            rig.journal
                .lock()
                .unwrap()
                .data
                .push_back((200, record.clone()));
            window.say(&data_line(2 * i as u64 + 1, &json!({}))).await;
            window.until("reply").await;
            let resolve = rig.desk.pending.lock().unwrap().pop().unwrap();
            match action {
                "reload" => {
                    window.say("reload").await;
                    // A subsequent request is a barrier for the window reader.
                    window.say(&data_line(2, &json!({}))).await;
                    window.until("reply").await;
                }
                "replace" => rig
                    .view
                    .inner
                    .as_ref()
                    .unwrap()
                    .upload
                    .install_capability(rig.cap.clone()),
                "close" => rig.view.close(),
                _ => {}
            }
            assert_eq!(
                resolve().as_deref(),
                (action == "current").then_some("/app/entities/e1"),
                "{action}"
            );
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn zero_pin_offline_after_on_reports_offline_while_malformed_and_explicit_off_stay_dark()
    {
        let rig = Rig::start().await;

        // 1. Negative twin: malformed non-object 200 status on a never-lit journal stays dark.
        for body in [b"null".as_slice(), b"[]".as_slice(), b"not-json".as_slice()] {
            let payload = body.to_vec();
            rig.peer.set_handler(move |request| {
                (request.path == STATUS).then(|| PeerResponse::plain(200, payload.clone()))
            });
            rig.cap.forget_tiles_status();
            assert_eq!(
                rig.view.open(TILE_A, Entry::Dashboard).await,
                Answer::Unsupported(None)
            );
            assert!(!rig.cap.tiles_offered());
        }

        // 2. 0-pin journal observed On (no pins.json ever written), then status unreachable -> journal_offline.
        let shared = Arc::clone(&rig.journal);
        rig.peer.set_handler(move |request| {
            if request.path == STATUS {
                Some(PeerResponse::plain(
                    200,
                    br#"{"capabilities":["tiles"],"tiles_pins_rev":"rev0"}"#.to_vec(),
                ))
            } else {
                respond(&shared, request)
            }
        });
        rig.cap.forget_tiles_status();
        let on_reading = rig.tiles.open_reading().await;
        assert!(matches!(on_reading.availability, Availability::On { .. }));
        assert!(on_reading.stored_list);
        assert!(rig.cap.tiles_offered());

        rig.peer.set_route(STATUS, 500, Vec::new());
        let shared_off = Arc::clone(&rig.journal);
        rig.peer.set_handler(move |request| {
            (request.path != STATUS)
                .then(|| respond(&shared_off, request))
                .flatten()
        });
        rig.cap.forget_tiles_status();
        let offline_reading = rig.tiles.open_reading().await;
        assert_eq!(offline_reading.availability, Availability::Unknown);
        assert!(offline_reading.stored_list);
        assert!(rig.cap.tiles_offered());
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Unavailable("journal_offline")
        );

        // 3. Explicit Off followed by Unknown returns Unsupported(None) and tiles_offered == false.
        rig.peer.set_handler(|request| {
            (request.path == STATUS)
                .then(|| PeerResponse::plain(200, br#"{"capabilities":[]}"#.to_vec()))
        });
        rig.cap.forget_tiles_status();
        let off_reading = rig.tiles.open_reading().await;
        assert_eq!(off_reading.availability, Availability::Off);
        assert!(!off_reading.stored_list);
        assert!(!rig.cap.tiles_offered());

        rig.peer.set_handler(|_request| None);
        rig.cap.forget_tiles_status();
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Unsupported(None)
        );
        assert!(!rig.cap.tiles_offered());

        // 4. Even when pins.json exists on disk from an earlier On state, an explicit Off
        //    reading followed by Unknown stays dark (explicit_tiles_off overrides stale pins.json).
        let shared_pins = Arc::clone(&rig.journal);
        rig.peer
            .set_handler(move |request| respond(&shared_pins, request));
        rig.cap.forget_tiles_status();
        rig.tiles.pins_document().await;
        assert!(rig.cap.tiles_offered());
        rig.peer.set_handler(|request| {
            (request.path == STATUS)
                .then(|| PeerResponse::plain(200, br#"{"capabilities":[]}"#.to_vec()))
        });
        rig.cap.forget_tiles_status();
        let explicit_off = rig.tiles.open_reading().await;
        assert_eq!(explicit_off.availability, Availability::Off);
        assert!(!explicit_off.stored_list);
        rig.peer.set_handler(|_request| None);
        rig.cap.forget_tiles_status();
        assert_eq!(
            rig.view.open(TILE_A, Entry::Dashboard).await,
            Answer::Unsupported(None)
        );
        assert!(!rig.cap.tiles_offered());
        // pins_document() must agree with open_reading(): stays dark and forgets stale pins.json
        // across both unreachable (Unknown) and malformed 200 (Unreadable) responses after ExplicitOff.
        let pins_after_offline = rig.tiles.pins_document().await;
        assert_eq!(pins_after_offline.availability, Availability::Off);
        assert!(pins_after_offline.pins.is_empty());
        assert!(!pins_after_offline.live());

        // Re-seed pins.json, flip ExplicitOff again, then serve a malformed 200 (Unreadable).
        let shared_pins_2 = Arc::clone(&rig.journal);
        rig.peer
            .set_handler(move |request| respond(&shared_pins_2, request));
        rig.cap.forget_tiles_status();
        assert!(rig.tiles.pins_document().await.live());
        rig.peer.set_handler(|request| {
            (request.path == STATUS)
                .then(|| PeerResponse::plain(200, br#"{"capabilities":[]}"#.to_vec()))
        });
        rig.cap.forget_tiles_status();
        assert_eq!(
            rig.tiles.open_reading().await.availability,
            Availability::Off
        );
        rig.peer.set_handler(|request| {
            (request.path == STATUS).then(|| PeerResponse::plain(200, b"[]".to_vec()))
        });
        rig.cap.forget_tiles_status();
        let pins_after_unreadable = rig.tiles.pins_document().await;
        assert_eq!(pins_after_unreadable.availability, Availability::Off);
        assert!(pins_after_unreadable.pins.is_empty());
        assert!(!pins_after_unreadable.live());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn removed_tile_poll_shows_notice_keeps_window_alive_and_stops_polling() {
        let mut rig = Rig::start().await;
        Arc::get_mut(rig.view.inner.as_mut().unwrap())
            .unwrap()
            .status_every = Duration::from_millis(80);
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| {
            if req.path.ends_with("/package") {
                return Some(PeerResponse::plain(
                    404,
                    br#"{"reason_code":"tile_not_found"}"#.to_vec(),
                ));
            }
            respond(&journal, req)
        });
        rig.cap.forget_tiles_status();
        let seen = window.until("notice").await;
        let expected_notice = format!("notice {}", b64_encode(Notice::Closed.text().as_bytes()));
        assert!(seen.iter().any(|line| line == &expected_notice), "{seen:?}");
        rig.wait_closed(SID).await;
        let pkg_count = rig.posts("/package").len();
        tokio::time::sleep(Duration::from_millis(260)).await;
        assert_eq!(rig.posts("/package").len(), pkg_count);
        // Window stays alive until owner closes it: a data line still gets `reply ... err closed`
        // rather than EOF/`close`, and no premature close was sent.
        window.say(&data_line(99, &json!({}))).await;
        let after_notice = window.until("reply").await;
        assert!(
            after_notice
                .iter()
                .any(|line| line == "reply 99 err closed"),
            "{after_notice:?}"
        );
        assert!(
            after_notice.iter().all(|line| line != "close"),
            "{after_notice:?}"
        );
        assert!(rig.view.is_open());
        window.say("closed").await;
        window.ended().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn forbidden_package_poll_closes_silently() {
        let mut rig = Rig::start().await;
        let assoc = rig
            .view
            .inner
            .as_ref()
            .unwrap()
            .upload
            .capture_association();
        Arc::get_mut(rig.view.inner.as_mut().unwrap())
            .unwrap()
            .status_every = Duration::from_millis(80);
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| {
            if req.path.ends_with("/package") {
                return Some(PeerResponse::plain(403, Vec::new()));
            }
            respond(&journal, req)
        });
        rig.cap.forget_tiles_status();
        let rest = window.ended().await;
        rig.wait_closed(SID).await;
        assert!(
            rest.iter().all(|line| !line.starts_with("notice")),
            "{rest:?}"
        );
        assert!(rig.notices().is_empty());
        assert!(
            rig.view
                .inner
                .as_ref()
                .unwrap()
                .upload
                .association_is_current(&assoc)
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn unreadable_status_skips_package_and_closes_silently() {
        let mut rig = Rig::start().await;
        Arc::get_mut(rig.view.inner.as_mut().unwrap())
            .unwrap()
            .status_every = Duration::from_millis(80);
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let pkg_before = rig.posts("/package").len();
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| {
            if req.path == STATUS {
                return Some(PeerResponse::plain(
                    200,
                    br#"{"capabilities":["shared_sources","tiles"],"tiles_pins_rev":null,"dashboard_lock_revision":"off"}"#.to_vec(),
                ));
            }
            respond(&journal, req)
        });
        rig.cap.forget_tiles_status();
        let rest = window.ended().await;
        rig.wait_closed(SID).await;
        assert_eq!(rig.posts("/package").len(), pkg_before);
        assert!(
            rest.iter().all(|line| !line.starts_with("notice")),
            "{rest:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn poll_deduplicates_while_package_in_flight_and_keeps_present_responsive() {
        let mut rig = Rig::start().await;
        Arc::get_mut(rig.view.inner.as_mut().unwrap())
            .unwrap()
            .status_every = Duration::from_millis(60);
        rig.view.open(TILE_A, Entry::Card).await;
        let mut window = rig.window().await;
        window.open().await;
        let pkg_before = rig.posts("/package").len();
        let gate = Arc::new(AtomicBool::new(false));
        let hold = gate.clone();
        let journal = rig.journal.clone();
        rig.peer.set_handler(move |req| {
            let answer = respond(&journal, req)?;
            Some(if req.path.ends_with("/package") {
                answer.with_nonblocking_gate(hold.clone())
            } else {
                answer
            })
        });
        rig.cap.forget_tiles_status();
        wait_for(|| rig.posts("/package").len() == pkg_before + 1).await;
        // Multiple poll ticks pass while /package is blocked; only 1 check is sent.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(rig.posts("/package").len(), pkg_before + 1);
        // Re-opening the same tile sends Present immediately without waiting for /package.
        let view = rig.view.clone();
        let present_task = tokio::spawn(async move { view.open(TILE_A, Entry::Card).await });
        window.until("present").await;
        let _ = present_task.await;
        // Closing while /package is in flight succeeds immediately and drops the poll.
        rig.view.close();
        window.ended().await;
        gate.store(true, Ordering::SeqCst);
        rig.peer.notify_response_gates();
    }
}

#[cfg(feature = "full-tests")]
#[tokio::test]
async fn service_lock_ends_a_stalled_write_and_abandoned_launch_ends_the_host() {
    use std::os::unix::process::ExitStatusExt;
    for lock in [true, false] {
        let Some((mut child, host, stream)) = crate::windows::test_service("") else {
            return;
        };
        let mut pipes = SystemLauncher::service_io(host, stream).unwrap();
        if lock {
            let window = WindowKill::default();
            window.set(pipes.child.as_ref().and_then(HelperProcess::target));
            let content = vec![0; 4 * 1024 * 1024];
            let mut write = Box::pin(pipes.input.write_all(&content));
            assert!(
                tokio::time::timeout(Duration::from_millis(60), &mut write)
                    .await
                    .is_err()
            );
            window.kill();
            assert!(
                tokio::time::timeout(Duration::from_secs(2), write)
                    .await
                    .unwrap()
                    .is_err()
            );
        }
        drop(pipes);
        assert_eq!(child.wait().unwrap().signal(), Some(9));
    }
}
