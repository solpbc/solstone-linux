// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::tests::{NoteFolder, TestClock, set_mtime_ms};
use super::*;
use crate::{
    config::Config,
    folders::wire::{FolderTransport, LinkTransport},
    private_link::start_private_link_session,
    private_link_test_peer::PrivateLinkPeer,
    test_support::MutableClock,
    upload::UploadClient,
};
use serde_json::{Value, json};
use solstone_folder_sync::worker::{self, Capability, Journal};

fn queued(home: &Path, names: &[&str]) -> (Engine, SegmentDelivery) {
    let root = home.join("Drop");
    fs::create_dir_all(&root).unwrap();
    let start = 1_795_689_600_000;
    let clock = TestClock::new(start + 10_000, 0);
    let mut engine = Engine::open(home.join("state"), home.to_owned(), clock.clone());
    let id = engine.begin_setup(&root, None).unwrap();
    engine.confirm_folder(&id, Span::Today).unwrap();
    for name in names {
        let path = root.join(name);
        fs::write(&path, format!("contents of {name}")).unwrap();
        set_mtime_ms(&path, start + 2_000);
    }
    engine.scan_all();
    clock.advance_ms(310_000);
    let folder = &mut engine.ledger.folders[0];
    folder.pending.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    for event in &mut folder.pending {
        let name = format!("{}.bin", event.id);
        let copy = stage_path_for(&engine.state_dir, &id, &name).unwrap();
        fs::create_dir_all(copy.parent().unwrap()).unwrap();
        fs::copy(root.join(&event.rel_path), copy).unwrap();
        event.staged_file = Some(name);
        event.from_mount_read = true;
    }
    engine.save().unwrap();
    let delivery = engine.next_delivery(false).unwrap();
    assert_eq!(delivery.content_files.len(), names.len());
    (engine, delivery)
}

fn refused(d: &SegmentDelivery) -> Value {
    json!({"path":d.content_files[0].rel_path,"part":"c_01.pdf",
           "reason_code":"folder_file_invalid","detail":"bad pdf"})
}

fn error(code: &str) -> Value {
    json!({"error":"Ingest request refused","reason_code":code,"detail":"bad pdf"})
}

fn mixed(d: &SegmentDelivery) -> Value {
    json!({"status":"ok","segment":d.window.segment, "files":[], "bytes":0,
        "file_descriptors":[], "meta":{"folder":{"v":1,"id":d.folder_id,
        "name":d.folder_name,"facet":d.facet,"kinds":d.kinds.enabled_names()}},
        "refused_files":[refused(d)]})
}

async fn answer(engine: &mut Engine, d: &SegmentDelivery, status: u16, body: Value) -> String {
    let requests = exchange(engine, d, status, body.to_string(), false).await;
    assert_eq!(requests.len(), 1);
    String::from_utf8(requests.into_iter().next().unwrap()).unwrap()
}

async fn exchange(
    engine: &mut Engine,
    d: &SegmentDelivery,
    status: u16,
    body: String,
    replace: bool,
) -> Vec<Vec<u8>> {
    let peer = PrivateLinkPeer::start().await;
    let cfg = Config {
        sync_max_retries: 1,
        config_dir: engine.home.join("config"),
        base_dir: engine.home.join("data"),
        ..Config::default()
    };
    let session = start_private_link_session(&cfg.config_dir, peer.credential(), "host-a")
        .await
        .unwrap();
    let client = Arc::new(UploadClient::new(
        &cfg,
        session.capability(),
        Arc::new(MutableClock::new(0., 0.)),
    ));
    let transport = LinkTransport::new(client.clone());
    peer.enqueue_response(200, br#"{"capabilities":["folder"]}"#.to_vec());
    assert_eq!(transport.capability().await, Capability::Supported);
    peer.enqueue_response(status, body.into_bytes());
    let result = worker::deliver(&transport, d, None).await.unwrap().unwrap();
    if replace {
        assert_eq!(result, DeliveryOutcome::InvalidPermanent);
        client.install_capability(session.capability());
        assert!(!transport.commit_delivery(engine, d, result));
    } else {
        transport.commit_delivery(engine, d, result);
    }
    let requests: Vec<_> = peer
        .requests()
        .into_iter()
        .filter(|r| r.path == "/app/devices/ingest")
        .collect();
    session.shutdown().await.unwrap();
    peer.shutdown().await;
    requests.into_iter().map(|r| r.body).collect()
}

fn reopen(engine: Engine) -> Engine {
    Engine::open(
        engine.state_dir.clone(),
        engine.home.clone(),
        engine.clock.clone(),
    )
}

#[tokio::test]
async fn refused_file_restarts_with_only_details() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, d) = queued(tmp.path(), &["broken.pdf"]);
    let mut body = error("folder_file_invalid");
    body["refused_files"] = json!([refused(&d)]);
    let sent = answer(&mut engine, &d, 400, body).await;
    assert!(sent.contains("contents of broken.pdf"));
    let mut engine = reopen(engine);
    assert_eq!(engine.folders()[0].fallback_to_details, 1);
    assert!(!d.content_files[0].staged_path.as_ref().unwrap().exists());
    let retry = engine.next_delivery(false).unwrap();
    let sent = answer(
        &mut engine,
        &retry,
        200,
        json!({"status":"ok","segment":d.window.segment}),
    )
    .await;
    assert!(sent.contains(r#""part":null"#));
    assert!(
        !sent.contains("contents of") && !sent.contains("content_hash") && !sent.contains("c_01")
    );
    assert!(reopen(engine).folders()[0].pending.is_empty());
}

#[tokio::test]
async fn invalid_batch_retires_only_its_own_files() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, mut d) = queued(tmp.path(), &["one.pdf", "two.pdf"]);
    let other = d.content_files.pop().unwrap();
    d.events.retain(|ev| ev.id != other.event_id);
    answer(&mut engine, &d, 400, error("folder_invalid")).await;
    let engine = reopen(engine);
    assert_eq!(engine.folders()[0].pending.len(), 1);
    assert_eq!(engine.folders()[0].pending[0].id, other.event_id);
    assert!(other.staged_path.unwrap().is_file());
    assert!(!d.content_files[0].staged_path.as_ref().unwrap().exists());
}

#[tokio::test]
async fn mixed_answer_checks_every_part_before_cleanup() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, d) = queued(tmp.path(), &["one.pdf", "two.pdf"]);
    let mut bad = mixed(&d);
    bad["refused_files"][0]["part"] = json!("c_02.pdf");
    answer(&mut engine, &d, 200, bad).await;
    let engine = reopen(engine);
    assert_eq!(engine.folders()[0].pending.len(), 2);
    assert!(
        d.content_files
            .iter()
            .all(|c| c.staged_path.as_ref().unwrap().is_file())
    );
}

#[tokio::test]
async fn uncertain_replies_leave_every_copy_sendable() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, d) = queued(tmp.path(), &["one.pdf", "two.pdf"]);
    let row = refused(&d);
    let mut rejection = error("folder_file_invalid");
    rejection["refused_files"] = json!([row]);
    let mut cases = vec![
        (
            400,
            json!(["Ingest request refused", "folder_invalid", "bad pdf"]),
        ),
        (200, json!(["ok", d.window.segment])),
        (400, error("folder_file_invalid")),
        (400, json!({"reason_code":"folder_invalid"})),
        (409, error("folder_invalid")),
        (500, rejection.clone()),
        (200, rejection.clone()),
        (400, mixed(&d)),
        (
            200,
            json!({"status":"failed","reason_code":"folder_invalid"}),
        ),
        (200, json!({"status":"ok"})),
        (500, error("segment_removed")),
    ];
    for bad in [
        json!([]),
        Value::Null,
        json!([[row["path"], row["part"], row["reason_code"], row["detail"]]]),
        json!([row, row]),
        json!([row, {}]),
        json!([{"path":row["path"]}]),
        json!({"path":"one.pdf"}),
    ] {
        for (status, mut reply) in [
            (400, rejection.clone()),
            (200, mixed(&d)),
            (400, error("folder_invalid")),
        ] {
            reply["refused_files"] = bad.clone();
            cases.push((status, reply));
        }
    }
    for (field, value) in [
        ("path", "other.pdf"),
        ("part", "c_99.pdf"),
        ("reason_code", "folder_invalid"),
        ("detail", ""),
    ] {
        let mut reply = rejection.clone();
        reply["refused_files"][0][field] = json!(value);
        cases.push((400, reply));
    }
    for (field, value) in [
        ("segment", "120000_999"),
        ("status", "duplicate"),
        ("reason_code", "folder_invalid"),
    ] {
        let mut reply = mixed(&d);
        reply[field] = json!(value);
        cases.push((200, reply));
    }
    let start = d.window.segment.split_once('_').unwrap().0;
    for key in [
        d.window.segment.clone(),
        " ".into(),
        "120001_300".into(),
        format!("{start}_0"),
        format!("{start}_0301"),
        format!("{start}_invalid"),
    ] {
        cases.push((
            200,
            json!({"status":"collision","segment":key,"segment_original":d.window.segment}),
        ));
    }
    let mut array = mixed(&d);
    array["meta"] = json!([array["meta"]["folder"]]);
    cases.push((200, array));
    let mut array = mixed(&d);
    array["meta"]["folder"] = json!([
        1,
        d.folder_id,
        d.folder_name,
        d.facet,
        d.kinds.enabled_names()
    ]);
    cases.push((200, array));
    let mut all = mixed(&d);
    let mut second = refused(&d);
    second["path"] = json!(d.content_files[1].rel_path);
    second["part"] = json!("c_02.pdf");
    all["refused_files"] = json!([row, second]);
    cases.push((200, all));
    let mut wrong = mixed(&d);
    wrong["meta"]["folder"]["id"] = json!("other");
    cases.push((200, wrong));
    let mut missing = mixed(&d);
    missing.as_object_mut().unwrap().remove("meta");
    cases.push((200, missing));
    let mut contradictory = error("folder_invalid");
    contradictory["status"] = json!("ok");
    cases.push((400, contradictory));
    let mut raw: Vec<_> = cases.into_iter().map(|(s, b)| (s, b.to_string())).collect();
    raw.push((400, "{".into()));
    raw.push((200, "not json".into()));
    raw.push((
        400,
        rejection
            .to_string()
            .replace(r#""part":"#, r#""part":"other","part":"#),
    ));
    raw.push((
        200,
        mixed(&d).to_string().replace(
            r#""refused_files":"#,
            r#""refused_files":[],"refused_files":"#,
        ),
    ));
    // Let the next answer apply to the actual retry, including its new retry count.
    let mut batch = d;
    for (status, body) in raw {
        let before = engine.folders()[0].pending[0].tries;
        let requests = exchange(&mut engine, &batch, status, body.clone(), false).await;
        assert_eq!(requests.len(), 1);
        engine = reopen(engine);
        let folder = &mut engine.ledger.folders[0];
        assert_eq!(folder.pending.len(), 2, "{status} {body}");
        assert_eq!(folder.fallback_to_details, 0, "{status} {body}");
        assert!(
            folder
                .pending
                .iter()
                .all(|ev| ev.tries == before + 1 && ev.retry_at_ms.is_some()),
            "{status} {body}"
        );
        assert!(
            batch
                .content_files
                .iter()
                .all(|c| c.staged_path.as_ref().unwrap().is_file())
        );
        for ev in &mut folder.pending {
            ev.retry_at_ms = None;
        }
        batch = engine.next_delivery(false).unwrap();
    }
}

#[tokio::test]
async fn changed_pairing_or_batch_cannot_consume_a_reply() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, d) = queued(tmp.path(), &["one.pdf", "two.pdf"]);
    let body = error("folder_invalid");
    let requests = exchange(&mut engine, &d, 400, body.to_string(), true).await;
    assert_eq!(requests.len(), 1);
    assert_eq!(engine.folders()[0].pending, d.events);
    engine.ledger.folders[0].pending[0].metadata.size_bytes += 1;
    let before = engine.folders()[0].pending.clone();
    assert!(!engine.record_outcome(&d, DeliveryOutcome::InvalidPermanent));
    assert!(!engine.record_outcome(&d, DeliveryOutcome::Hold));
    assert_eq!(engine.folders()[0].pending, before);
    assert!(
        d.content_files
            .iter()
            .all(|c| c.staged_path.as_ref().unwrap().is_file())
    );
}

#[tokio::test]
async fn missing_or_changed_files_hold_before_upload() {
    for missing in [true, false] {
        let tmp = tempfile::tempdir().unwrap();
        let (mut engine, d) = queued(tmp.path(), &["one.pdf"]);
        if missing {
            fs::remove_file(d.folder_root.join("one.pdf")).unwrap();
        } else {
            fs::write(d.content_files[0].staged_path.as_ref().unwrap(), b"changed").unwrap();
        }
        assert!(
            exchange(
                &mut engine,
                &d,
                400,
                error("folder_invalid").to_string(),
                false
            )
            .await
            .is_empty()
        );
        assert!(reopen(engine).folders()[0].pending[0].retry_at_ms.is_some());
    }
}

#[tokio::test]
async fn partial_refusal_leaves_unacknowledged_bytes_queued() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, d) = queued(tmp.path(), &["one.pdf", "two.pdf"]);
    let mut body = error("folder_file_invalid");
    body["refused_files"] = json!([refused(&d)]);
    answer(&mut engine, &d, 400, body).await;
    let mut engine = reopen(engine);
    let next = engine.next_delivery(false).unwrap();
    assert_eq!(next.content_files, &d.content_files[1..]);
    assert!(
        next.content_files[0]
            .staged_path
            .as_ref()
            .unwrap()
            .is_file()
    );
    assert_eq!(next.events.len(), 2);
}

#[test]
fn cleanup_waits_for_a_durable_save() {
    for restart in [false, true] {
        let tmp = tempfile::tempdir().unwrap();
        let (mut engine, d) = queued(tmp.path(), &["one.pdf"]);
        let path = d.content_files[0].staged_path.as_ref().unwrap();
        let ledger = engine.state_dir.join(LEDGER_FILE);
        let backup = ledger.with_extension("saved");
        fs::rename(&ledger, &backup).unwrap();
        fs::create_dir(&ledger).unwrap();
        assert!(!engine.record_outcome(
            &d,
            DeliveryOutcome::Refused(BTreeSet::from([d.events[0].id.clone()]))
        ));
        assert!(path.is_file());
        fs::remove_dir(&ledger).unwrap();
        fs::rename(backup, ledger).unwrap();
        if restart {
            assert_eq!(reopen(engine).next_delivery(false).unwrap(), d);
            assert!(path.is_file());
        } else {
            engine.save_what_is_owed();
            assert!(!path.exists());
            assert!(
                reopen(engine)
                    .next_delivery(false)
                    .unwrap()
                    .content_files
                    .is_empty()
            );
        }
    }
}

#[test]
fn cleanup_keeps_copies_still_referenced() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, d) = queued(tmp.path(), &["one.pdf"]);
    let mut other = d.events[0].clone();
    other.id.push('2');
    other.window.segment = "120000_300".into();
    engine.ledger.folders[0].pending.push(other);
    assert!(engine.record_outcome(&d, DeliveryOutcome::Delivered));
    assert!(d.content_files[0].staged_path.as_ref().unwrap().is_file());
}

#[tokio::test]
async fn mixed_same_path_keeps_the_newer_note_after_the_details_retry() {
    let mut f = NoteFolder::new("before");
    f.save("a.md", "latest text");
    let folder = &mut f.engine.ledger.folders[0];
    let mut older = folder.pending[0].clone();
    older.id.push('1');
    older.event_ms -= 2000;
    older.note_payload = Some("earlier text".into());
    older.content_hash = Some(sha256_hex(b"earlier text"));
    folder.pending.insert(0, older);
    for ev in &mut folder.pending {
        ev.backfill = true;
    }
    folder.backfill_total = 2;
    let before = folder.items_taken_in;
    f.next_window();
    let d = f.engine.next_delivery(false).unwrap();
    assert_eq!(d.content_files.len(), 2);
    let mut reply = mixed(&d);
    reply["refused_files"][0]["part"] = json!("c_01.md");
    answer(&mut f.engine, &d, 200, reply).await;
    f.reopen();
    let folder = &f.engine.folders()[0];
    assert_eq!(folder.backfill_done, 1);
    assert_eq!(folder.items_taken_in, before + 1);
    assert_eq!(folder.pending.len(), 1);
    let retry = f.engine.next_delivery(false).unwrap();
    assert!(retry.content_files.is_empty());
    assert_eq!(retry.events[0].id, d.events[0].id);
    answer(
        &mut f.engine,
        &retry,
        200,
        json!({"status":"duplicate","existing_segment":retry.window.segment}),
    )
    .await;
    f.reopen();
    let folder = &f.engine.folders()[0];
    assert_eq!(folder.items_taken_in, before + 2);
    assert_eq!(folder.backfill_total, 0);
    let tracked = &folder.files["a.md"];
    assert_eq!(tracked.last_note_text.as_deref(), Some("latest text"));
    assert_eq!(tracked.last_sent_hash, d.events[1].content_hash);
    let last = d.events[1].event_ms;
    f.save_at("a.md", "restored", last - 1000);
    f.next_window();
    assert!(f.engine.next_delivery(false).unwrap().events[0].event_ms > last);
}

#[test]
fn conversion_uses_the_final_part_even_after_number_reuse() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut engine, mut d) = queued(tmp.path(), &["one.pdf", "two.pdf"]);
    for content in &mut d.content_files {
        content.needs_image_convert = true;
        content.kind = FileKind::Photo;
    }
    let dir = tempfile::tempdir().unwrap();
    let staged = crate::upload::stage_with_converter(&d, dir.path(), |source, target, _| {
        let input = fs::read_to_string(source).unwrap();
        if input.contains("one.pdf") {
            return false;
        }
        fs::write(target, b"converted").unwrap();
        true
    })
    .unwrap();
    assert_eq!(d.content_files[0].rel_path, "one.pdf");
    assert_eq!(staged.files.len(), 2);
    assert_eq!(staged.files[1].file_name().unwrap(), "c_01.jpg");
    let lines = fs::read_to_string(&staged.files[0]).unwrap();
    let rows: Vec<Value> = lines
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(rows[0]["part"].is_null());
    assert_eq!(rows[1]["part"], "c_01.jpg");
    assert_eq!(
        staged.rejected(
            reqwest::StatusCode::INTERNAL_SERVER_ERROR,
            removed().to_string().as_bytes()
        ),
        Some(DeliveryOutcome::DeliveredWithDetails {
            refused: BTreeSet::new(),
            skipped: BTreeSet::from([d.events[0].id.clone()])
        })
    );
    let mut reply = mixed(&d);
    reply["refused_files"][0]["part"] = json!("c_01.jpg");
    assert!(staged.accepted(&d, reply.to_string().as_bytes()).is_none());
    reply["refused_files"][0]["path"] = json!("two.pdf");
    let outcome = staged.accepted(&d, reply.to_string().as_bytes()).unwrap();
    assert!(engine.record_outcome(&d, outcome));
    let mut engine = reopen(engine);
    assert!(
        engine.folders()[0].files["one.pdf"]
            .last_sent_hash
            .is_none()
    );
    let retry = engine.next_delivery(false).unwrap();
    assert!(retry.content_files.is_empty());
    assert_eq!(retry.events.len(), 1);
    assert_eq!(retry.events[0].rel_path, "two.pdf");
}

fn removed() -> Value {
    json!({"status":"failed","reason_code":"segment_removed",
           "detail":"this segment is being removed","error":"Ingest request failed"})
}

#[tokio::test]
async fn collision_and_removal_need_their_own_status_and_coordinates() {
    for status in [200, 500] {
        let tmp = tempfile::tempdir().unwrap();
        let (mut engine, d) = queued(tmp.path(), &["one.pdf"]);
        let body = if status == 200 {
            let start = d.window.segment.split_once('_').unwrap().0;
            json!({"status":"collision","segment":format!("{start}_301"),"segment_original":d.window.segment})
        } else {
            removed()
        };
        answer(&mut engine, &d, status, body).await;
        assert!(reopen(engine).folders()[0].pending.is_empty());
    }
}
