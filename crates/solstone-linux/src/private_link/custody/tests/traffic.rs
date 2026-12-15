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
            r#""private_key":{},"device":{},"migration":{},"addresses":["127.0.0.1"],"port":64321}},"state":"Confirmed"}}}}"#
        ),
        original.identity.jid,
        json(&original.identity.handle),
        json(&original.identity.cid),
        json(&original.ca),
        json(&original.leaf),
        json(&original.private_key),
        json(&original.device),
        json(&original.migration),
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
    assert!(setup(DIRECT_PAIR_LINK_FOR_TEST).await.is_err());
    assert_eq!(
        setup(invitation.expose()).await.unwrap(),
        SetupOutcome::Keyed(Outcome::Occupied)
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
    assert_eq!(
        confirm(root, None, true).await.unwrap(),
        Some(Outcome::Kept)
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
