// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// Every case here starts the CLI as a child process on a pty, most against a
// loopback listener, and several deliver real signals, so the file runs in
// `make ci-full` and not in the routine gate.
#![cfg(feature = "full-tests")]

mod pair_listener {
    use std::{
        collections::HashMap,
        io,
        sync::{Arc, Mutex},
    };

    use rcgen::{
        BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
        KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
    };
    use rustls::{
        ServerConfig,
        pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
    };
    use spl_core::{
        PairRequest, PairResponse,
        frame::{
            FLAG_CLOSE, FLAG_DATA, FLAG_OPEN, FLAG_RESET, FLAG_WINDOW, Frame, FrameDecoder,
            RECOMMENDED_CHUNK,
        },
        mux::INITIAL_WINDOW,
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
        sync::Notify,
        task::JoinHandle,
    };
    use tokio_rustls::{TlsAcceptor, server::TlsStream};

    #[derive(Clone, Debug)]
    #[allow(dead_code)]
    pub(crate) struct RecordedRequest {
        pub(crate) method: String,
        pub(crate) path: String,
        pub(crate) headers: Vec<(String, String)>,
        pub(crate) body: Vec<u8>,
    }

    #[derive(Clone)]
    struct ListenerState {
        requests: Arc<Mutex<Vec<RecordedRequest>>>,
        request_arrived: Arc<Notify>,
        issued_client_der: Arc<Mutex<Vec<Vec<u8>>>>,
        claimed_jid: Arc<Mutex<Option<String>>>,
    }

    pub(crate) fn jid_of(cert: &CertificateDer<'_>) -> String {
        let spki = spl_core::ca::extract_spki_der(cert.as_ref()).unwrap();
        spl_core::relay_window::jid_from_spki(&spki).unwrap()
    }

    pub(crate) struct PairListener {
        link: String,
        jid: String,
        state: ListenerState,
        task: JoinHandle<()>,
    }

    impl PairListener {
        pub(crate) async fn start() -> Self {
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

            let config = ServerConfig::builder_with_provider(Arc::new(
                rustls::crypto::aws_lc_rs::default_provider(),
            ))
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
            blob.extend_from_slice(&[0x11; 16]);
            let ca_fp = spl_core::ca::sha256(ca_der.as_ref());
            blob.extend_from_slice(&ca_fp[..16]);
            let link = spl_core::crockford::encode(&blob);

            let jid = jid_of(&ca_der);
            let state = ListenerState {
                requests: Arc::new(Mutex::new(Vec::new())),
                request_arrived: Arc::new(Notify::new()),
                issued_client_der: Arc::new(Mutex::new(Vec::new())),
                claimed_jid: Arc::new(Mutex::new(None)),
            };

            let task_state = state.clone();
            let ca_arc = Arc::new(ca);
            let ca_key_arc = Arc::new(ca_key);

            let task = tokio::spawn(async move {
                let mut carriers = tokio::task::JoinSet::new();
                loop {
                    tokio::select! {
                        accepted = listener.accept() => {
                            let Ok((stream, _)) = accepted else { break; };
                            let acceptor = acceptor.clone();
                            let state = task_state.clone();
                            let ca = ca_arc.clone();
                            let ca_key = ca_key_arc.clone();
                            let ca_pem = ca_pem.clone();
                            carriers.spawn(async move {
                                if let Ok(tls) = acceptor.accept(stream).await {
                                    let _ = serve_carrier(tls, &state, &ca, &ca_key, &ca_pem).await;
                                }
                            });
                        }
                        _ = carriers.join_next(), if !carriers.is_empty() => {}
                    }
                }
            });

            Self {
                link,
                jid,
                state,
                task,
            }
        }

        pub(crate) fn link(&self) -> &str {
            &self.link
        }

        /// The id this listener's CA derives, which it answers with by default.
        pub(crate) fn jid(&self) -> &str {
            &self.jid
        }

        /// Answer pairings as another journal: this listener's CA and pin, that
        /// journal's id.
        pub(crate) fn claim_journal(&self, jid: &str) {
            *self.state.claimed_jid.lock().unwrap() = Some(jid.to_owned());
        }

        pub(crate) fn client_der(&self) -> Vec<u8> {
            self.state
                .issued_client_der
                .lock()
                .unwrap()
                .first()
                .cloned()
                .expect("issued client certificate")
        }

        pub(crate) fn requests(&self) -> Vec<RecordedRequest> {
            self.state.requests.lock().unwrap().clone()
        }

        pub(crate) async fn wait_for_requests(&self, count: usize) {
            tokio::time::timeout(super::HARNESS_TIMEOUT, async {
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

        pub(crate) async fn shutdown(self) {
            self.task.abort();
            let _ = self.task.await;
        }
    }

    struct OutboundResponse {
        bytes: Vec<u8>,
        offset: usize,
        credit: usize,
    }

    async fn serve_carrier(
        mut tls: TlsStream<TcpStream>,
        state: &ListenerState,
        ca: &rcgen::Certificate,
        ca_key: &KeyPair,
        ca_pem: &str,
    ) -> io::Result<()> {
        let mut decoder = FrameDecoder::new();
        let mut requests: HashMap<u32, Vec<u8>> = HashMap::new();
        let mut outbound: HashMap<u32, OutboundResponse> = HashMap::new();
        let mut buffer = [0; 16 * 1024];

        loop {
            let count = tls.read(&mut buffer).await?;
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
                    write_frame(
                        &mut tls,
                        Frame::window(frame.stream_id, frame.payload.len() as u32),
                    )
                    .await?;
                }
                if frame.flags & FLAG_CLOSE != 0 {
                    let raw = requests.remove(&frame.stream_id).unwrap_or_default();
                    if let Some(request) = parse_request(&raw) {
                        state.requests.lock().unwrap().push(request.clone());
                        state.request_arrived.notify_waiters();

                        let response = handle_request(&request, state, ca, ca_key, ca_pem);
                        let mut response = encode_response(response);
                        flush_response(&mut tls, frame.stream_id, &mut response).await?;
                        if response.offset != response.bytes.len() {
                            outbound.insert(frame.stream_id, response);
                        }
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

    struct Response {
        status: u16,
        body: Vec<u8>,
    }

    fn handle_request(
        request: &RecordedRequest,
        state: &ListenerState,
        ca: &rcgen::Certificate,
        ca_key: &KeyPair,
        ca_pem: &str,
    ) -> Response {
        if request.method == "POST" && request.path.starts_with("/app/network/pair") {
            let pair_req: PairRequest = match serde_json::from_slice(&request.body) {
                Ok(r) => r,
                Err(_) => {
                    return Response {
                        status: 400,
                        body: Vec::new(),
                    };
                }
            };
            let csr_params = match rcgen::CertificateSigningRequestParams::from_pem(&pair_req.csr) {
                Ok(p) => p,
                Err(_) => {
                    return Response {
                        status: 400,
                        body: Vec::new(),
                    };
                }
            };
            let client_cert = match csr_params.signed_by(ca, ca_key) {
                Ok(c) => c,
                Err(_) => {
                    return Response {
                        status: 500,
                        body: Vec::new(),
                    };
                }
            };
            let client_der = client_cert.der().to_vec();
            state
                .issued_client_der
                .lock()
                .unwrap()
                .push(client_der.clone());

            let pair_resp = PairResponse {
                client_cert: client_cert.pem(),
                ca_chain: vec![ca_pem.to_owned()],
                instance_id: state
                    .claimed_jid
                    .lock()
                    .unwrap()
                    .clone()
                    .unwrap_or_else(|| jid_of(ca.der())),
                home_label: "test home".to_string(),
                fingerprint: format!("sha256:{}", spl_core::ca::sha256_hex(&client_der)),
                home_attestation: None,
                local_endpoints: None,
                relay_access: None,
            };
            let body = serde_json::to_vec(&pair_resp).unwrap();
            Response { status: 200, body }
        } else if request.method == "DELETE" {
            Response {
                status: 200,
                body: Vec::new(),
            }
        } else {
            Response {
                status: 404,
                body: Vec::new(),
            }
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

    fn encode_response(response: Response) -> OutboundResponse {
        let mut head = format!("HTTP/1.1 {} OK\r\n", response.status);
        head.push_str(&format!("content-length: {}\r\n\r\n", response.body.len()));
        let mut bytes = head.into_bytes();
        bytes.extend(response.body);
        OutboundResponse {
            bytes,
            offset: 0,
            credit: INITIAL_WINDOW,
        }
    }

    async fn flush_response(
        tls: &mut TlsStream<TcpStream>,
        stream: u32,
        response: &mut OutboundResponse,
    ) -> io::Result<()> {
        while response.offset < response.bytes.len() && response.credit > 0 {
            let count = (response.bytes.len() - response.offset)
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

    fn parse_request(raw: &[u8]) -> Option<RecordedRequest> {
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
        Some(RecordedRequest {
            method,
            path,
            headers,
            body: raw[split + 4..].to_vec(),
        })
    }
}

use pair_listener::PairListener;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::{ffi::OsStrExt, fs::PermissionsExt};
use std::process::{ExitStatus, Stdio};
use std::time::Duration;
use tempfile::tempdir;
use tokio::io::{AsyncWriteExt, unix::AsyncFd};
use tokio::process::{Child, Command};

// Concurrent CLI startup took over eight seconds on a CPU-loaded host. Keep
// every harness wait finite while allowing that measured, correct progress.
const HARNESS_TIMEOUT: Duration = Duration::from_secs(15);

fn generate_test_credential() -> spl_transport::credential::Credential {
    use rcgen::{
        BasicConstraints, CertificateParams, ExtendedKeyUsagePurpose, IsCa, KeyPair,
        KeyUsagePurpose, PKCS_ECDSA_P256_SHA256,
    };
    use rustls::pki_types::CertificateDer;

    let ca_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut ca_params = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    ca_params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
    ];
    let ca = ca_params.self_signed(&ca_key).unwrap();

    let client_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let mut client_params = CertificateParams::new(vec!["observer.test".into()]).unwrap();
    client_params
        .extended_key_usages
        .push(ExtendedKeyUsagePurpose::ClientAuth);
    let client = client_params.signed_by(&client_key, &ca, &ca_key).unwrap();
    let ca_der = CertificateDer::from(ca.der().to_vec());

    spl_transport::credential::Credential {
        client_key_pem: client_key.serialize_pem(),
        client_cert_pem: client.pem(),
        ca_chain_pem: vec![ca.pem()],
        ca_fp_prefix: spl_core::ca::sha256(ca_der.as_ref())[..16].to_vec(),
        instance_id: pair_listener::jid_of(&CertificateDer::from(ca_der.to_vec())),
        home_label: "test home".into(),
        endpoints: vec![],
        local_endpoints: None,
        relay_origin: None,
        device_token: None,
        device_token_expires_at: None,
        home_attestation: None,
    }
}

// A FIFO is one shared byte queue: both sides can read their own writes.
// Use a PTY's separate input/output directions and reactor-driven reads instead
// of tokio::fs, whose blocking reads survive timeout cancellation and can hold
// runtime teardown open forever.
struct MarkTerminal {
    master: AsyncFd<fs::File>,
    // Keep the slave alive before the CLI opens it, so the master has no EIO.
    _slave: fs::File,
    path: std::path::PathBuf,
    pending: Vec<u8>,
}

impl MarkTerminal {
    fn new() -> Self {
        use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
        let master =
            openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let path = std::path::PathBuf::from(std::ffi::OsStr::from_bytes(
            ptsname(&master, Vec::new()).unwrap().as_bytes(),
        ));
        let slave = fs::File::from(
            rustix::fs::open(
                &path,
                rustix::fs::OFlags::RDWR | rustix::fs::OFlags::CLOEXEC | rustix::fs::OFlags::NOCTTY,
                rustix::fs::Mode::empty(),
            )
            .unwrap(),
        );
        let mut settings = rustix::termios::tcgetattr(&slave).unwrap();
        settings
            .local_modes
            .remove(rustix::termios::LocalModes::ECHO);
        rustix::termios::tcsetattr(&slave, rustix::termios::OptionalActions::Now, &settings)
            .unwrap();
        rustix::fs::fcntl_setfl(&master, rustix::fs::OFlags::NONBLOCK).unwrap();
        // The harness owns this pty master for the AsyncFd's whole life, so the
        // descriptor is never closed or replaced underneath it: the safe
        // constructor tokio deprecated for RUSTSEC-2026-0386 is sound here.
        #[allow(deprecated)]
        let master = AsyncFd::new(fs::File::from(master)).unwrap();
        Self {
            master,
            _slave: slave,
            path,
            pending: Vec::new(),
        }
    }

    fn slave_for_stdin(&self) -> Stdio {
        Stdio::from(self._slave.try_clone().unwrap())
    }

    async fn wait_for_output(&mut self) -> io::Result<()> {
        tokio::time::timeout(HARNESS_TIMEOUT, async {
            loop {
                let mut ready = self.master.readable().await?;
                let mut bytes = [0; 4096];
                match ready.try_io(|fd| fd.get_ref().read(&mut bytes)) {
                    Ok(Ok(0)) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                    Ok(Ok(_)) => return Ok(()),
                    Ok(Err(error)) => return Err(error),
                    Err(_) => continue,
                }
            }
        })
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "no terminal output"))?
    }

    async fn wait_for_prompt(&mut self) -> io::Result<()> {
        tokio::time::timeout(HARNESS_TIMEOUT, async {
            let prompt = b"does this match your journal? type yes or no:";
            loop {
                if let Some(end) = self.pending.windows(prompt.len()).position(|s| s == prompt) {
                    self.pending.drain(..end + prompt.len());
                    return Ok(());
                }
                let mut ready = self.master.readable().await?;
                let mut bytes = [0; 4096];
                match ready.try_io(|fd| fd.get_ref().read(&mut bytes)) {
                    Ok(Ok(0)) => return Err(io::Error::from(io::ErrorKind::UnexpectedEof)),
                    Ok(Ok(n)) => self.pending.extend_from_slice(&bytes[..n]),
                    Ok(Err(error)) => return Err(error),
                    Err(_) => continue,
                }
            }
        })
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "mark prompt timed out"))?
    }

    async fn answer(&self, mut bytes: &[u8]) {
        tokio::time::timeout(HARNESS_TIMEOUT, async {
            while !bytes.is_empty() {
                let mut ready = self.master.writable().await.unwrap();
                match ready.try_io(|fd| fd.get_ref().write(bytes)) {
                    Ok(Ok(0)) => panic!("terminal write returned zero"),
                    Ok(Ok(n)) => bytes = &bytes[n..],
                    Ok(Err(error)) => panic!("terminal write failed: {error}"),
                    Err(_) => continue,
                }
            }
        })
        .await
        .expect("terminal answer timed out");
    }
}

async fn wait_for_exit(child: &mut Child) -> ExitStatus {
    tokio::time::timeout(HARNESS_TIMEOUT, child.wait())
        .await
        .expect("child hung and did not exit within 15s")
        .unwrap()
}

#[tokio::test]
async fn confirm_prompt_traps_sigint_and_exits_5_with_held_guidance() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let cred = generate_test_credential();
    let cred_path = app_config.join("credentials.json");
    fs::write(&cred_path, serde_json::to_vec(&cred).unwrap()).unwrap();
    fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o600)).unwrap();

    let ans_path = app_config.join("pairing-answer.json");
    fs::write(&ans_path, br#"{"confirmed":""}"#).unwrap();
    fs::set_permissions(&ans_path, fs::Permissions::from_mode(0o600)).unwrap();

    let mut terminal = MarkTerminal::new();

    let mut child = Command::new(bin)
        .arg("confirm")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    terminal.wait_for_prompt().await.unwrap();

    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(child.id().unwrap() as i32).unwrap(),
        rustix::process::Signal::INT,
    );

    let status = wait_for_exit(&mut child).await;

    assert_eq!(status.code(), Some(5));
    assert!(cred_path.exists());
    let answer_bytes = fs::read_to_string(&ans_path).unwrap();
    assert!(answer_bytes.contains(r#""confirmed":"""#));
}

#[tokio::test]
async fn confirm_prompt_traps_sighup_and_exits_5_with_held_guidance() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let cred = generate_test_credential();
    let cred_path = app_config.join("credentials.json");
    fs::write(&cred_path, serde_json::to_vec(&cred).unwrap()).unwrap();
    fs::set_permissions(&cred_path, fs::Permissions::from_mode(0o600)).unwrap();

    let ans_path = app_config.join("pairing-answer.json");
    fs::write(&ans_path, br#"{"confirmed":""}"#).unwrap();
    fs::set_permissions(&ans_path, fs::Permissions::from_mode(0o600)).unwrap();

    let mut terminal = MarkTerminal::new();

    let mut child = Command::new(bin)
        .arg("confirm")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    terminal.wait_for_prompt().await.unwrap();

    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(child.id().unwrap() as i32).unwrap(),
        rustix::process::Signal::HUP,
    );

    let status = wait_for_exit(&mut child).await;

    assert_eq!(status.code(), Some(5));
    assert!(cred_path.exists());
    let answer_bytes = fs::read_to_string(&ans_path).unwrap();
    assert!(answer_bytes.contains(r#""confirmed":"""#));
}

#[tokio::test]
async fn setup_ceremony_sigint_kills_process_and_saves_nothing() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let config_path = app_config.join("config.json");
    let initial_config = br#"{"version":1}"#;
    fs::write(&config_path, initial_config).unwrap();

    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();

    let mut blob = vec![0x04, 0x01, 127, 0, 0, 1];
    blob.extend_from_slice(&port.to_be_bytes());
    blob.extend_from_slice(&[0x11; 16]);
    blob.extend_from_slice(&[0x22; 16]);
    let link = spl_core::crockford::encode(&blob);

    let terminal = MarkTerminal::new();

    // A job started with `&` from a non-interactive shell inherits SIGINT as
    // ignored, and an ignored signal survives exec. This case asserts the
    // default action, so the child starts with SIGINT reset to its default.
    let mut child = Command::new("env")
        .arg("--default-signal=INT")
        .arg(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(link.as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }

    // Accept TCP connection, then send SIGINT before question bytes
    let (_sock, _) = tokio::time::timeout(HARNESS_TIMEOUT, listener.accept())
        .await
        .unwrap()
        .unwrap();

    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(child.id().unwrap() as i32).unwrap(),
        rustix::process::Signal::INT,
    );

    let status = wait_for_exit(&mut child).await;

    use std::os::unix::process::ExitStatusExt;
    assert_eq!(status.signal(), Some(2));

    let cred_path = app_config.join("credentials.json");
    assert!(!cred_path.exists());
    let current_config = fs::read(&config_path).unwrap();
    assert_eq!(current_config, initial_config);
}

#[tokio::test]
async fn setup_at_a_terminal_asks_for_the_link_and_goes_on_at_enter() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(xdg_data.join("solstone-linux")).unwrap();

    let peer = PairListener::start().await;
    let mut terminal = MarkTerminal::new();

    // Stdin is the terminal and stays open, so nothing here ever sends end of input.
    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(terminal.slave_for_stdin())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    terminal.wait_for_output().await.unwrap();
    terminal
        .answer(format!("{}\n", peer.link()).as_bytes())
        .await;
    terminal.wait_for_prompt().await.unwrap();
    terminal.answer(b"yes\n").await;

    let status = wait_for_exit(&mut child).await;
    assert_eq!(status.code(), Some(0));
    assert!(app_config.join("credentials.json").exists());
    let answer = fs::read_to_string(app_config.join("pairing-answer.json")).unwrap();
    assert!(!answer.contains(r#""confirmed":"""#));
    peer.shutdown().await;
}

#[tokio::test]
async fn setup_prompt_traps_sigint_and_exits_5_with_held_guidance() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let peer = PairListener::start().await;
    let mut terminal = MarkTerminal::new();

    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(peer.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }

    terminal.wait_for_prompt().await.unwrap();

    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(child.id().unwrap() as i32).unwrap(),
        rustix::process::Signal::INT,
    );

    let status = wait_for_exit(&mut child).await;

    assert_eq!(status.code(), Some(5));
    let cred_path = app_config.join("credentials.json");
    assert!(cred_path.exists());
    let ans_path = app_config.join("pairing-answer.json");
    assert!(ans_path.exists());
    let ans_content = fs::read_to_string(&ans_path).unwrap();
    assert!(ans_content.contains(r#""confirmed":"""#));
    peer.shutdown().await;
}

#[tokio::test]
async fn setup_prompt_traps_sighup_and_exits_5_with_held_guidance() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let peer = PairListener::start().await;
    let mut terminal = MarkTerminal::new();

    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(peer.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }

    terminal.wait_for_prompt().await.unwrap();

    let _ = rustix::process::kill_process(
        rustix::process::Pid::from_raw(child.id().unwrap() as i32).unwrap(),
        rustix::process::Signal::HUP,
    );

    let status = wait_for_exit(&mut child).await;

    assert_eq!(status.code(), Some(5));
    let cred_path = app_config.join("credentials.json");
    assert!(cred_path.exists());
    let ans_path = app_config.join("pairing-answer.json");
    assert!(ans_path.exists());
    let ans_content = fs::read_to_string(&ans_path).unwrap();
    assert!(ans_content.contains(r#""confirmed":"""#));
    peer.shutdown().await;
}

#[tokio::test]
async fn setup_prompt_pty_read_error_exits_5_with_held_guidance() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let tty_path = temp.path().join("mark_tty.txt");
    fs::write(&tty_path, b"").unwrap();

    let peer = PairListener::start().await;

    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &tty_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(peer.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }

    let status = wait_for_exit(&mut child).await;

    let content = fs::read_to_string(&tty_path).unwrap();
    assert!(content.contains("does this match your journal?"));

    assert_eq!(status.code(), Some(5));
    let cred_path = app_config.join("credentials.json");
    assert!(cred_path.exists());
    let ans_path = app_config.join("pairing-answer.json");
    assert!(ans_path.exists());
    let ans_content = fs::read_to_string(&ans_path).unwrap();
    assert!(ans_content.contains(r#""confirmed":"""#));
    peer.shutdown().await;
}

#[tokio::test]
async fn setup_refuses_a_peer_claiming_another_journals_id_and_pairs_a_genuine_one() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(xdg_data.join("solstone-linux")).unwrap();

    let genuine = PairListener::start().await;
    let forger = PairListener::start().await;
    forger.claim_journal(genuine.jid());

    // The pin holds, since the link names the forger's own CA. The claimed id
    // gives it away, so the owner is asked nothing and nothing is kept.
    let mut terminal = MarkTerminal::new();
    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(forger.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }
    let status = wait_for_exit(&mut child).await;
    assert_eq!(status.code(), Some(1));
    assert_eq!(forger.requests().len(), 1);
    assert!(!app_config.join("credentials.json").exists());
    forger.shutdown().await;

    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(genuine.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }
    terminal.wait_for_prompt().await.unwrap();
    terminal.answer(b"yes\n").await;
    let status = wait_for_exit(&mut child).await;
    assert_eq!(status.code(), Some(0));
    let stored: serde_json::Value =
        serde_json::from_slice(&fs::read(app_config.join("credentials.json")).unwrap()).unwrap();
    assert_eq!(stored["instance_id"], genuine.jid());
    genuine.shutdown().await;
}

/// A stored pairing naming an id its own CA doesn't derive, with an answer on
/// file that would otherwise let it send.
fn write_mismatched_stored_pairing(
    app_config: &std::path::Path,
) -> (spl_transport::credential::Credential, String) {
    let mut credential = generate_test_credential();
    let ca_jid = credential.instance_id.clone();
    credential.instance_id = "f30ed159-ef46-8e9c-913f-e49f0fe7d201".to_string();
    let path = app_config.join("credentials.json");
    fs::write(&path, serde_json::to_vec(&credential).unwrap()).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    (credential, ca_jid)
}

#[tokio::test]
async fn stored_id_that_is_not_its_cas_is_held_and_asked_with_the_cas_mark() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(xdg_data.join("solstone-linux")).unwrap();
    let (stored, ca_jid) = write_mismatched_stored_pairing(&app_config);

    // No answer file yet: an older pairing would be taken as confirmed. This one
    // is held instead, and status says so without the app running.
    let status = Command::new(bin)
        .arg("status")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .output()
        .await
        .unwrap();
    let text = String::from_utf8_lossy(&status.stdout).into_owned();
    assert!(text.contains("journal: your journal"), "{text}");

    // Words from the id it stored are not the journal's mark.
    let stored_spec = spl_core::mark::mark_from_jid(&stored.instance_id)
        .unwrap()
        .to_render_spec();
    let stored_words = format!("{} {}", stored_spec.words[0], stored_spec.words[1]);
    let ca_spec = spl_core::mark::mark_from_jid(&ca_jid)
        .unwrap()
        .to_render_spec();
    let ca_words = format!("{} {}", ca_spec.words[0], ca_spec.words[1]);
    assert_ne!(stored_words, ca_words);

    // The mark asked about is the CA's, and yes keeps it under the CA's id.
    let output = Command::new(bin)
        .args(["confirm", "--mark", &ca_words])
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", "/nonexistent")
        .output()
        .await
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let kept: serde_json::Value =
        serde_json::from_slice(&fs::read(app_config.join("credentials.json")).unwrap()).unwrap();
    assert_eq!(kept["instance_id"], ca_jid);
    let answer: serde_json::Value =
        serde_json::from_slice(&fs::read(app_config.join("pairing-answer.json")).unwrap()).unwrap();
    assert!(!answer["confirmed"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn stored_id_that_is_not_its_cas_refuses_words_from_the_stored_id() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(xdg_data.join("solstone-linux")).unwrap();
    let (stored, _) = write_mismatched_stored_pairing(&app_config);
    let spec = spl_core::mark::mark_from_jid(&stored.instance_id)
        .unwrap()
        .to_render_spec();

    let output = Command::new(bin)
        .args([
            "confirm",
            "--mark",
            &format!("{} {}", spec.words[0], spec.words[1]),
        ])
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", "/nonexistent")
        .output()
        .await
        .unwrap();

    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(!app_config.join("credentials.json").exists());
}

/// Stored chains that can't show what a dial pins: nothing kept, a chain leading
/// with the owner's real public CA while the pin names the forger's, and a copy of
/// the owner's key under someone else's signature.
#[tokio::test]
async fn stored_pairing_with_no_readable_ca_is_held_and_shows_no_mark_from_its_id() {
    use rcgen::{CertificateParams, KeyPair, PKCS_ECDSA_P256_SHA256};
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let owner_jid = "f30ed159-ef46-8e9c-913f-e49f0fe7d201";
    let spec = spl_core::mark::mark_from_jid(owner_jid)
        .unwrap()
        .to_render_spec();
    let owner_row = format!("journal: {}\u{b7}{}", spec.words[0], spec.words[1]);
    let owner_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let owner_ca = CertificateParams::new(Vec::<String>::new())
        .unwrap()
        .self_signed(&owner_key)
        .unwrap();
    let signer_key = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256).unwrap();
    let signer = CertificateParams::new(Vec::<String>::new())
        .unwrap()
        .self_signed(&signer_key)
        .unwrap();
    let copied = CertificateParams::new(Vec::<String>::new())
        .unwrap()
        .signed_by(&owner_key, &signer, &signer_key)
        .unwrap();

    let forger = generate_test_credential();
    let mut empty_chain = forger.clone();
    empty_chain.ca_chain_pem = Vec::new();
    let mut owner_at_head = forger.clone();
    owner_at_head.ca_chain_pem.insert(0, owner_ca.pem());
    let mut copied_key = forger.clone();
    copied_key.ca_chain_pem = vec![copied.pem()];
    copied_key.ca_fp_prefix = spl_core::ca::sha256(copied.der())[..16].to_vec();

    for (name, mut stored) in [
        ("empty", empty_chain),
        ("owner-at-head", owner_at_head),
        ("copied-key", copied_key),
    ] {
        stored.instance_id = owner_jid.to_string();
        let temp = tempdir().unwrap();
        let xdg_config = temp.path().join("config");
        let xdg_data = temp.path().join("data");
        let app_config = xdg_config.join("solstone-linux");
        fs::create_dir_all(&app_config).unwrap();
        fs::create_dir_all(xdg_data.join("solstone-linux")).unwrap();
        let path = app_config.join("credentials.json");
        fs::write(&path, serde_json::to_vec(&stored).unwrap()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

        let status = Command::new(bin)
            .arg("status")
            .env("XDG_CONFIG_HOME", &xdg_config)
            .env("XDG_DATA_HOME", &xdg_data)
            .output()
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&status.stdout).into_owned();
        assert!(text.contains("unavailable right now"), "{name}: {text}");
        assert!(!text.contains(&owner_row), "{name}: {text}");

        // Words from the claimed id can't confirm it, and it stays held.
        let output = Command::new(bin)
            .args([
                "confirm",
                "--mark",
                &format!("{} {}", spec.words[0], spec.words[1]),
            ])
            .env("XDG_CONFIG_HOME", &xdg_config)
            .env("XDG_DATA_HOME", &xdg_data)
            .env("SOLSTONE_LINUX_MARK_TTY", "/nonexistent")
            .output()
            .await
            .unwrap();
        assert_eq!(output.status.code(), Some(5), "{name}: {output:?}");
        let answer: serde_json::Value =
            serde_json::from_slice(&fs::read(app_config.join("pairing-answer.json")).unwrap())
                .unwrap();
        assert_eq!(answer["confirmed"], "", "{name}");
    }
}

#[tokio::test]
async fn setup_prompt_when_x_already_confirmed_re_pair_terminal_no_exits_1() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let cred_x = generate_test_credential();
    let cred_x_bytes = serde_json::to_vec(&cred_x).unwrap();
    let id_x = spl_core::ca::sha256_hex(&cred_x.ca_fp_prefix);
    let cred_x_path = app_config.join("credentials.json");
    fs::write(&cred_x_path, &cred_x_bytes).unwrap();
    fs::set_permissions(&cred_x_path, fs::Permissions::from_mode(0o600)).unwrap();

    let ans_path = app_config.join("pairing-answer.json");
    fs::write(&ans_path, format!(r#"{{"confirmed":"{id_x}"}}"#)).unwrap();
    fs::set_permissions(&ans_path, fs::Permissions::from_mode(0o600)).unwrap();

    let mut terminal = MarkTerminal::new();

    let peer_y = PairListener::start().await;

    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(peer_y.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }

    terminal.wait_for_prompt().await.unwrap();

    terminal.answer(b"no\n").await;

    let status = wait_for_exit(&mut child).await;

    assert_eq!(status.code(), Some(1));
    assert_eq!(fs::read(&cred_x_path).unwrap(), cred_x_bytes);
    let ans_content = fs::read_to_string(&ans_path).unwrap();
    assert_eq!(ans_content, format!(r#"{{"confirmed":"{id_x}"}}"#));

    peer_y.wait_for_requests(2).await;
    let requests = peer_y.requests();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[1].method, "DELETE");
    let hex_y = spl_core::ca::sha256_hex(&peer_y.client_der());
    assert_eq!(
        requests[1].path,
        format!("/app/network/api/clients/sha256:{hex_y}")
    );
    peer_y.shutdown().await;
}

#[tokio::test]
async fn setup_prompt_repeats_ask_line_on_empty_or_unknown_word() {
    let bin = env!("CARGO_BIN_EXE_solstone-linux");
    let temp = tempdir().unwrap();
    let xdg_config = temp.path().join("config");
    let xdg_data = temp.path().join("data");
    let app_config = xdg_config.join("solstone-linux");
    let app_data = xdg_data.join("solstone-linux");
    fs::create_dir_all(&app_config).unwrap();
    fs::create_dir_all(&app_data).unwrap();

    let mut terminal = MarkTerminal::new();

    let peer = PairListener::start().await;

    let mut child = Command::new(bin)
        .arg("setup")
        .env("XDG_CONFIG_HOME", &xdg_config)
        .env("XDG_DATA_HOME", &xdg_data)
        .env("SOLSTONE_LINUX_MARK_TTY", &terminal.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(peer.link().as_bytes()).await.unwrap();
        stdin.write_all(b"\n").await.unwrap();
    }

    terminal.wait_for_prompt().await.unwrap();

    // Send empty line
    terminal.answer(b"\n").await;

    // 2. Wait for second prompt
    terminal.wait_for_prompt().await.unwrap();

    // Send unknown word
    terminal.answer(b"banana\n").await;

    // 3. Wait for third prompt
    terminal.wait_for_prompt().await.unwrap();

    // Send yes
    terminal.answer(b"yes\n").await;

    let status = wait_for_exit(&mut child).await;

    assert_eq!(status.code(), Some(0));
    let ans_path = app_config.join("pairing-answer.json");
    let ans_content = fs::read_to_string(&ans_path).unwrap();
    assert!(!ans_content.contains(r#""confirmed":"""#));
    peer.shutdown().await;
}
