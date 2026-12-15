// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The socket peer supplies the journal identity. The TCP connection
//! carries only the ordinary pairing ceremony.

use super::*;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{Request as HttpRequest, StatusCode, body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;
use spl_core::pairlink::v2::Invitation;
use tokio::net::UnixStream;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    jid: String,
    fragment: String,
}

fn check_jid(expected: &str) -> Result<(), Error> {
    if expected.len() != 36
        || !expected.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit() && !b.is_ascii_uppercase(),
        })
    {
        return Err(Error::BadInvitation);
    }
    Ok(())
}

fn verified_link(bytes: &[u8], expected: &str) -> Result<Invitation, Error> {
    let reply: Reply = serde_json::from_slice(bytes).map_err(|_| Error::BadInvitation)?;
    check_jid(&reply.jid)?;
    if reply.jid != expected {
        return Err(Error::DifferentJournal);
    }
    let link = parse(&reply.fragment).ok_or(Error::BadInvitation)?;
    match link.route() {
        Route::Direct { addresses, .. } if addresses == &[Ipv4Addr::LOCALHOST] => Ok(link),
        _ => Err(Error::BadInvitation),
    }
}

async fn request(stream: UnixStream, uid: u32, expected: &str) -> Result<Invitation, Error> {
    if stream.peer_cred().map_err(|_| Error::Unavailable)?.uid() != uid {
        return Err(Error::Unavailable);
    }
    let (mut sender, connection) = http1::Builder::new()
        .max_buf_size(8192)
        .handshake(TokioIo::new(stream))
        .await
        .map_err(|_| Error::Unavailable)?;
    let post = HttpRequest::post("/app/network/spl-local")
        .header("Host", "localhost")
        .header("Connection", "close")
        .body(Full::new(Bytes::copy_from_slice(expected.as_bytes())))
        .map_err(|_| Error::Unavailable)?;
    let exchange = async move {
        let response = sender
            .send_request(post)
            .await
            .map_err(|_| Error::Unavailable)?;
        match response.status() {
            StatusCode::OK => (),
            StatusCode::CONFLICT => return Err(Error::DifferentJournal),
            _ => return Err(Error::Unavailable),
        }
        let body = Limited::new(response.into_body(), 1024)
            .collect()
            .await
            .map_err(|_| Error::BadInvitation)?;
        verified_link(&body.to_bytes(), expected)
    };
    let (_, result) = tokio::join!(connection, exchange);
    result
}

/// Begin an explicit same-account pairing. The returned session still
/// requires the owner to confirm the mark before any journal request.
pub async fn enroll_local(
    root: &Path,
    expected: &str,
    label: &str,
    deadline: Instant,
) -> Result<Session, Error> {
    let path = crate::local_journal::default_socket_path().ok_or(Error::Unavailable)?;
    let slot = Slot::acquire(root)?;
    begin(slot, &path, expected, label, deadline).await
}

pub(super) async fn begin(
    mut slot: Slot,
    path: &Path,
    expected: &str,
    label: &str,
    deadline: Instant,
) -> Result<Session, Error> {
    let empty = slot.load()?;
    if empty.identity().is_some() {
        return Err(Error::Occupied);
    }
    check_jid(expected)?;
    let link = timeout_at(deadline, async {
        let socket = UnixStream::connect(path)
            .await
            .map_err(|_| Error::Unavailable)?;
        request(socket, rustix::process::geteuid().as_raw(), expected).await
    })
    .await
    .map_err(|_| Error::Unavailable)??;
    if !slot.current(&empty) {
        return Err(Error::Storage);
    }
    let Route::Direct { port, .. } = link.route() else {
        return Err(Error::BadInvitation);
    };
    let stream = connect(Ipv4Addr::LOCALHOST, *port, deadline)
        .await
        .ok_or(Error::Unavailable)?;
    let leg = keyed::pair_home(stream, &link, deadline)
        .await
        .map_err(|_| Error::Unavailable)?;
    // PAIR_HOME has already verified the CA and signature. Check the
    // identity on this very leg before even submitting a CSR.
    if leg.jid() != expected {
        return Err(Error::DifferentJournal);
    }
    let staged = issue(&mut slot, empty, link.route(), leg, label, deadline, true).await?;
    Session::from_snapshot(slot, staged.snapshot)?.ok_or(Error::Storage)
}

#[cfg(all(test, feature = "full-tests"))]
mod tests {
    use super::*;
    use spl_core::pairlink::v2::encode;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    const JID: &str = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";

    fn response(route: Route) -> Vec<u8> {
        let link = encode(&route, [3; 16], &[4; 32]).unwrap();
        serde_json::to_vec(&serde_json::json!({"jid":JID,"fragment":link.expose()})).unwrap()
    }

    #[tokio::test]
    async fn only_the_connected_peer_can_answer() {
        let uid = rustix::process::geteuid().as_raw();
        let (client, mut peer) = UnixStream::pair().unwrap();
        assert!(matches!(
            request(client, uid.wrapping_add(1), JID).await,
            Err(Error::Unavailable)
        ));
        assert_eq!(peer.read(&mut [0; 1]).await.unwrap(), 0);
        let (client, mut peer) = UnixStream::pair().unwrap();
        let body = response(Route::Direct {
            addresses: vec![Ipv4Addr::LOCALHOST],
            port: 21000,
        });
        let serve = async {
            let mut buf = Vec::new();
            while !buf.ends_with(JID.as_bytes()) {
                assert!(peer.read_buf(&mut buf).await.unwrap() > 0);
                assert!(buf.len() < 1024);
            }
            assert!(buf.starts_with(b"POST /app/network/spl-local HTTP/1.1\r\n"));
            peer.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
            peer.write_all(&body).await.unwrap();
            peer.shutdown().await.unwrap();
        };
        let (result, ()) = tokio::join!(request(client, uid, JID), serve);
        assert!(result.is_ok());
        assert!(matches!(
            verified_link(&body, "01984d90-3210-7143-b97e-201a446a1661"),
            Err(Error::DifferentJournal)
        ));
        assert!(verified_link(b"{}", JID).is_err());
        for malformed in ["", "invalid", "01984d90-3210-7143-b97e-201a446a166z"] {
            let reply =
                serde_json::to_vec(&serde_json::json!({"jid":malformed,"fragment":""})).unwrap();
            assert!(matches!(
                verified_link(&reply, JID),
                Err(Error::BadInvitation)
            ));
            assert_eq!(check_jid(malformed), Err(Error::BadInvitation));
        }
        for route in [
            Route::Direct {
                addresses: vec![Ipv4Addr::LOCALHOST, Ipv4Addr::new(192, 168, 1, 8)],
                port: 21000,
            },
            Route::Relay(spl_core::pairlink::DEFAULT_RELAY_ORIGIN.to_owned()),
        ] {
            assert!(matches!(
                verified_link(&response(route), JID),
                Err(Error::BadInvitation)
            ));
        }
    }

    #[tokio::test]
    async fn occupied_or_damaged_slot_never_requests_a_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("local.sock");
        let listener = tokio::net::UnixListener::bind(&path).unwrap();
        let lock = crate::private_link::PrivateStateLock::acquire(dir.path()).unwrap();
        crate::private_link::persistent::fixture(&lock, false);
        for occupied in [true, false] {
            if !occupied {
                std::fs::write(
                    dir.path().join(crate::private_link::CREDENTIALS_FILENAME),
                    b"bad",
                )
                .unwrap();
            }
            let result = begin(
                Slot::with_lock(lock.try_clone().unwrap()),
                &path,
                JID,
                "test",
                Instant::now() + std::time::Duration::from_secs(1),
            )
            .await;
            assert_eq!(
                result.err(),
                Some(if occupied {
                    Error::Occupied
                } else {
                    Error::Storage
                })
            );
        }
        assert!(listener.into_std().unwrap().accept().is_err());
    }
}
