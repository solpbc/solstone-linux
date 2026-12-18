// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::private_link::direct::{
    Error, Session,
    command::{Outcome, confirm},
    enroll,
};
use rustls::{ServerConfig, pki_types::PrivatePkcs8KeyDer};
use spl_core::{
    frame::{FLAG_OPEN, FrameDecoder},
    mark::MarkComparison,
    pairlink::{
        DEFAULT_RELAY_ORIGIN,
        v2::{Route, encode},
    },
    proof::{Auth, Lookup, Tombstone, Verified},
};
use spl_transport::keyed::Request;
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::{Instant, timeout},
};
use tokio_rustls::TlsAcceptor;

const LIMIT: Duration = Duration::from_secs(6);

fn open(root: &Path) -> Session {
    Session::open(root).unwrap().unwrap()
}

fn fixture(root: &Path, port: u16, state: State) {
    let mut slot = Slot::acquire(root).unwrap();
    let mut record = direct(11);
    record.port = port;
    record.addresses.push(SECOND);
    let id = record.identity.clone();
    let before = slot.stage(slot.load().unwrap(), record).unwrap();
    if state != State::Unconfirmed {
        let before = slot.apply(before, &id, Action::Approve).unwrap();
        if state == State::Confirmed {
            slot.apply(before, &id, Action::TrafficOk).unwrap();
        }
    }
}

fn answer(session: &Session, mismatch: bool) -> String {
    let m = session.mark().unwrap().to_render_spec();
    let a = m.icon1;
    let b = m.icon2;
    format!(
        "{} {} {}, {} {} {}, {} {}",
        a.color.name,
        a.name,
        if mismatch { 45 - a.rot } else { a.rot },
        b.color.name,
        b.name,
        b.rot,
        m.words[0],
        m.words[1]
    )
}

fn request() -> Request<'static> {
    Request {
        method: "GET",
        path: "/who",
        headers: &[],
        body: &[],
    }
}

#[tokio::test]
async fn only_vacant_slots_can_enroll_and_only_a_complete_mark_decides() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let link = encode(
        &Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port,
        },
        [1; 16],
        &[2; 32],
    )
    .unwrap();
    let attempt = async |input: &str| enroll(root, input, "test", Instant::now() + LIMIT).await;
    assert_eq!(attempt("malformed").await, Err(Error::BadInvitation));
    fixture(root, port, State::Unconfirmed);
    assert_eq!(attempt(link.expose()).await, Err(Error::Occupied));
    assert!(
        open(root)
            .request(request(), Instant::now() + LIMIT)
            .await
            .is_err()
    );
    assert_eq!(
        open(root).answer("yes").unwrap(),
        MarkComparison::Incomplete
    );
    let s = open(root);
    let wrong = answer(&s, true);
    assert_eq!(s.answer(&wrong).unwrap(), MarkComparison::Mismatch);
    assert!(Session::open(root).unwrap().is_none());
    fixture(root, port, State::Unconfirmed);
    let s = open(root);
    let right = answer(&s, false);
    assert_eq!(s.answer(&right).unwrap(), MarkComparison::Match);
    assert!(open(root).state() == State::Approved);
    open(root).abandon().unwrap();
    fs::write(root.join(CREDENTIALS_FILENAME), b"{").unwrap();
    assert_eq!(attempt(link.expose()).await, Err(Error::Storage));
    assert!(
        timeout(Duration::from_millis(30), listener.accept())
            .await
            .is_err()
    );
}

pub(in crate::private_link) fn server() -> TlsAcceptor {
    let key = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).unwrap();
    let cert = CertificateParams::default().self_signed(&key).unwrap();
    let mut cfg = ServerConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_protocol_versions(&[&rustls::version::TLS13])
    .unwrap()
    .with_no_client_auth()
    .with_single_cert(
        vec![cert.der().clone()],
        PrivatePkcs8KeyDer::from(key.serialize_der()).into(),
    )
    .unwrap();
    cfg.alpn_protocols = vec![b"solstone-spl/2".to_vec()];
    cfg.send_tls13_tickets = 0;
    TlsAcceptor::from(Arc::new(cfg))
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    LostProof,
    LostResponse,
    Retry,
    Replaced,
    LateRevocation,
    Revoked,
}

const SECOND: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

async fn exercise(state: State, case: Case, command: bool) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let second = TcpListener::bind((SECOND, port)).await.unwrap();
    fixture(root, port, state);
    let tls = server();
    let target = root.join(CREDENTIALS_FILENAME);
    let peer = async {
        for (attempt, listener) in [&listener, &second].into_iter().enumerate() {
            let (tcp, _) = listener.accept().await.unwrap();
            let mut stream = tls.accept(tcp).await.unwrap();
            let cb = stream
                .get_ref()
                .1
                .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(&[]))
                .unwrap();
            let mut frame = [0; 51];
            stream.read_exact(&mut frame).await.unwrap();
            let auth = Auth::decode(&frame, cb).unwrap();
            if case == Case::LostProof || (case == Case::Retry && attempt == 0) {
                continue;
            }
            if matches!(case, Case::Replaced | Case::LateRevocation) {
                let mut stored: FileRecord =
                    serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
                let Record::Paired { direct, .. } = &mut stored.spl2 else {
                    panic!()
                };
                direct.identity.handle = [15; 16];
                stored.checksum = stored.spl2.digest().unwrap();
                fs::write(&target, serde_json::to_vec(&stored).unwrap()).unwrap();
            }
            let verdict = if matches!(case, Case::Revoked | Case::LateRevocation) {
                let tomb = Tombstone::derive(&[11; 32], &[12; 32]).unwrap();
                let Ok(Verified::Revoked(reply)) = auth.verify(Lookup::Retired([11; 16], &tomb))
                else {
                    panic!()
                };
                reply
            } else {
                let Ok(Verified::Live(proof)) = auth.verify(Lookup::Live {
                    id: [11; 16],
                    dev: &[11; 32],
                    mig: &[12; 32],
                }) else {
                    panic!()
                };
                proof.authorized()
            };
            stream.write_all(&verdict).await.unwrap();
            stream.flush().await.unwrap();
            let mut buf = [0; 1024];
            if matches!(case, Case::Retry | Case::LostResponse) {
                let mut decoder = FrameDecoder::new();
                loop {
                    let n = stream.read(&mut buf).await.unwrap();
                    assert_ne!(n, 0);
                    decoder.feed(&buf[..n]);
                    if let Some(frame) = decoder
                        .drain()
                        .unwrap()
                        .into_iter()
                        .find(|f| f.flags & FLAG_OPEN != 0)
                    {
                        let head: &[u8] = if command {
                            b"GET /app/link/local-endpoints HTTP/1.1"
                        } else {
                            b"GET /who HTTP/1.1"
                        };
                        assert!(frame.payload.starts_with(head));
                        break;
                    }
                }
                let record: FileRecord =
                    serde_json::from_slice(&fs::read(&target).unwrap()).unwrap();
                assert!(matches!(
                    record.spl2,
                    Record::Paired {
                        state: State::Confirmed,
                        ..
                    }
                ));
            } else {
                assert!(!matches!(stream.read(&mut buf).await,Ok(n) if n>0));
            }
            break;
        }
    };
    let client = async {
        if command {
            let outcome = confirm(root, None, false).await.unwrap().unwrap();
            assert_eq!(
                outcome,
                if case == Case::LostProof {
                    Outcome::Unfinished
                } else {
                    Outcome::Connected
                }
            );
            if case == Case::LostResponse {
                assert_eq!(
                    confirm(root, None, false).await.unwrap(),
                    Some(Outcome::AlreadyConfirmed)
                );
            }
            None
        } else {
            Some(open(root).request(request(), Instant::now() + LIMIT).await)
        }
    };
    let (result, ()) = timeout(LIMIT, async { tokio::join!(client, peer) })
        .await
        .unwrap();
    assert!(
        timeout(Duration::from_millis(30), listener.accept())
            .await
            .is_err()
    );
    assert!(
        timeout(Duration::from_millis(30), second.accept())
            .await
            .is_err()
    );
    let Some(result) = result else {
        let expected = if case == Case::LostProof {
            State::Approved
        } else {
            State::Confirmed
        };
        assert!(open(root).state() == expected);
        return;
    };
    match case {
        Case::LostProof => {
            assert!(matches!(result, Err(Error::Unavailable)));
            assert!(open(root).state() == state);
        }
        Case::Retry | Case::LostResponse => {
            assert!(matches!(result, Err(Error::Uncertain)));
            assert!(open(root).state() == State::Confirmed);
        }
        Case::Replaced | Case::LateRevocation => {
            assert!(matches!(result, Err(Error::Storage)));
            let slot = Slot::acquire(root).unwrap();
            let snapshot = slot.load().unwrap();
            assert!(
                snapshot.identity().unwrap().handle == [15; 16] && snapshot.state() == Some(state)
            );
        }
        Case::Revoked => {
            assert!(matches!(result, Err(Error::Revoked)));
            assert!(Session::open(root).unwrap().is_none());
        }
    }
}

#[tokio::test]
async fn retry_proof_only_and_never_replay_http() {
    for state in [State::Approved, State::Confirmed] {
        for case in [Case::LostProof, Case::Retry, Case::LostResponse] {
            exercise(state, case, false).await;
        }
    }
}

#[tokio::test]
async fn recheck_the_exact_record_after_proof_before_sending_or_retiring() {
    for state in [State::Approved, State::Confirmed] {
        for case in [Case::Replaced, Case::LateRevocation, Case::Revoked] {
            exercise(state, case, false).await;
        }
    }
}

// The original 07 record is checksummed over compact JSON in declaration order.
#[test]
fn reopen_direct_from_original_writer() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let original = direct(23);
    let json = |bytes: &[u8]| serde_json::to_string(bytes).unwrap();
    let old = format!(
        concat!(
            r#"{{"Paired":{{"direct":{{"identity":{{"jid":"{}","handle":{},"cid":{}}},"ca":{},"leaf":{},"#,
            r#""private_key":{},"device":{},"addresses":["127.0.0.1"],"port":64321}},"state":"Confirmed"}}}}"#
        ),
        original.identity.jid,
        json(&original.identity.handle),
        json(&original.identity.cid),
        json(&original.ca),
        json(&original.leaf),
        json(&original.private_key),
        json(&original.device),
    );
    let checksum = json(&spl_core::ca::sha256(old.as_bytes()));
    let file = format!(r#"{{"spl2":{old},"checksum":{checksum}}}"#);
    let path = root.join(CREDENTIALS_FILENAME);
    fs::write(&path, &file).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let mut slot = Slot::acquire(root).unwrap();
    let proof = slot.proof(&original.identity).unwrap();
    assert!(proof.confirmed && proof.hosted.is_none());
    assert_eq!(proof.addresses, [Ipv4Addr::LOCALHOST]);
    fs::write(path, file.replace("64321", "64320")).unwrap();
    assert!(slot.load().is_err());
}

fn hosted(jid: &str, origin: &str, expiry: u64) -> Hosted {
    use crate::private_link::tests::base64url_no_pad as encode;
    let header = br#"{"typ":"JWT","alg":"EdDSA","kid":"018bcfe5-6800-7000-8000-000000000002"}"#;
    let claims = serde_json::json!({
        "iss": "127.0.0.1", "sub": format!("instance:{jid}"),
        "aud":"spl-relay", "scope":"session.dial", "ver":2, "instance_id":jid,
        "iat":20,"exp":expiry,"jti":"018bcfe5-6800-7000-8000-000000000001"
    });
    let token = format!(
        "{}.{}.{}",
        encode(header),
        encode(claims.to_string().as_bytes()),
        encode(&[0; 64])
    );
    let mut bundle = vec![2];
    for field in [origin, &token] {
        bundle.extend(u16::try_from(field.len()).unwrap().to_be_bytes());
        bundle.extend(field.as_bytes());
    }
    bundle.extend(expiry.to_be_bytes());
    Hosted {
        origin: origin.into(),
        bundle,
    }
}

#[tokio::test]
async fn expired_relay_stays_inspectable_and_never_becomes_a_direct_route() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut slot = Slot::acquire(root).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let origin = format!("https://{}", listener.local_addr().unwrap());
    let expired_route = |jid: &str| hosted(jid, &origin, 100);
    let mut pair = direct(31);
    let id = pair.identity.clone();
    pair.hosted = Some(expired_route(&id.jid));
    assert!(!pair.valid());
    pair.addresses.clear();
    assert!(!pair.valid());
    pair.port = 0;
    assert!(pair.valid());
    pair.hosted = Some(expired_route("different"));
    assert!(!pair.valid());
    pair.hosted = Some(expired_route(&id.jid));
    pair.hosted.as_mut().unwrap().origin = DEFAULT_RELAY_ORIGIN.into();
    assert!(!pair.valid());
    pair.hosted = Some(expired_route(&id.jid));
    let snapshot = slot.stage(slot.load().unwrap(), pair).unwrap();
    assert!(slot.proof(&id).is_err());
    slot.apply(snapshot, &id, Action::Approve).unwrap();
    drop(slot);
    let result = open(root).request(request(), Instant::now() + LIMIT).await;
    assert!(matches!(result, Err(Error::Unavailable)));
    no_dial(&listener).await;
    assert!(open(root).state() == State::Approved);
    open(root).abandon().unwrap();
    assert!(Session::open(root).unwrap().is_none());
}

async fn no_dial(listener: &TcpListener) {
    assert!(
        timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
}

async fn one_dial(listener: &TcpListener) {
    let (socket, _) = timeout(LIMIT, listener.accept()).await.unwrap().unwrap();
    drop(socket);
}

#[tokio::test]
async fn relay_connects_only_for_vacant_enrollment_or_approved_traffic() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let origin = format!("https://{}", listener.local_addr().unwrap());
    let link = encode(&Route::Relay(origin.clone()), [1; 16], &[2; 32]).unwrap();
    let attempt = || enroll(root, link.expose(), "test", Instant::now() + LIMIT);
    let (result, ()) = tokio::join!(attempt(), one_dial(&listener));
    assert_eq!(result, Err(Error::Unavailable));
    assert!(Session::open(root).unwrap().is_none());
    no_dial(&listener).await;
    {
        let mut slot = Slot::acquire(root).unwrap();
        let mut pair = direct(33);
        pair.port = 0;
        pair.addresses.clear();
        pair.hosted = Some(hosted(&pair.identity.jid, &origin, 5_000_000_000));
        slot.stage(slot.load().unwrap(), pair).unwrap();
    }
    assert_eq!(attempt().await, Err(Error::Occupied));
    assert!(
        open(root)
            .request(request(), Instant::now() + LIMIT)
            .await
            .is_err()
    );
    no_dial(&listener).await;
    let pending = open(root);
    let mark = answer(&pending, false);
    assert_eq!(pending.answer(&mark).unwrap(), MarkComparison::Match);
    let (result, ()) = tokio::join!(
        open(root).request(request(), Instant::now() + LIMIT),
        one_dial(&listener)
    );
    assert!(matches!(result, Err(Error::Unavailable)));
    assert!(open(root).state() == State::Approved);
    no_dial(&listener).await;
}

#[tokio::test]
async fn confirm_distinguishes_missing_proof_from_a_lost_response() {
    for case in [Case::LostProof, Case::LostResponse] {
        exercise(State::Approved, case, true).await;
    }
}

#[tokio::test]
async fn command_keeps_generations_separate_before_admission() {
    use crate::private_link::{DIRECT_PAIR_LINK_FOR_TEST, SetupOutcome, setup_with_stream};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let invitation = encode(
        &Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port,
        },
        [3; 16],
        &[4; 32],
    )
    .unwrap();
    let setup = async |input: &str| {
        setup_with_stream(root, root, "test", None, None, None, input.as_bytes()).await
    };
    assert_eq!(
        setup(DIRECT_PAIR_LINK_FOR_TEST).await.unwrap(),
        SetupOutcome::NoTerminal
    );
    assert_eq!(
        setup("invalid").await.unwrap(),
        SetupOutcome::Keyed(Outcome::Invalid)
    );
    fixture(root, port, State::Unconfirmed);
    let record = root.join(CREDENTIALS_FILENAME);
    let saved = fs::read(&record).unwrap();
    let active = open(root);
    let mismatch = answer(&active, true);
    assert!(confirm(root, Some(&mismatch), false).await.is_err());
    drop(active);
    assert_eq!(
        setup(DIRECT_PAIR_LINK_FOR_TEST).await.unwrap(),
        SetupOutcome::Keyed(Outcome::Held)
    );
    assert_eq!(
        setup(invitation.expose()).await.unwrap(),
        SetupOutcome::Keyed(Outcome::Held)
    );
    assert_eq!(
        confirm(root, Some("yes"), false).await.unwrap(),
        Some(Outcome::Incomplete)
    );
    assert!(fs::read(&record).unwrap() == saved);
    assert_eq!(
        confirm(root, Some(&mismatch), false).await.unwrap(),
        Some(Outcome::Mismatch)
    );
    assert!(Session::open(root).unwrap().is_none());
    fixture(root, port, State::Confirmed);
    let before = fs::read(&record).unwrap();
    assert_eq!(
        setup(DIRECT_PAIR_LINK_FOR_TEST).await.unwrap(),
        SetupOutcome::Keyed(Outcome::Incompatible)
    );
    assert_eq!(
        setup(invitation.expose()).await.unwrap(),
        SetupOutcome::Keyed(Outcome::Occupied)
    );
    assert_eq!(fs::read(&record).unwrap(), before);
    assert_eq!(
        confirm(root, None, true).await.unwrap(),
        Some(Outcome::NothingToClear)
    );
    assert!(open(root).state() == State::Confirmed);
    assert!(
        timeout(Duration::from_millis(30), listener.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn command_refuses_nonregular_and_oversized_state() {
    use rustix::fs::{CWD, Mode, mkfifoat};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let file = root.join(CREDENTIALS_FILENAME);
    mkfifoat(CWD, &file, Mode::RUSR | Mode::WUSR).unwrap();
    assert!(confirm(root, Some("yes"), false).await.is_err());
    fs::remove_file(&file).unwrap();
    let out = File::create(&file).unwrap();
    use std::os::unix::fs::PermissionsExt;
    out.set_permissions(fs::Permissions::from_mode(0o600))
        .unwrap();
    out.set_len(super::LIMIT + 1).unwrap();
    assert!(confirm(root, Some("yes"), false).await.is_err());
    assert_eq!(out.metadata().unwrap().len(), super::LIMIT + 1);
}

#[tokio::test]
async fn direct_deadline_splits_across_stalled_first_candidate_and_relay_does_not_underflow() {
    use crate::private_link::direct::ConfirmOutcome;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let stalled = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = stalled.local_addr().unwrap().port();
    let second = TcpListener::bind((SECOND, port)).await.unwrap();

    // Candidate 0 accepts TCP and stalls past half of the deadline; candidate 1 answers.
    let tls = server();
    let hold_enroll = async {
        let (_held, _) = stalled.accept().await.unwrap();
        let (_seen, _) = second.accept().await.unwrap();
        // Reaching second before the 600 ms enroll deadline (under the 2 s outer timeout) proves pair_direct_home split the budget.
        drop((_held, _seen));
    };
    let link = encode(
        &Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST, SECOND],
            port,
        },
        [1; 16],
        &[2; 32],
    )
    .unwrap();
    let (enroll_res, ()) = timeout(Duration::from_secs(2), async {
        tokio::join!(
            enroll(
                root,
                link.expose(),
                "test",
                Instant::now() + Duration::from_millis(600)
            ),
            hold_enroll
        )
    })
    .await
    .unwrap();
    assert_eq!(enroll_res, Err(Error::Unavailable));

    // Same for request_tracking / confirm_probe_until: candidate 0 stalls, candidate 1 admits.
    fixture(root, port, State::Approved);
    let serve = async {
        let (_held, _) = stalled.accept().await.unwrap();
        let (tcp, _) = second.accept().await.unwrap();
        let mut stream = tls.accept(tcp).await.unwrap();
        let cb = stream
            .get_ref()
            .1
            .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(&[]))
            .unwrap();
        let mut frame = [0; 51];
        stream.read_exact(&mut frame).await.unwrap();
        let auth = Auth::decode(&frame, cb).unwrap();
        let Ok(Verified::Live(proof)) = auth.verify(Lookup::Live {
            id: [11; 16],
            dev: &[11; 32],
            mig: &[12; 32],
        }) else {
            panic!()
        };
        stream.write_all(&proof.authorized()).await.unwrap();
        stream.flush().await.unwrap();
        let mut buf = [0; 64];
        let _ = stream.read(&mut buf).await;
    };
    let (outcome, ()) = timeout(Duration::from_secs(2), async {
        tokio::join!(
            open(root).confirm_probe_until(Instant::now() + Duration::from_millis(800)),
            serve
        )
    })
    .await
    .unwrap();
    assert!(matches!(outcome, ConfirmOutcome::Connected(..)));
    drop(outcome);
    assert_eq!(open(root).state(), State::Confirmed);

    // Relay route (empty addresses) must not underflow when computing candidate budget.
    let relay_tmp = tempfile::tempdir().unwrap();
    let mut slot = Slot::acquire(relay_tmp.path()).unwrap();
    let mut rec = direct(14);
    let id = rec.identity.clone();
    rec.addresses.clear();
    rec.port = 0;
    let relay_origin = format!("https://127.0.0.1:{port}");
    rec.hosted = Some(hosted(&id.jid, &relay_origin, 100));
    let staged = slot.stage(slot.load().unwrap(), rec).unwrap();
    slot.apply(staged, &id, Action::Approve).unwrap();
    drop(slot);
    let relay_res = open(relay_tmp.path())
        .request(request(), Instant::now() + Duration::from_millis(100))
        .await;
    assert!(relay_res.is_err());
}

#[tokio::test]
async fn confirm_probe_returns_connected_after_admission_and_detects_tamper_on_retry() {
    use crate::private_link::direct::ConfirmOutcome;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let mut slot = Slot::acquire(root).unwrap();
    let mut rec = direct(15);
    let id = rec.identity.clone();
    rec.port = port;
    let staged = slot.stage(slot.load().unwrap(), rec).unwrap();
    slot.apply(staged, &id, Action::Approve).unwrap();
    drop(slot);

    let tls = server();
    let serve = async {
        let (tcp, _) = listener.accept().await.unwrap();
        let mut stream = tls.accept(tcp).await.unwrap();
        let cb = stream
            .get_ref()
            .1
            .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(&[]))
            .unwrap();
        let mut frame = [0; 51];
        stream.read_exact(&mut frame).await.unwrap();
        let auth = Auth::decode(&frame, cb).unwrap();
        let Ok(Verified::Live(proof)) = auth.verify(Lookup::Live {
            id: [15; 16],
            dev: &[15; 32],
            mig: &[16; 32],
        }) else {
            panic!()
        };
        stream.write_all(&proof.authorized()).await.unwrap();
        stream.flush().await.unwrap();
        // Drop immediately without reading or replying to the HTTP request.
    };
    let (outcome, ()) = timeout(LIMIT, async {
        tokio::join!(
            open(root).confirm_probe_until(Instant::now() + LIMIT),
            serve
        )
    })
    .await
    .unwrap();
    match outcome {
        ConfirmOutcome::Connected(_, snap) => assert_eq!(snap.state(), Some(State::Confirmed)),
        _ => panic!("expected Connected once admission persisted"),
    }

    // Retryable failure after on-disk tamper during the attempt must return Storage.
    let tmp2 = tempfile::tempdir().unwrap();
    let root2 = tmp2.path();
    let l2 = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let p2 = l2.local_addr().unwrap().port();
    let mut slot2 = Slot::acquire(root2).unwrap();
    let mut rec2 = direct(16);
    let id2 = rec2.identity.clone();
    rec2.port = p2;
    let staged2 = slot2.stage(slot2.load().unwrap(), rec2).unwrap();
    slot2.apply(staged2, &id2, Action::Approve).unwrap();
    drop(slot2);
    let cred_path = root2.join(CREDENTIALS_FILENAME);
    let tamper_and_drop = async {
        let (_tcp, _) = l2.accept().await.unwrap();
        fs::write(&cred_path, b"tampered").unwrap();
    };
    let (outcome2, ()) = timeout(LIMIT, async {
        tokio::join!(
            open(root2).confirm_probe_until(Instant::now() + LIMIT),
            tamper_and_drop
        )
    })
    .await
    .unwrap();
    assert!(matches!(outcome2, ConfirmOutcome::Storage));
}

#[tokio::test]
async fn keyed_disk_credential_callers_cover_confirmed_held_vacant_and_invalid() {
    use crate::{
        about::{AboutBlock, HostFacts},
        config::Config,
        journal_mark::{
            PAIRING_ANSWER_FILENAME, apply_live_owner_journal_mark_held, is_pairing_confirmed,
            journal_mark_held_on_disk, journal_row_not_paired, journal_row_waiting,
            journal_status_row, mark_unavailable_line, pairing_confirmed_live_on_disk,
        },
        local_journal::pairing_is_absent_in,
        private_link::{
            LinkFactState, compute_pairing_id, current_identity_and_pairing_from_config,
            journal_identity_key, load_credential, pairing_present,
        },
        shared_sources,
        terminal::{
            takeover_continuity::{LocalSettle, settle_locally},
            takeover_state::{self, Continuity, TakeoverState},
        },
    };
    use std::os::unix::fs::{PermissionsExt, symlink};

    let tmp = tempfile::tempdir().unwrap();
    let config_dir = tmp.path().join("config");
    let base_dir = tmp.path().join("data");
    fs::create_dir_all(&config_dir).unwrap();
    fs::create_dir_all(&base_dir).unwrap();
    let cfg = Config {
        config_dir: config_dir.clone(),
        base_dir,
        ..Default::default()
    };
    let state_dir = cfg.state_dir();
    fs::create_dir_all(&state_dir).unwrap();

    // Stage Unconfirmed (Held).
    let mut slot = Slot::acquire(&config_dir).unwrap();
    let rec = direct(31);
    let pub_cred = crate::private_link::persistent::public_identity(&rec);
    let pid = compute_pairing_id(&pub_cred.client_cert_pem);
    let id_key = journal_identity_key(&pub_cred);
    let id = rec.identity.clone();
    let staged = slot.stage(slot.load().unwrap(), rec).unwrap();
    assert!(load_credential(&config_dir).is_err());
    assert!(pairing_present(&config_dir));
    assert!(!pairing_is_absent_in(&config_dir));
    assert!(!is_pairing_confirmed(&config_dir, &pid));
    assert!(journal_mark_held_on_disk(&config_dir));
    assert!(!pairing_confirmed_live_on_disk(&config_dir, &pub_cred));
    assert_eq!(journal_status_row(&config_dir), journal_row_waiting());
    assert_eq!(shared_sources::pairing_id(&cfg), None);
    assert_eq!(crate::run::browser_confirmed_pairing_id(&config_dir), None);
    assert_eq!(
        crate::run::browser_generation_fingerprint(&config_dir),
        None
    );
    let mut link = LinkFactState::default();
    apply_live_owner_journal_mark_held(&mut link, &config_dir);
    assert!(link.journal_mark_held);

    // Approve + Confirm.
    let approved = slot.apply(staged, &id, Action::Approve).unwrap();
    let confirmed = slot.apply(approved, &id, Action::TrafficOk).unwrap();
    assert!(load_credential(&config_dir).is_err());
    assert!(pairing_present(&config_dir));
    assert!(!pairing_is_absent_in(&config_dir));
    assert!(is_pairing_confirmed(&config_dir, &pid));
    assert!(!journal_mark_held_on_disk(&config_dir));
    assert!(pairing_confirmed_live_on_disk(&config_dir, &pub_cred));
    assert_ne!(journal_status_row(&config_dir), mark_unavailable_line());
    assert_ne!(journal_status_row(&config_dir), journal_row_not_paired());
    assert_eq!(
        shared_sources::pairing_id(&cfg).as_deref(),
        Some(pid.as_str())
    );
    assert_eq!(
        crate::run::browser_confirmed_pairing_id(&config_dir).as_deref(),
        Some(pid.as_str())
    );
    assert_eq!(
        crate::run::browser_generation_fingerprint(&config_dir).as_deref(),
        Some(id_key.as_str())
    );
    assert_eq!(
        current_identity_and_pairing_from_config(&config_dir),
        (Some(id_key.clone()), Some(pid.clone()))
    );
    apply_live_owner_journal_mark_held(&mut link, &config_dir);
    assert!(!link.journal_mark_held);

    // AboutBlock resolves confirmed keyed version when saved in state_dir.
    crate::sync_health::save_paired_journal_version_guarded(
        &state_dir,
        &id_key,
        "2.0.99",
        None,
        &crate::private_file::NoWriteFault,
        &|| true,
    )
    .unwrap();
    let host = HostFacts {
        os: "linux".into(),
        os_version: "1".into(),
        arch: "x86_64".into(),
    };
    let about = AboutBlock::snapshot(&cfg, &host, 100);
    assert_eq!(about.journal_version.as_deref(), Some("2.0.99"));

    // Tampered keyed slot (0o644) must fail closed even with a stale matching pairing-answer.json.
    let cred_path = config_dir.join(CREDENTIALS_FILENAME);
    fs::write(
        config_dir.join(PAIRING_ANSWER_FILENAME),
        format!(r#"{{"confirmed":"{pid}"}}"#),
    )
    .unwrap();
    fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(!is_pairing_confirmed(&config_dir, &pid));
    assert!(pairing_present(&config_dir));
    assert!(!pairing_is_absent_in(&config_dir));
    assert_eq!(journal_status_row(&config_dir), mark_unavailable_line());
    fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o600)).unwrap();

    // Symlinked config_root must reject keyed slot.
    let link_root = tmp.path().join("config-link");
    symlink(&config_dir, &link_root).unwrap();
    assert!(!is_pairing_confirmed(&link_root, &pid));

    // Revoke -> Vacant.
    slot.apply(confirmed, &id, Action::Revoked).unwrap();
    assert!(load_credential(&config_dir).is_err());
    assert!(!pairing_present(&config_dir));
    assert!(pairing_is_absent_in(&config_dir));
    assert!(!is_pairing_confirmed(&config_dir, &pid));
    assert_eq!(journal_status_row(&config_dir), journal_row_not_paired());
    assert_eq!(shared_sources::pairing_id(&cfg), None);
    assert_eq!(crate::run::browser_confirmed_pairing_id(&config_dir), None);
    assert_eq!(
        crate::run::browser_generation_fingerprint(&config_dir),
        None
    );

    // Takeover settle_locally on Vacant with no legacy pairing must settle (not Wait).
    let saved_vacant = fs::read(&cred_path).unwrap();
    let ts = TakeoverState {
        phase: takeover_state::Phase::Recovered,
        ..Default::default()
    };
    takeover_state::save(&state_dir, &ts).unwrap();
    assert!(matches!(
        settle_locally(&state_dir, &config_dir, &ts).await,
        LocalSettle::Settled
    ));
    let loaded = takeover_state::load(&state_dir);
    assert!(matches!(
        loaded,
        takeover_state::Stored::Present(s) if matches!(s.continuity, Some(Continuity::NewStream { .. }))
    ));

    // Takeover settle_locally on Vacant with a usable legacy pairing must Wait without overwriting.
    let legacy_dir = tmp.path().join("legacy");
    fs::create_dir_all(&legacy_dir).unwrap();
    let legacy_cred = pub_cred;
    fs::write(
        legacy_dir.join(CREDENTIALS_FILENAME),
        serde_json::to_vec(&legacy_cred).unwrap(),
    )
    .unwrap();
    let ts2 = TakeoverState {
        phase: takeover_state::Phase::Recovered,
        config_roots: vec![legacy_dir],
        ..Default::default()
    };
    takeover_state::save(&state_dir, &ts2).unwrap();
    assert!(matches!(
        settle_locally(&state_dir, &config_dir, &ts2).await,
        LocalSettle::Wait
    ));
    assert_eq!(fs::read(&cred_path).unwrap(), saved_vacant);

    // KeyedInvalid: settles on Unusable legacy, waits without overwriting on Usable legacy.
    let invalid_bytes = br#"{"spl2":"Vacant","checksum":[0]}"#;
    fs::write(&cred_path, invalid_bytes).unwrap();
    assert_eq!(crate::run::browser_confirmed_pairing_id(&config_dir), None);
    assert_eq!(
        crate::run::browser_generation_fingerprint(&config_dir),
        None
    );
    takeover_state::save(&state_dir, &ts).unwrap();
    assert!(matches!(
        settle_locally(&state_dir, &config_dir, &ts).await,
        LocalSettle::Settled
    ));
    takeover_state::save(&state_dir, &ts2).unwrap();
    assert!(matches!(
        settle_locally(&state_dir, &config_dir, &ts2).await,
        LocalSettle::Wait
    ));
    assert_eq!(fs::read(&cred_path).unwrap(), invalid_bytes);
    fs::write(&cred_path, &saved_vacant).unwrap();
    fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o600)).unwrap();

    // Null or duplicate keyed fields alongside valid legacy Credential JSON must stay isolated.
    let legacy_json = serde_json::to_string(&legacy_cred).unwrap();
    let legacy_body = legacy_json.strip_prefix('{').unwrap();
    for mixed in [
        format!(r#"{{"spl2":null,{legacy_body}"#),
        format!(r#"{{"checksum":null,{legacy_body}"#),
        format!(r#"{{"spl2":null,"spl2":"Vacant",{legacy_body}"#),
        format!(r#"{{"checksum":[1],"checksum":[2],{legacy_body}"#),
    ] {
        let mixed_dir = tmp.path().join("mixed");
        fs::create_dir_all(&mixed_dir).unwrap();
        let mixed_path = mixed_dir.join(CREDENTIALS_FILENAME);
        fs::write(&mixed_path, mixed.as_bytes()).unwrap();
        fs::set_permissions(&mixed_path, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(matches!(
            crate::private_link::read_disk_credential(&mixed_dir),
            Ok(crate::private_link::DiskCredential::KeyedInvalid)
        ));
        assert!(matches!(
            crate::private_link::load_credential(&mixed_dir),
            Err(crate::private_link::PrivateStateError::MalformedCredential)
        ));
        assert!(crate::private_link::persistent::uses_slot(&mixed_dir).unwrap());
    }

    // FIFO and oversized valid JSON must fail fast without blocking or reading past LIMIT.
    let fifo_dir = tmp.path().join("fifo");
    fs::create_dir_all(&fifo_dir).unwrap();
    rustix::fs::mkfifoat(
        rustix::fs::CWD,
        fifo_dir.join(CREDENTIALS_FILENAME),
        rustix::fs::Mode::RUSR | rustix::fs::Mode::WUSR,
    )
    .unwrap();
    assert!(!pairing_is_absent_in(&fifo_dir));
    assert!(matches!(
        crate::private_link::read_disk_credential(&fifo_dir),
        Err(crate::private_link::PrivateStateError::InvalidTarget { .. })
    ));
    let big_dir = tmp.path().join("big");
    fs::create_dir_all(&big_dir).unwrap();
    let mut padded = saved_vacant.clone();
    padded.resize(super::LIMIT as usize + 1, b' ');
    let big_path = big_dir.join(CREDENTIALS_FILENAME);
    fs::write(&big_path, &padded).unwrap();
    fs::set_permissions(&big_path, fs::Permissions::from_mode(0o600)).unwrap();
    assert!(matches!(
        crate::private_link::read_disk_credential(&big_dir),
        Err(crate::private_link::PrivateStateError::MalformedCredential)
    ));

    // Takeover settle_locally on Confirmed keyed slot with same-journal different leaf migrates.
    let mut rec_same = direct(31);
    let shared_ca_key = KeyPair::generate().unwrap();
    let shared_ca = CertificateParams::default()
        .self_signed(&shared_ca_key)
        .unwrap();
    let shared_jid =
        spl_core::relay_window::jid_from_spki(&shared_ca_key.public_key_der()).unwrap();
    let leaf_old_key = KeyPair::generate().unwrap();
    let leaf_old = CertificateParams::default()
        .signed_by(&leaf_old_key, &shared_ca, &shared_ca_key)
        .unwrap()
        .der()
        .to_vec();
    let leaf_new_key = KeyPair::generate().unwrap();
    let leaf_new = CertificateParams::default()
        .signed_by(&leaf_new_key, &shared_ca, &shared_ca_key)
        .unwrap()
        .der()
        .to_vec();
    rec_same.identity.jid = shared_jid.clone();
    rec_same.ca = shared_ca.der().to_vec();
    rec_same.leaf = leaf_old;
    rec_same.identity.cid = spl_core::ca::sha256(&rec_same.leaf);
    let same_legacy_cred = crate::private_link::persistent::public_identity(&rec_same);
    let same_legacy_dir = tmp.path().join("legacy-same");
    fs::create_dir_all(&same_legacy_dir).unwrap();
    fs::write(
        same_legacy_dir.join(CREDENTIALS_FILENAME),
        serde_json::to_vec(&same_legacy_cred).unwrap(),
    )
    .unwrap();
    rec_same.identity.handle = [34; 16];
    rec_same.leaf = leaf_new;
    rec_same.identity.cid = spl_core::ca::sha256(&rec_same.leaf);
    rec_same.private_key = leaf_new_key.serialize_der();
    let id_same = rec_same.identity.clone();
    let s_same = slot.stage(slot.load().unwrap(), rec_same).unwrap();
    let a_same = slot.apply(s_same, &id_same, Action::Approve).unwrap();
    let c_same = slot.apply(a_same, &id_same, Action::TrafficOk).unwrap();
    // A delayed disconnect for the previous certificate must leave the
    // replacement on this same journal (and the same mark) intact.
    let old_id = crate::private_link::compute_pairing_id(&same_legacy_cred.client_cert_pem);
    assert!(crate::private_link::persistent::disconnect(&slot.lock, &old_id).is_err());
    assert!(slot.current(&c_same));
    let ts_same = TakeoverState {
        phase: takeover_state::Phase::Recovered,
        config_roots: vec![same_legacy_dir],
        ..Default::default()
    };
    takeover_state::save(&state_dir, &ts_same).unwrap();
    assert!(matches!(
        settle_locally(&state_dir, &config_dir, &ts_same).await,
        LocalSettle::Migrate { .. }
    ));
    slot.apply(c_same, &id_same, Action::Revoked).unwrap();

    // Takeover settle_locally on Confirmed keyed slot with different-journal legacy pairing settles.
    let rec3 = direct(33);
    let id3 = rec3.identity.clone();
    let s3 = slot.stage(slot.load().unwrap(), rec3).unwrap();
    let a3 = slot.apply(s3, &id3, Action::Approve).unwrap();
    slot.apply(a3, &id3, Action::TrafficOk).unwrap();
    assert!(matches!(
        settle_locally(&state_dir, &config_dir, &ts2).await,
        LocalSettle::Settled
    ));

    // Legacy no-CA credential with pairing-commit-pending keeps mark_unavailable_line().
    let leg_root = tmp.path().join("leg-noca");
    fs::create_dir_all(&leg_root).unwrap();
    let mut no_ca = legacy_cred;
    no_ca.ca_chain_pem.clear();
    no_ca.ca_fp_prefix.clear();
    crate::private_link::persist_credential(&leg_root, &no_ca).unwrap();
    crate::journal_mark::begin_pairing_commit(
        &leg_root,
        &compute_pairing_id(&no_ca.client_cert_pem),
        &crate::private_file::NoWriteFault,
    )
    .unwrap();
    assert_eq!(journal_status_row(&leg_root), mark_unavailable_line());
}

#[tokio::test]
async fn command_setup_accepts_graphical_v2_envelopes_and_rejects_malformed() {
    use crate::private_link::{SetupOutcome, setup_with_stream};
    let listener = std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let fragment = encode(
        &Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port,
        },
        [7; 16],
        &[8; 32],
    )
    .unwrap();
    let frag = fragment.expose();

    let occupied = tempfile::tempdir().unwrap();
    fixture(occupied.path(), port, State::Unconfirmed);
    for link in [
        format!("solstone://pair#{frag}"),
        format!("solstone://pair/#{frag}"),
        format!("SoLsToNe://pair/#{frag}"),
        format!("HTTPS://go.solstone.app/p#{frag}"),
        format!("https://go.solstone.app/p#{frag}"),
        frag.to_owned(),
    ] {
        let out = setup_with_stream(
            occupied.path(),
            occupied.path(),
            "test",
            None,
            None,
            None,
            link.as_bytes(),
        )
        .await
        .unwrap();
        assert_eq!(out, SetupOutcome::Keyed(Outcome::Held), "link: {link}");
    }

    let vacant = tempfile::tempdir().unwrap();
    let invalid = [
        format!("solstone://pair#https://go.solstone.app/p#{frag}"),
        format!("https://go.solstone.app/p#https://go.solstone.app/p#{frag}"),
        format!("https://evil.example/p#{frag}"),
        format!("http://go.solstone.app/p#{frag}"),
        format!("https://go.solstone.app/p/#{frag}"),
        format!("https://go.solstone.app/p?q=1#{frag}"),
        format!("https://user@go.solstone.app/p#{frag}"),
        format!("https://go.solstone.app:443/p#{frag}"),
        "solstone://pair#".to_owned(),
    ];
    for root in [vacant.path(), occupied.path()] {
        for link in &invalid {
            let out = setup_with_stream(root, root, "test", None, None, None, link.as_bytes())
                .await
                .unwrap();
            assert_eq!(out, SetupOutcome::Keyed(Outcome::Invalid), "link: {link}");
        }
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[tokio::test]
async fn keyed_command_confirm_reports_vacant_slot_and_rejects_corrupt() {
    use crate::{journal_mark::PAIRING_ANSWER_FILENAME, private_link::PrivateStateError};
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let mut slot = Slot::acquire(root).unwrap();
    let rec = direct(41);
    let id = rec.identity.clone();
    let staged = slot.stage(slot.load().unwrap(), rec).unwrap();
    slot.apply(staged, &id, Action::Mismatch).unwrap();
    drop(slot);

    let cred_path = root.join(CREDENTIALS_FILENAME);
    let saved = fs::read(&cred_path).unwrap();
    assert_eq!(
        confirm(root, None, false).await.unwrap(),
        Some(Outcome::Unpaired)
    );
    assert_eq!(fs::read(&cred_path).unwrap(), saved);
    assert!(!root.join(PAIRING_ANSWER_FILENAME).exists());
    assert_eq!(
        confirm(root, None, true).await.unwrap(),
        Some(Outcome::NothingToClear)
    );
    assert_eq!(fs::read(&cred_path).unwrap(), saved);
    assert!(!root.join(PAIRING_ANSWER_FILENAME).exists());

    let mut rendered = Vec::new();
    let code = Outcome::Unpaired.render(&mut Vec::new(), &mut rendered);
    assert_eq!(code, 1);
    assert_eq!(
        String::from_utf8(rendered).unwrap(),
        format!("{}\n", crate::journal_mark::confirm_unpaired())
    );

    // Negative twin: bad checksum.
    fs::write(&cred_path, br#"{"spl2":"Vacant","checksum":[0]}"#).unwrap();
    assert!(matches!(
        confirm(root, None, false).await,
        Err(PrivateStateError::MalformedCredential)
    ));

    // Negative twin: 0o644 permissions on otherwise valid Vacant record.
    fs::write(&cred_path, &saved).unwrap();
    fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(matches!(
        confirm(root, None, false).await,
        Err(PrivateStateError::MalformedCredential)
    ));
}
