// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::private_link::direct::{Error, Session, enroll};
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
async fn only_vacant_direct_can_enroll_and_only_a_complete_mark_decides() {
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
    let relay = encode(
        &Route::Relay(DEFAULT_RELAY_ORIGIN.into()),
        [1; 16],
        &[2; 32],
    )
    .unwrap();
    let attempt = async |input: &str| enroll(root, input, "test", Instant::now() + LIMIT).await;
    assert_eq!(attempt(relay.expose()).await, Err(Error::BadInvitation));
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

fn server() -> TlsAcceptor {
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

async fn exercise(state: State, case: Case) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let second = TcpListener::bind((SECOND, port)).await.unwrap();
    fixture(root, port, state);
    let s = open(root);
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
                        assert!(frame.payload.starts_with(b"GET /who HTTP/1.1"));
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
    let (result, ()) = timeout(LIMIT, async {
        tokio::join!(s.request(request(), Instant::now() + LIMIT), peer)
    })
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
            exercise(state, case).await;
        }
    }
}

#[tokio::test]
async fn recheck_the_exact_record_after_proof_before_sending_or_retiring() {
    for state in [State::Approved, State::Confirmed] {
        for case in [Case::Replaced, Case::LateRevocation, Case::Revoked] {
            exercise(state, case).await;
        }
    }
}
