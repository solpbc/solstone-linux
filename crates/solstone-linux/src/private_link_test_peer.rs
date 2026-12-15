// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU8, AtomicUsize, Ordering},
    },
};

use rcgen::{
    BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair, KeyUsagePurpose,
    PKCS_ECDSA_P256_SHA256,
};
use rustls::{
    CertificateError, DigitallySignedStruct, DistinguishedName, OtherError, RootCertStore,
    ServerConfig, SignatureScheme,
    client::danger::HandshakeSignatureValid,
    pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, UnixTime},
    server::{
        WebPkiClientVerifier,
        danger::{ClientCertVerified, ClientCertVerifier},
    },
};
use spl_core::{
    frame::{
        FLAG_CLOSE, FLAG_DATA, FLAG_OPEN, FLAG_RESET, FLAG_WINDOW, Frame, FrameDecoder,
        RECOMMENDED_CHUNK,
    },
    mux::INITIAL_WINDOW,
};
use spl_transport::credential::{Credential, EndpointAddr};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Notify,
    task::JoinHandle,
};
use tokio_rustls::{TlsAcceptor, server::TlsStream};

#[derive(Clone)]
pub(crate) struct PeerRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

#[derive(Clone)]
pub(crate) struct PeerResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    gate: Option<Arc<Notify>>,
    nonblocking_gate: Option<Arc<std::sync::atomic::AtomicBool>>,
    body_gate: Option<Arc<std::sync::atomic::AtomicBool>>,
}

#[cfg(feature = "full-tests")]
impl PeerResponse {
    pub(crate) fn plain(status: u16, body: Vec<u8>) -> Self {
        plain_response(status, body)
    }

    pub(crate) fn with_nonblocking_gate(
        mut self,
        gate: Arc<std::sync::atomic::AtomicBool>,
    ) -> Self {
        self.nonblocking_gate = Some(gate);
        self
    }
}

type PeerHandler = Arc<dyn Fn(&PeerRequest) -> Option<PeerResponse> + Send + Sync>;

enum QueuedResponse {
    Static(PeerResponse),
    DayCustody(crate::test_support::DayCustodyFixture),
}

struct OutboundResponse {
    bytes: Vec<u8>,
    offset: usize,
    credit: usize,
    body_offset: usize,
    body_gate: Option<Arc<std::sync::atomic::AtomicBool>>,
}

#[derive(Clone)]
struct PeerState {
    routes: Arc<Mutex<std::collections::HashMap<String, PeerResponse>>>,
    handler: Arc<Mutex<Option<PeerHandler>>>,
    responses: Arc<Mutex<VecDeque<QueuedResponse>>>,
    requests: Arc<Mutex<Vec<PeerRequest>>>,
    request_arrived: Arc<Notify>,
    accepted: Arc<AtomicUsize>,
    response_gate_changed: Arc<Notify>,
    hold_request_credit: Arc<std::sync::atomic::AtomicBool>,
    request_credit_changed: Arc<Notify>,
    max_request_staged: Arc<AtomicUsize>,
    request_staged_changed: Arc<Notify>,
    refusal_alert: Arc<AtomicU8>,
    negotiated_groups: Arc<Mutex<Vec<rustls::NamedGroup>>>,
}

pub(crate) struct BoundListener {
    port: u16,
    accepted: Arc<AtomicUsize>,
}

impl BoundListener {
    pub(crate) fn port(&self) -> u16 {
        self.port
    }

    pub(crate) fn accepts(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }
}

pub(crate) struct PrivateLinkPeer {
    credential: Credential,
    client_der: Vec<u8>,
    acceptor: TlsAcceptor,
    state: PeerState,
    task: JoinHandle<()>,
    extra_tasks: Arc<Mutex<Vec<JoinHandle<()>>>>,
}

fn classical_x25519_provider() -> Arc<rustls::crypto::CryptoProvider> {
    let mut provider = rustls::crypto::aws_lc_rs::default_provider();
    provider.kx_groups = vec![rustls::crypto::aws_lc_rs::kx_group::X25519];
    Arc::new(provider)
}

impl PrivateLinkPeer {
    pub(crate) async fn start() -> Self {
        Self::start_with_provider(classical_x25519_provider()).await
    }

    pub(crate) async fn start_with_provider(provider: Arc<rustls::crypto::CryptoProvider>) -> Self {
        Self::start_fixture(provider, false).await
    }

    #[cfg(all(feature = "spl2", feature = "full-tests"))]
    pub(crate) async fn start_keyed() -> Self {
        Self::start_fixture(
            Arc::new(rustls::crypto::aws_lc_rs::default_provider()),
            true,
        )
        .await
    }

    async fn start_fixture(provider: Arc<rustls::crypto::CryptoProvider>, keyed: bool) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let refusal_alert = Arc::new(AtomicU8::new(0));
        let (credential, client_der, acceptor) = credential_and_acceptor(
            listener.local_addr().unwrap().port(),
            refusal_alert.clone(),
            provider,
        );
        let acceptor = if keyed {
            let key = KeyPair::generate_for(&rcgen::PKCS_ECDSA_P384_SHA384).unwrap();
            let cert = CertificateParams::default().self_signed(&key).unwrap();
            let mut config = ServerConfig::builder_with_provider(Arc::new(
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
            config.alpn_protocols = vec![b"solstone-spl/2".to_vec()];
            config.send_tls13_tickets = 0;
            TlsAcceptor::from(Arc::new(config))
        } else {
            acceptor
        };
        let state = PeerState {
            routes: Arc::new(Mutex::new(std::collections::HashMap::new())),
            handler: Arc::new(Mutex::new(None)),
            responses: Arc::new(Mutex::new(VecDeque::new())),
            requests: Arc::new(Mutex::new(Vec::new())),
            request_arrived: Arc::new(Notify::new()),
            accepted: Arc::new(AtomicUsize::new(0)),
            response_gate_changed: Arc::new(Notify::new()),
            hold_request_credit: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            request_credit_changed: Arc::new(Notify::new()),
            max_request_staged: Arc::new(AtomicUsize::new(0)),
            request_staged_changed: Arc::new(Notify::new()),
            refusal_alert,
            negotiated_groups: Arc::new(Mutex::new(Vec::new())),
        };
        let task_state = state.clone();
        let task_acceptor = acceptor.clone();
        let task = tokio::spawn(async move {
            let mut carriers = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    accepted = listener.accept() => {
                        let Ok((stream, _)) = accepted else { break; };
                        task_state.accepted.fetch_add(1, Ordering::SeqCst);
                        let acceptor = task_acceptor.clone();
                        let state = task_state.clone();
                        carriers.spawn(async move {
                            if let Ok(tls) = acceptor.accept(stream).await {
                                if let Some(group) = tls.get_ref().1.negotiated_key_exchange_group() {
                                    state.negotiated_groups.lock().unwrap().push(group.name());
                                }
                                let mut tls=tls;
                                if keyed && !admit_fixture(&mut tls).await{return;}
                                let _ = serve_carrier(tls, &state).await;
                            }
                        });
                    }
                    _ = carriers.join_next(), if !carriers.is_empty() => {}
                }
            }
        });
        Self {
            credential,
            client_der,
            acceptor,
            state,
            task,
            extra_tasks: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(crate) fn negotiated_groups(&self) -> Vec<rustls::NamedGroup> {
        self.state.negotiated_groups.lock().unwrap().clone()
    }

    pub(crate) fn credential(&self) -> Credential {
        self.credential.clone()
    }
    pub(crate) fn client_der(&self) -> &[u8] {
        &self.client_der
    }
    #[cfg(feature = "full-tests")]
    pub(crate) fn set_handler(
        &self,
        handler: impl Fn(&PeerRequest) -> Option<PeerResponse> + Send + Sync + 'static,
    ) {
        *self.state.handler.lock().unwrap() = Some(Arc::new(handler));
    }
    pub(crate) fn set_route(&self, path: &str, status: u16, body: Vec<u8>) {
        self.state
            .routes
            .lock()
            .unwrap()
            .insert(path.to_owned(), plain_response(status, body));
    }
    pub(crate) fn set_route_headers(
        &self,
        path: &str,
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    ) {
        let mut response = plain_response(status, body);
        response.headers = headers;
        self.state
            .routes
            .lock()
            .unwrap()
            .insert(path.to_owned(), response);
    }
    pub(crate) fn set_pending_route(
        &self,
        path: &str,
        status: u16,
        body: Vec<u8>,
        gate: Arc<std::sync::atomic::AtomicBool>,
        body_only: bool,
    ) {
        let mut response = plain_response(status, body);
        if body_only {
            response.body_gate = Some(gate);
        } else {
            response.nonblocking_gate = Some(gate);
        }
        self.state
            .routes
            .lock()
            .unwrap()
            .insert(path.to_owned(), response);
    }

    pub(crate) fn enqueue_response(&self, status: u16, body: impl Into<Vec<u8>>) {
        self.state
            .responses
            .lock()
            .unwrap()
            .push_back(QueuedResponse::Static(PeerResponse {
                status,
                headers: Vec::new(),
                body: body.into(),
                gate: None,
                nonblocking_gate: None,
                body_gate: None,
            }));
    }

    pub(crate) fn enqueue_day_custody(&self, fixture: crate::test_support::DayCustodyFixture) {
        let mut guard = self.state.responses.lock().unwrap();
        guard.retain(|q| match q {
            QueuedResponse::DayCustody(existing) => existing.day != fixture.day,
            QueuedResponse::Static(_) => true,
        });
        guard.push_back(QueuedResponse::DayCustody(fixture));
    }

    pub(crate) fn enqueue_gated_response(
        &self,
        status: u16,
        body: impl Into<Vec<u8>>,
        gate: Arc<Notify>,
    ) {
        self.state
            .responses
            .lock()
            .unwrap()
            .push_back(QueuedResponse::Static(PeerResponse {
                status,
                headers: Vec::new(),
                body: body.into(),
                gate: Some(gate),
                nonblocking_gate: None,
                body_gate: None,
            }));
    }
    pub(crate) fn gate_next_response_nonblocking(&self, gate: Arc<std::sync::atomic::AtomicBool>) {
        self.state
            .responses
            .lock()
            .unwrap()
            .front_mut()
            .and_then(|response| match response {
                QueuedResponse::Static(response) => Some(response),
                QueuedResponse::DayCustody(_) => None,
            })
            .expect("static response to gate")
            .nonblocking_gate = Some(gate);
    }
    pub(crate) fn gate_queued_response_nonblocking(
        &self,
        index: usize,
        gate: Arc<std::sync::atomic::AtomicBool>,
    ) {
        self.state
            .responses
            .lock()
            .unwrap()
            .get_mut(index)
            .and_then(|response| match response {
                QueuedResponse::Static(response) => Some(response),
                QueuedResponse::DayCustody(_) => None,
            })
            .expect("static response to gate")
            .nonblocking_gate = Some(gate);
    }
    pub(crate) fn notify_response_gates(&self) {
        self.state.response_gate_changed.notify_waiters();
    }
    pub(crate) fn hold_request_credit(&self) {
        self.state
            .hold_request_credit
            .store(true, Ordering::Release);
    }
    pub(crate) fn release_request_credit(&self) {
        self.state
            .hold_request_credit
            .store(false, Ordering::Release);
        self.state.request_credit_changed.notify_waiters();
    }
    pub(crate) fn max_request_staged(&self) -> usize {
        self.state.max_request_staged.load(Ordering::Acquire)
    }
    pub(crate) async fn wait_for_request_staged_at_least(&self, count: usize) {
        loop {
            let notified = self.state.request_staged_changed.notified();
            if self.max_request_staged() >= count {
                return;
            }
            notified.await;
        }
    }
    pub(crate) fn requests(&self) -> Vec<PeerRequest> {
        self.state.requests.lock().unwrap().clone()
    }
    pub(crate) fn accepted_carriers(&self) -> usize {
        self.state.accepted.load(Ordering::SeqCst)
    }
    pub(crate) async fn wait_for_requests(&self, count: usize) {
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            loop {
                let notified = self.state.request_arrived.notified();
                if self.requests().len() >= count {
                    return;
                }
                notified.await;
            }
        })
        .await
        .unwrap();
    }
    pub(crate) async fn bind_another_listener(&self) -> BoundListener {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let accepted = Arc::new(AtomicUsize::new(0));
        let task_accepted = Arc::clone(&accepted);
        let acceptor = self.acceptor.clone();
        let task_state = self.state.clone();
        let task = tokio::spawn(async move {
            let mut carriers = tokio::task::JoinSet::new();
            loop {
                tokio::select! {
                    res = listener.accept() => {
                        let Ok((stream, _)) = res else { break; };
                        task_accepted.fetch_add(1, Ordering::SeqCst);
                        let acceptor = acceptor.clone();
                        let state = task_state.clone();
                        carriers.spawn(async move {
                            if let Ok(tls) = acceptor.accept(stream).await {
                                let _ = serve_carrier(tls, &state).await;
                            }
                        });
                    }
                    _ = carriers.join_next(), if !carriers.is_empty() => {}
                }
            }
        });
        self.extra_tasks.lock().unwrap().push(task);
        BoundListener { port, accepted }
    }

    pub(crate) async fn shutdown(self) {
        self.task.abort();
        let _ = self.task.await;
        let extra_tasks: Vec<_> = self.extra_tasks.lock().unwrap().drain(..).collect();
        for task in extra_tasks {
            task.abort();
            let _ = task.await;
        }
    }

    /// Refuse every later client certificate after the TLS 1.3 handshake, the way a journal
    /// does: 49 (access denied), 46 (certificate unknown) or 48 (unknown CA, any other code).
    pub(crate) fn refuse_handshakes_with_alert(&self, description: u8) {
        self.state
            .refusal_alert
            .store(description, Ordering::SeqCst);
    }
}

/// A journal-like client verifier: the real chain check, then an optional refusal.
#[derive(Debug)]
struct RefusingVerifier {
    inner: Arc<dyn ClientCertVerifier>,
    refusal: Arc<AtomicU8>,
}

impl ClientCertVerifier for RefusingVerifier {
    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        self.inner.root_hint_subjects()
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        now: UnixTime,
    ) -> Result<ClientCertVerified, rustls::Error> {
        let verified = self
            .inner
            .verify_client_cert(end_entity, intermediates, now)?;
        let error = match self.refusal.load(Ordering::SeqCst) {
            0 => return Ok(verified),
            49 => CertificateError::ApplicationVerificationFailure,
            46 => CertificateError::Other(OtherError(Arc::new(io::Error::other(
                "authorization unreadable",
            )))),
            48 => CertificateError::UnknownIssuer,
            other => panic!("unsupported refusal alert {other}"),
        };
        Err(rustls::Error::InvalidCertificate(error))
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn credential_and_acceptor(
    port: u16,
    refusal: Arc<AtomicU8>,
    provider: Arc<rustls::crypto::CryptoProvider>,
) -> (Credential, Vec<u8>, TlsAcceptor) {
    let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
    ];
    let ca = ca_params.self_signed(&ca_key).unwrap();
    let server_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut server_params = CertificateParams::new(vec!["spl.local".into()]).unwrap();
    server_params
        .extended_key_usages
        .push(ExtendedKeyUsagePurpose::ServerAuth);
    let server = server_params.signed_by(&server_key, &ca, &ca_key).unwrap();
    let client_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut client_params = CertificateParams::new(vec!["observer.test".into()]).unwrap();
    client_params
        .extended_key_usages
        .push(ExtendedKeyUsagePurpose::ClientAuth);
    let client = client_params.signed_by(&client_key, &ca, &ca_key).unwrap();
    let client_der = client.der().to_vec();
    let ca_der = CertificateDer::from(ca.der().to_vec());
    let mut roots = RootCertStore::empty();
    roots.add(ca_der.clone()).unwrap();
    let verifier = WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider.clone())
        .build()
        .unwrap();
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_client_cert_verifier(Arc::new(RefusingVerifier {
            inner: verifier,
            refusal,
        }))
        .with_single_cert(
            vec![CertificateDer::from(server.der().to_vec()), ca_der.clone()],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(server_key.serialize_der())),
        )
        .unwrap();
    (
        Credential {
            client_key_pem: client_key.serialize_pem(),
            client_cert_pem: client.pem(),
            ca_chain_pem: vec![ca.pem()],
            ca_fp_prefix: spl_core::ca::sha256(ca_der.as_ref())[..16].to_vec(),
            instance_id: spl_core::relay_window::jid_from_spki(
                &spl_core::ca::extract_spki_der(ca_der.as_ref()).unwrap(),
            )
            .unwrap(),
            home_label: "test home".into(),
            endpoints: vec![EndpointAddr {
                host: "127.0.0.1".into(),
                port,
            }],
            home_attestation: None,
            local_endpoints: None,
            relay_origin: None,
            device_token: None,
            device_token_expires_at: None,
        },
        client_der,
        TlsAcceptor::from(Arc::new(config)),
    )
}

async fn admit_fixture(tls: &mut TlsStream<TcpStream>) -> bool {
    use spl_core::proof::{Auth, Lookup, Verified};
    let binding = tls
        .get_ref()
        .1
        .export_keying_material([0; 32], b"EXPORTER-Channel-Binding", Some(&[]))
        .unwrap();
    let mut wire = [0; 51];
    tls.read_exact(&mut wire).await.unwrap();
    let auth = Auth::decode(&wire, binding).unwrap();
    let Ok(Verified::Live(proof)) = auth.verify(Lookup::Live {
        id: [17; 16],
        dev: &[17; 32],
        mig: &[18; 32],
    }) else {
        return false;
    };
    tls.write_all(&proof.authorized()).await.unwrap();
    tls.flush().await.unwrap();
    true
}

async fn serve_carrier(mut tls: TlsStream<TcpStream>, state: &PeerState) -> io::Result<()> {
    let mut decoder = FrameDecoder::new();
    let mut requests: HashMap<u32, Vec<u8>> = HashMap::new();
    let mut outbound: HashMap<u32, OutboundResponse> = HashMap::new();
    let mut gated: HashMap<u32, PeerResponse> = HashMap::new();
    let mut pending_request_credit: HashMap<u32, usize> = HashMap::new();
    let mut buffer = [0; 16 * 1024];
    loop {
        let count = tokio::select! {
            count = tls.read(&mut buffer) => count?,
            () = state.response_gate_changed.notified() => {
                let ready = gated
                    .iter()
                    .filter(|(_, response)| {
                        response
                            .nonblocking_gate
                            .as_ref()
                            .is_none_or(|gate| gate.load(Ordering::Acquire))
                    })
                    .map(|(stream, _)| *stream)
                    .collect::<Vec<_>>();
                for stream in ready {
                    let mut response = encode_response(gated.remove(&stream).unwrap());
                    flush_response(&mut tls, stream, &mut response).await?;
                    if response.offset != response.bytes.len() {
                        outbound.insert(stream, response);
                    }
                }
                for stream in outbound.keys().copied().collect::<Vec<_>>() {
                    let response = outbound.get_mut(&stream).unwrap();
                    flush_response(&mut tls, stream, response).await?;
                    if response.offset == response.bytes.len() { outbound.remove(&stream); }
                }
                continue;
            }
            () = state.request_credit_changed.notified() => {
                if !state.hold_request_credit.load(Ordering::Acquire) {
                    for (stream, credit) in pending_request_credit.drain() {
                        write_frame(&mut tls, Frame::window(stream, credit as u32)).await?;
                    }
                }
                continue;
            }
        };
        if count == 0 {
            return Ok(());
        }
        decoder.feed(&buffer[..count]);
        for frame in decoder
            .drain()
            .map_err(|_| io::Error::other("frame decode"))?
        {
            if let Some(pong) = frame.control_pong() {
                write_frame(&mut tls, pong).await?;
                continue;
            }
            if frame.flags & FLAG_OPEN != 0 {
                requests.entry(frame.stream_id).or_default();
            }
            if frame.flags & FLAG_DATA != 0 {
                let request = requests.entry(frame.stream_id).or_default();
                request.extend_from_slice(&frame.payload);
                state
                    .max_request_staged
                    .fetch_max(request.len(), Ordering::AcqRel);
                state.request_staged_changed.notify_waiters();
                if state.hold_request_credit.load(Ordering::Acquire) {
                    *pending_request_credit.entry(frame.stream_id).or_default() +=
                        frame.payload.len();
                } else {
                    write_frame(
                        &mut tls,
                        Frame::window(frame.stream_id, frame.payload.len() as u32),
                    )
                    .await?;
                }
            }
            if frame.flags & FLAG_CLOSE != 0 {
                let raw = requests.remove(&frame.stream_id).unwrap_or_default();
                let request = parse_request(&raw);
                if let Some(request) = &request {
                    state.requests.lock().unwrap().push(request.clone());
                    state.request_arrived.notify_waiters();
                }
                let response = next_response(state, request.as_ref());
                if let Some(gate) = &response.gate {
                    gate.notified().await;
                }
                if response
                    .nonblocking_gate
                    .as_ref()
                    .is_some_and(|gate| !gate.load(Ordering::Acquire))
                {
                    gated.insert(frame.stream_id, response);
                    continue;
                }
                let mut response = encode_response(response);
                flush_response(&mut tls, frame.stream_id, &mut response).await?;
                if response.offset != response.bytes.len() {
                    outbound.insert(frame.stream_id, response);
                }
            }
            if frame.flags & FLAG_RESET != 0 {
                requests.remove(&frame.stream_id);
            }
            if frame.flags & FLAG_WINDOW != 0
                && let (Some(credit), Some(response)) =
                    (frame.window_credit(), outbound.get_mut(&frame.stream_id))
            {
                response.credit = response.credit.saturating_add(credit as usize);
                flush_response(&mut tls, frame.stream_id, response).await?;
                if response.offset == response.bytes.len() {
                    outbound.remove(&frame.stream_id);
                }
            }
        }
    }
}

fn auto_ingest_response(request: &PeerRequest) -> PeerResponse {
    use sha2::{Digest, Sha256};
    let body = &request.body;
    let mut descriptors = Vec::new();
    let mut segment_name = "143000_1".to_string();

    if let Some(content_type) = request
        .headers
        .iter()
        .find(|(h, _)| h.eq_ignore_ascii_case("content-type"))
        && let Some((_, boundary)) = content_type.1.split_once("boundary=")
    {
        let boundary = boundary.trim_matches('"');
        let delimiter = format!("--{boundary}");
        let delimiter_bytes = delimiter.as_bytes();
        let mut cursor = 0;
        while let Some(start_idx) = body[cursor..]
            .windows(delimiter_bytes.len())
            .position(|w| w == delimiter_bytes)
        {
            let part_start = cursor + start_idx + delimiter_bytes.len();
            if part_start + 2 >= body.len() || &body[part_start..part_start + 2] == b"--" {
                break;
            }
            let next_delim = body[part_start..]
                .windows(delimiter_bytes.len())
                .position(|w| w == delimiter_bytes);
            let part_end = if let Some(pos) = next_delim {
                let raw_end = part_start + pos;
                if raw_end >= 2 && &body[raw_end - 2..raw_end] == b"\r\n" {
                    raw_end - 2
                } else {
                    raw_end
                }
            } else {
                body.len()
            };

            let part = &body[part_start..part_end];
            if let Some(header_end_pos) = part.windows(4).position(|w| w == b"\r\n\r\n") {
                let header_bytes = &part[..header_end_pos];
                let content_bytes = &part[header_end_pos + 4..];
                let header_str = String::from_utf8_lossy(header_bytes);

                if header_str.contains("name=\"envelope\"") {
                    if let Ok(json) = serde_json::from_slice::<serde_json::Value>(content_bytes)
                        && let Some(seg) = json.get("segment").and_then(|s| s.as_str())
                    {
                        segment_name = seg.to_string();
                    }
                } else if header_str.contains("name=\"files\"") {
                    let filename = if let Some((_, rest)) = header_str.split_once("filename=\"") {
                        rest.split('"').next().unwrap_or("file")
                    } else {
                        "file"
                    };
                    let size = content_bytes.len() as u64;
                    let sha256 = format!("{:x}", Sha256::digest(content_bytes));
                    descriptors.push(serde_json::json!({
                        "submitted": filename,
                        "written": filename,
                        "size": size,
                        "sha256": sha256,
                        "disposition": "written"
                    }));
                }
            }

            cursor = part_start;
        }
    }

    let payload = serde_json::json!({
        "status": "ok",
        "segment": segment_name,
        "file_descriptors": descriptors
    });
    plain_response(200, payload.to_string().into_bytes())
}

fn next_response(state: &PeerState, request: Option<&PeerRequest>) -> PeerResponse {
    let Some(request) = request else {
        return pop_static_response(state);
    };
    let handler = state.handler.lock().unwrap().clone();
    if let Some(handler) = handler
        && let Some(response) = handler(request)
    {
        return response;
    }
    if let Some(response) = state.routes.lock().unwrap().get(&request.path).cloned() {
        return response;
    }
    // Optional About has its own route and never consumes a metadata fixture.
    if request.path == "/api/system/about" {
        return plain_response(404, Vec::new());
    }
    if let Some(day) = request.path.strip_prefix("/app/devices/ingest/segments/") {
        let mut guard = state.responses.lock().unwrap();
        if let Some(pos) = guard.iter().position(|q| match q {
            QueuedResponse::DayCustody(f) => f.day == day,
            QueuedResponse::Static(_) => false,
        }) && let Some(QueuedResponse::DayCustody(fixture)) = guard.remove(pos)
        {
            let (status, body) = fixture.response();
            return plain_response(status, body);
        }
        if let Some(pos) = guard
            .iter()
            .position(|q| matches!(q, QueuedResponse::DayCustody(_)))
            && let Some(QueuedResponse::DayCustody(fixture)) = guard.remove(pos)
        {
            let (status, body) = fixture.response();
            return plain_response(status, body);
        }
        if let Some(QueuedResponse::Static(response)) = guard.pop_front() {
            return response;
        }
        return plain_response(404, Vec::new());
    }
    if request.path == "/app/devices/ingest" && request.method == "POST" {
        let mut guard = state.responses.lock().unwrap();
        if let Some(mut response) = guard.pop_front().and_then(|q| match q {
            QueuedResponse::Static(r) => Some(r),
            QueuedResponse::DayCustody(_) => None,
        }) {
            if response.status == 200
                && let Ok(mut val) = serde_json::from_slice::<serde_json::Value>(&response.body)
                && let Some(obj) = val.as_object_mut()
                && !obj.contains_key("file_descriptors")
            {
                let auto = auto_ingest_response(request);
                if let Ok(auto_val) = serde_json::from_slice::<serde_json::Value>(&auto.body)
                    && let Some(fds) = auto_val.get("file_descriptors")
                {
                    obj.insert("file_descriptors".to_string(), fds.clone());
                    response.body = serde_json::to_vec(&obj).unwrap();
                }
            }
            return response;
        }
        drop(guard);
        return auto_ingest_response(request);
    }
    if request.path == "/api/system/status" {
        let mut guard = state.responses.lock().unwrap();
        if matches!(guard.front(), Some(QueuedResponse::Static(_)))
            && let Some(QueuedResponse::Static(response)) = guard.pop_front()
        {
            return response;
        }
        return plain_response(
            200,
            serde_json::json!({"version": {"current": "1.0.0"}})
                .to_string()
                .into_bytes(),
        );
    }
    if request.path == "/app/network/local-endpoints" {
        return plain_response(404, Vec::new());
    }
    if request.path == "/app/network/api/clients/self"
        || request.path == "/app/network/api/relay/access"
    {
        let mut guard = state.responses.lock().unwrap();
        if matches!(guard.front(), Some(QueuedResponse::Static(_)))
            && let Some(QueuedResponse::Static(res)) = guard.pop_front()
        {
            return res;
        }
        return plain_response(404, Vec::new());
    }
    pop_static_response(state)
}

fn pop_static_response(state: &PeerState) -> PeerResponse {
    let mut guard = state.responses.lock().unwrap();
    if matches!(guard.front(), Some(QueuedResponse::Static(_)))
        && let Some(QueuedResponse::Static(response)) = guard.pop_front()
    {
        return response;
    }
    plain_response(500, Vec::new())
}

fn plain_response(status: u16, body: Vec<u8>) -> PeerResponse {
    PeerResponse {
        status,
        headers: Vec::new(),
        body,
        gate: None,
        nonblocking_gate: None,
        body_gate: None,
    }
}

async fn write_frame(tls: &mut TlsStream<TcpStream>, frame: Frame) -> io::Result<()> {
    tls.write_all(
        &frame
            .encode()
            .map_err(|_| io::Error::other("frame encode"))?,
    )
    .await
}

fn encode_response(response: PeerResponse) -> OutboundResponse {
    let mut head = format!("HTTP/1.1 {} OK\r\n", response.status);
    for (name, value) in response.headers {
        head.push_str(&name);
        head.push_str(": ");
        head.push_str(&value);
        head.push_str("\r\n");
    }
    head.push_str(&format!("content-length: {}\r\n\r\n", response.body.len()));
    let body_offset = head.len();
    let mut bytes = head.into_bytes();
    bytes.extend(response.body);
    OutboundResponse {
        bytes,
        offset: 0,
        credit: INITIAL_WINDOW,
        body_offset,
        body_gate: response.body_gate,
    }
}

async fn flush_response(
    tls: &mut TlsStream<TcpStream>,
    stream: u32,
    response: &mut OutboundResponse,
) -> io::Result<()> {
    while response.offset < response.bytes.len() && response.credit > 0 {
        let end_limit = if response
            .body_gate
            .as_ref()
            .is_some_and(|gate| !gate.load(Ordering::Acquire))
        {
            response.body_offset
        } else {
            response.bytes.len()
        };
        if response.offset >= end_limit {
            break;
        }
        let count = (end_limit - response.offset)
            .min(RECOMMENDED_CHUNK)
            .min(response.credit);
        let end = response.offset + count;
        let last = end == response.bytes.len();
        write_frame(
            tls,
            Frame::new(
                stream,
                FLAG_DATA | if last { FLAG_CLOSE } else { 0 },
                response.bytes[response.offset..end].to_vec(),
            ),
        )
        .await?;
        response.offset = end;
        response.credit -= count;
    }
    Ok(())
}

fn parse_request(raw: &[u8]) -> Option<PeerRequest> {
    let split = raw.windows(4).position(|part| part == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..split]).ok()?;
    let mut lines = head.split("\r\n");
    let mut request = lines.next()?.split_whitespace();
    let method = request.next()?.to_owned();
    let path = request.next()?.to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_owned(), value.trim().to_owned()))
        .collect();
    Some(PeerRequest {
        method,
        path,
        headers,
        body: raw[split + 4..].to_vec(),
    })
}

#[cfg(test)]
mod hybrid_tls_tests {
    use super::*;
    use rustls::pki_types::ServerName;
    use rustls::pki_types::pem::PemObject;
    use rustls::{ClientConfig, NamedGroup};
    use serde::{Deserialize, Serialize};
    use tokio_rustls::TlsConnector;

    fn hybrid_server_provider() -> Arc<rustls::crypto::CryptoProvider> {
        let mut provider = rustls::crypto::aws_lc_rs::default_provider();
        // Order classical X25519 ahead of X25519MLKEM768 so hybrid selection proves
        // the client's own preference rather than server group order.
        provider.kx_groups = vec![
            rustls::crypto::aws_lc_rs::kx_group::X25519,
            rustls::crypto::aws_lc_rs::kx_group::X25519MLKEM768,
        ];
        Arc::new(provider)
    }

    #[tokio::test]
    async fn operational_mtls_prefers_hybrid_falls_back_classical_and_rejects_bad_pin() {
        let hybrid_peer = PrivateLinkPeer::start_with_provider(hybrid_server_provider()).await;
        hybrid_peer.set_route("/api/system/status", 200, b"{\"ok\":true}".to_vec());
        let cred = hybrid_peer.credential();

        let client = spl_transport::TransportClient::new(cred.clone(), None).unwrap();
        let resp = client
            .request(
                "GET",
                "/api/system/status",
                &[],
                &[],
                spl_transport::RequestOptions::default(),
            )
            .await
            .expect("hybrid operational mTLS request must succeed");
        assert_eq!(resp.response.status, 200);
        assert_eq!(
            hybrid_peer.negotiated_groups(),
            vec![NamedGroup::X25519MLKEM768]
        );

        // Negative twin: a classical-only (X25519) client against the SAME hybrid-capable
        // server must negotiate X25519, proving the server genuinely offers both groups.
        let mut roots = RootCertStore::empty();
        for ca_pem in &cred.ca_chain_pem {
            for cert in spl_transport::tls::parse_certs(ca_pem).unwrap() {
                roots.add(cert).unwrap();
            }
        }
        let client_certs = spl_transport::tls::parse_certs(&cred.client_cert_pem).unwrap();
        let client_key = PrivateKeyDer::from_pem_slice(cred.client_key_pem.as_bytes()).unwrap();
        let classical_client_cfg = ClientConfig::builder_with_provider(classical_x25519_provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_root_certificates(roots)
            .with_client_auth_cert(client_certs, client_key)
            .unwrap();
        let tcp = TcpStream::connect(("127.0.0.1", cred.endpoints[0].port))
            .await
            .unwrap();
        let server_name = ServerName::try_from("spl.local").unwrap();
        let tls = TlsConnector::from(Arc::new(classical_client_cfg))
            .connect(server_name, tcp)
            .await
            .expect("classical-only client must complete handshake with hybrid-capable peer");
        assert_eq!(
            tls.get_ref()
                .1
                .negotiated_key_exchange_group()
                .map(|g| g.name()),
            Some(NamedGroup::X25519)
        );
        drop(tls);

        // Negative security: a tampered CA fingerprint pin must still fail closed.
        let mut bad_pin_cred = cred.clone();
        bad_pin_cred.ca_fp_prefix[0] ^= 0xff;
        let bad_client = spl_transport::TransportClient::new(bad_pin_cred, None).unwrap();
        assert!(
            bad_client
                .request(
                    "GET",
                    "/api/system/status",
                    &[],
                    &[],
                    spl_transport::RequestOptions::default(),
                )
                .await
                .is_err(),
            "wrong CA fingerprint pin must fail closed"
        );

        // Classical-only peer: production client must fall back cleanly to X25519.
        let classical_peer = PrivateLinkPeer::start().await;
        classical_peer.set_route("/api/system/status", 200, b"{\"ok\":true}".to_vec());
        let classical_client =
            spl_transport::TransportClient::new(classical_peer.credential(), None).unwrap();
        let classical_resp = classical_client
            .request(
                "GET",
                "/api/system/status",
                &[],
                &[],
                spl_transport::RequestOptions::default(),
            )
            .await
            .expect("classical fallback mTLS request must succeed");
        assert_eq!(classical_resp.response.status, 200);
        assert_eq!(classical_peer.negotiated_groups(), vec![NamedGroup::X25519]);

        hybrid_peer.shutdown().await;
        classical_peer.shutdown().await;
    }

    #[derive(Deserialize)]
    struct TestPairRequest {
        csr: String,
    }

    #[derive(Serialize)]
    struct TestPairResponse {
        client_cert: String,
        ca_chain: Vec<String>,
        instance_id: String,
        home_label: String,
        fingerprint: String,
    }

    struct PairingPeer {
        link: String,
        bad_pin_link: String,
        groups: Arc<Mutex<Vec<NamedGroup>>>,
        task: JoinHandle<()>,
    }

    impl PairingPeer {
        async fn start(provider: Arc<rustls::crypto::CryptoProvider>) -> Self {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
            let port = listener.local_addr().unwrap().port();

            let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
            let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
            ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
            ca_params.key_usages = vec![
                KeyUsagePurpose::DigitalSignature,
                KeyUsagePurpose::KeyCertSign,
            ];
            let ca = ca_params.self_signed(&ca_key).unwrap();
            let ca_pem = ca.pem();
            let ca_der = CertificateDer::from(ca.der().to_vec());

            let server_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
            let mut server_params = CertificateParams::new(vec!["spl.local".into()]).unwrap();
            server_params
                .extended_key_usages
                .push(ExtendedKeyUsagePurpose::ServerAuth);
            let server = server_params.signed_by(&server_key, &ca, &ca_key).unwrap();

            let config = ServerConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .unwrap()
                .with_no_client_auth()
                .with_single_cert(
                    vec![CertificateDer::from(server.der().to_vec()), ca_der.clone()],
                    PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(server_key.serialize_der())),
                )
                .unwrap();
            let acceptor = TlsAcceptor::from(Arc::new(config));

            let mut blob = vec![0x04, 0x01, 127, 0, 0, 1];
            blob.extend_from_slice(&port.to_be_bytes());
            blob.extend_from_slice(&[0x22; 16]);
            let ca_fp = spl_core::ca::sha256(ca_der.as_ref());
            blob.extend_from_slice(&ca_fp[..16]);
            let link = spl_core::crockford::encode(&blob);

            let mut bad_blob = blob;
            let last = bad_blob.len() - 1;
            bad_blob[last] ^= 0xff;
            let bad_pin_link = spl_core::crockford::encode(&bad_blob);

            let jid = spl_core::relay_window::jid_from_spki(
                &spl_core::ca::extract_spki_der(ca_der.as_ref()).unwrap(),
            )
            .unwrap();
            let groups = Arc::new(Mutex::new(Vec::new()));
            let task_groups = groups.clone();
            let ca_arc = Arc::new(ca);
            let ca_key_arc = Arc::new(ca_key);

            let task = tokio::spawn(async move {
                loop {
                    let Ok((stream, _)) = listener.accept().await else {
                        break;
                    };
                    let acceptor = acceptor.clone();
                    let groups = task_groups.clone();
                    let ca = ca_arc.clone();
                    let ca_key = ca_key_arc.clone();
                    let ca_pem = ca_pem.clone();
                    let jid = jid.clone();
                    tokio::spawn(async move {
                        let Ok(mut tls) = acceptor.accept(stream).await else {
                            return;
                        };
                        if let Some(group) = tls.get_ref().1.negotiated_key_exchange_group() {
                            groups.lock().unwrap().push(group.name());
                        }
                        let mut decoder = FrameDecoder::new();
                        let mut requests: HashMap<u32, Vec<u8>> = HashMap::new();
                        let mut buf = [0u8; 16 * 1024];
                        while let Ok(n) = tls.read(&mut buf).await {
                            if n == 0 {
                                break;
                            }
                            decoder.feed(&buf[..n]);
                            let Ok(frames) = decoder.drain() else {
                                break;
                            };
                            for frame in frames {
                                if let Some(pong) = frame.control_pong() {
                                    let _ = write_frame(&mut tls, pong).await;
                                    continue;
                                }
                                if frame.flags & FLAG_OPEN != 0 {
                                    requests.entry(frame.stream_id).or_default();
                                }
                                if frame.flags & FLAG_DATA != 0 {
                                    requests
                                        .entry(frame.stream_id)
                                        .or_default()
                                        .extend_from_slice(&frame.payload);
                                    let _ = write_frame(
                                        &mut tls,
                                        Frame::window(frame.stream_id, frame.payload.len() as u32),
                                    )
                                    .await;
                                }
                                if frame.flags & FLAG_CLOSE != 0 {
                                    let raw = requests.remove(&frame.stream_id).unwrap_or_default();
                                    if let Some(req) = parse_request(&raw)
                                        && req.method == "POST"
                                        && req.path.starts_with("/app/network/pair")
                                    {
                                        let parsed: TestPairRequest =
                                            serde_json::from_slice(&req.body).unwrap();
                                        let csr = rcgen::CertificateSigningRequestParams::from_pem(
                                            &parsed.csr,
                                        )
                                        .unwrap();
                                        let cert = csr.signed_by(&ca, &ca_key).unwrap();
                                        let cert_der = cert.der().to_vec();
                                        let body = serde_json::to_vec(&TestPairResponse {
                                            client_cert: cert.pem(),
                                            ca_chain: vec![ca_pem.clone()],
                                            instance_id: jid.clone(),
                                            home_label: "test home".to_string(),
                                            fingerprint: format!(
                                                "sha256:{}",
                                                spl_core::ca::sha256_hex(&cert_der)
                                            ),
                                        })
                                        .unwrap();
                                        let mut out = encode_response(plain_response(200, body));
                                        let _ = flush_response(&mut tls, frame.stream_id, &mut out)
                                            .await;
                                    }
                                }
                            }
                        }
                    });
                }
            });

            Self {
                link,
                bad_pin_link,
                groups,
                task,
            }
        }

        fn groups(&self) -> Vec<NamedGroup> {
            self.groups.lock().unwrap().clone()
        }

        async fn shutdown(self) {
            self.task.abort();
            let _ = self.task.await;
        }
    }

    #[tokio::test]
    async fn pairing_prefers_hybrid_falls_back_classical_and_rejects_wrong_ca_pin() {
        let extra = serde_json::Map::new();

        let hybrid_peer = PairingPeer::start(hybrid_server_provider()).await;
        let cred =
            spl_transport::pairing::pair_from_link(&hybrid_peer.link, "linux-hybrid-test", &extra)
                .await
                .expect("hybrid pairing must succeed");
        assert!(!cred.client_cert_pem.is_empty());
        assert_eq!(hybrid_peer.groups(), vec![NamedGroup::X25519MLKEM768]);

        assert!(
            spl_transport::pairing::pair_from_link(
                &hybrid_peer.bad_pin_link,
                "linux-bad-pin-test",
                &extra,
            )
            .await
            .is_err(),
            "wrong CA fingerprint pin during pairing must fail closed"
        );
        hybrid_peer.shutdown().await;

        let classical_peer = PairingPeer::start(classical_x25519_provider()).await;
        let classical_cred = spl_transport::pairing::pair_from_link(
            &classical_peer.link,
            "linux-classical-test",
            &extra,
        )
        .await
        .expect("classical fallback pairing must succeed");
        assert!(!classical_cred.client_cert_pem.is_empty());
        assert_eq!(classical_peer.groups(), vec![NamedGroup::X25519]);
        classical_peer.shutdown().await;
    }
}
