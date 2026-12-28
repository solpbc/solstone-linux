// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{Settings, link::Peer, scene::Scene, store::Draft};
use crate::tile_view::{SystemLauncher, b64_decode, b64_encode};
use serde_json::{Value, json};
use std::{
    io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, AsyncWrite, AsyncWriteExt},
    sync::mpsc,
    time::timeout,
};

// The scene meter follows short peaks, without changing the samples saved.
fn meter(peak: f32, sensitivity: f32) -> f32 {
    if !peak.is_finite() || peak <= 0.0 {
        return 0.0;
    }
    let signal = ((20.0 * (peak * sensitivity).log10() + 56.0) / 38.0).max(0.0);
    if signal <= 0.65 {
        signal
    } else {
        1.0 - 0.35 * (-(signal - 0.65) / 0.35).exp()
    }
}
struct Mic {
    stop: Arc<AtomicBool>,
    task: tokio::task::JoinHandle<bool>,
    started: bool,
    input: mpsc::Receiver<(Instant, usize, Vec<i16>)>,
}
impl Mic {
    fn start(device: Option<String>) -> Self {
        let stop = Arc::<AtomicBool>::default();
        let flag = stop.clone();
        let (tx, input) = mpsc::channel(128);
        let task = tokio::task::spawn_blocking(move || {
            crate::audio::pulse::glow_input(device, tx, flag)
                .is_err_and(|e| e.to_string() == "no microphone")
        });
        Self {
            stop,
            task,
            input,
            started: false,
        }
    }
    fn drain(
        &mut self,
        draft: &mut Draft,
        start: Instant,
        cutoff: Option<Instant>,
    ) -> io::Result<Option<f32>> {
        let mut peak = 0.0f32;
        let mut pcm = Vec::new();
        let mut gap = 0;
        let mut blocks = Vec::new();
        let mut elapsed = Duration::ZERO;
        while let Ok((at, missing, samples)) = self.input.try_recv() {
            if cutoff.is_some_and(|end| at > end) {
                continue;
            }
            elapsed = at.saturating_duration_since(start);
            if missing > 0 {
                blocks.push((gap, std::mem::take(&mut pcm)));
                gap = missing;
            }
            let rms = (samples
                .iter()
                .map(|x| (*x as f32 / 32768.).powi(2))
                .sum::<f32>()
                / samples.len() as f32)
                .sqrt();
            peak = peak.max(rms);
            pcm.extend(samples);
        }
        if pcm.is_empty() && blocks.is_empty() {
            return Ok(None);
        }
        blocks.push((gap, pcm));
        let mut remaining: usize = blocks.iter().map(|(gap, pcm)| gap + pcm.len()).sum();
        for (gap, pcm) in blocks {
            remaining -= gap + pcm.len();
            if gap > 0 {
                draft.gap(gap);
            }
            draft.samples(
                elapsed.saturating_sub(Duration::from_nanos(remaining as u64 * 62500)),
                &pcm,
            )?;
        }
        Ok(Some(peak))
    }
    async fn halt(&mut self) -> io::Result<bool> {
        self.stop.store(true, Ordering::Release);
        (&mut self.task).await.map_err(io::Error::other)
    }
}
impl Drop for Mic {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}

struct Session {
    draft: Draft,
    start: Instant,
    mic: Option<Mic>,
    last: Instant,
    level: f32,
    writing: Vec<u8>,
}
impl Session {
    fn ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    async fn mode(
        &mut self,
        typing: bool,
        settings: &Settings,
        out: &mut Output,
    ) -> io::Result<()> {
        let elapsed = self.start.elapsed();
        let ms = elapsed.as_millis() as u64;
        if let Some(mut mic) = self.mic.take() {
            mic.halt().await?;
            mic.drain(&mut self.draft, self.start, Some(self.start + elapsed))?;
        }
        // A device loss has already stopped and removed the microphone.
        self.draft.stop_audio(elapsed);
        self.draft.mode(ms, typing)?;
        if !typing {
            self.mic = Some(Mic::start(settings.microphone.clone()));
            return Ok(());
        }
        let mode = "typing";
        signal(
            out,
            json!({"type":"glow.state","mode":mode,"keyboardBrightness":0.35,"voiceBrightness":1}),
        )
        .await?;
        line(out, mode).await?;

        Ok(())
    }
    async fn close(&mut self) -> io::Result<()> {
        let elapsed = self.start.elapsed();
        let ms = elapsed.as_millis() as u64;
        if let Some(mut mic) = self.mic.take() {
            mic.halt().await?;
            mic.drain(&mut self.draft, self.start, Some(self.start + elapsed))?;
            self.draft.stop_audio(elapsed);
        }
        self.draft.checkpoint(ms)
    }
}
struct Output {
    pipe: std::pin::Pin<Box<dyn AsyncWrite + Send>>,
    stop: Arc<AtomicBool>,
}

// Capture waits for draft cleanup on lock. It must never wait for the
// launcher, a late handoff or the window to drain its pipe.
async fn interruptible<T>(
    stop: &AtomicBool,
    work: impl Future<Output = io::Result<T>>,
) -> io::Result<Option<T>> {
    let mut tick = tokio::time::interval(Duration::from_millis(40));
    tokio::pin!(work);
    loop {
        if stop.load(Ordering::Acquire) {
            return Ok(None);
        }
        tokio::select! {
            biased;
            _ = tick.tick() => {}
            result = &mut work => return result.map(Some),
        }
    }
}

async fn line(out: &mut Output, text: &str) -> io::Result<()> {
    let bytes = format!("{text}\n");
    timeout(
        Duration::from_secs(2),
        interruptible(&out.stop, out.pipe.write_all(bytes.as_bytes())),
    )
    .await??
    .ok_or_else(|| io::ErrorKind::Interrupted.into())
}

async fn sealed<R: tokio::io::AsyncBufRead + Unpin>(reader: &mut R) -> io::Result<()> {
    if crate::tile_view::read_bounded_line(reader, 6)
        .await?
        .as_deref()
        == Some("sealed")
    {
        Ok(())
    } else {
        Err(io::ErrorKind::NotConnected.into())
    }
}

async fn signal(out: &mut Output, msg: Value) -> io::Result<()> {
    line(
        out,
        &format!("ready {}", b64_encode(&serde_json::to_vec(&msg)?)),
    )
    .await
}

fn guide_texts(guided: bool) -> Option<[(&'static str, &'static str); 15]> {
    if guided {
        return None;
    }
    use solstone_i18n::text;
    Some([
        ("guide", text!("linux.glow.guide.desktop.title")),
        ("body", text!("linux.glow.guide.desktop.body")),
        ("accept", text!("linux.glow.guide.desktop.cta")),
        ("saveFailed", text!("linux.glow.settings.savefailed")),
        ("pauseA11y", text!("linux.glow.guide.motion.pause.a11y")),
        ("playA11y", text!("linux.glow.guide.motion.play.a11y")),
        ("tileOpenTitle", text!("linux.glow.guide.tile.open.title")),
        (
            "tileOpenCaption",
            text!("linux.glow.guide.tile.open.caption.linux"),
        ),
        ("tileTypeTitle", text!("linux.glow.guide.tile.type.title")),
        (
            "tileTypeCaption",
            text!("linux.glow.guide.tile.type.caption.desktop"),
        ),
        ("tileVoiceTitle", text!("linux.glow.guide.tile.voice.title")),
        (
            "tileVoiceCaption",
            text!("linux.glow.guide.tile.voice.caption.winlinux"),
        ),
        (
            "tileFinishTitle",
            text!("linux.glow.guide.tile.finish.title"),
        ),
        (
            "tileFinishCaption",
            text!("linux.glow.guide.tile.finish.caption.winlinux"),
        ),
        ("footer", text!("linux.glow.guide.footer.desktop")),
    ])
}

async fn prepare_command_with<F>(env: F) -> io::Result<tokio::process::Command>
where
    F: FnOnce() -> Vec<(&'static str, String)> + Send + 'static,
{
    #[allow(unused_mut)]
    let mut command = SystemLauncher::command_with_env_async(env).await?;
    #[cfg(all(test, feature = "full-tests"))]
    if std::env::var_os("GLOW_TEST_FIXTURE").is_some() {
        command
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XAUTHORITY")
            .env(
                "DISPLAY",
                std::env::var_os("GLOW_TEST_DISPLAY").ok_or(io::ErrorKind::NotConnected)?,
            );
    }
    Ok(command)
}

pub(super) async fn run(
    root: &Path,
    peer: Peer,
    scene: Scene,
    settings: Settings,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    let opening = async {
        let command =
            prepare_command_with(crate::desktop_session::display_environment_for_children).await?;
        let mut pipes = tokio::task::spawn_blocking(move || SystemLauncher::spawn_command(command))
            .await
            .map_err(io::Error::other)??;
        sealed(&mut pipes.output).await?;
        Ok(pipes)
    };
    let pipes = timeout(Duration::from_secs(8), interruptible(&stop, opening))
        .await
        .map_err(|_| io::ErrorKind::NotConnected)?
        .map_err(|_| io::ErrorKind::NotConnected)?;
    let Some(pipes) = pipes else { return Ok(()) };
    let mut child = pipes.child.ok_or(io::ErrorKind::BrokenPipe)?;
    let mut out = Output {
        pipe: pipes.input,
        stop: Arc::clone(&stop),
    };
    let mut input = pipes.output.lines();
    let mut session: Option<Session> = None;
    let mut begin = Instant::now();
    let mut heartbeat = tokio::time::interval(Duration::from_millis(40));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut ready = false;
    let mut reading = false;
    let mut checked = begin;
    let mut accepted = settings.guided;
    let mut cancelled = false;
    let mut last_wall = std::time::SystemTime::now();
    let result: io::Result<()> = async {
        if stop.load(Ordering::Acquire) || !peer.valid() {return Ok(())}
        use solstone_i18n::text;
        line(&mut out,"glow").await?;
        for (name,value) in [
            ("name",text!("linux.glow.name")),("close",text!("linux.glow.close.a11y")),
            ("editor",text!("linux.glow.editor.placeholder.a11y")),
            ("typing",text!("linux.glow.mode.type.a11y")),("voice",text!("linux.glow.mode.voice.a11y")),
            ("lost",text!("linux.glow.state.miclost")),("missing",text!("linux.glow.state.micmissing")),
            ("selected",text!("linux.glow.state.micselectedmissing")),("unavailable",text!("linux.glow.state.micunavailable"))
        ]{line(&mut out,&format!("text {name} {}",b64_encode(value.as_bytes()))).await?;}
        if let Some(entries) = guide_texts(settings.guided) {
            for (name, value) in entries {
                line(&mut out, &format!("text {name} {}", b64_encode(value.as_bytes()))).await?;
            }
        }
        line(&mut out,&scene.commands).await?;

        loop{
            if stop.load(Ordering::Acquire)||!peer.valid(){break}
            let next=tokio::select! {
                biased;
                msg=input.next_line()=>Some(msg),
                _=heartbeat.tick()=>None,
            };
            match next {
                Some(msg)=>{
                    let Some(msg)=msg? else{break};
                    let (verb,args)=msg.split_once(' ').unwrap_or((&msg,""));
                    match verb{
                        "opened"=>{}
                        "data"=>{
                            let (token,data)=args.split_once(' ').ok_or(io::ErrorKind::InvalidData)?;
                            let value:Value=serde_json::from_slice(&b64_decode(data).ok_or(io::ErrorKind::InvalidData)?)?;
                            line(&mut out,&format!("reply {token} ok bnVsbA==")).await?;
                            if !ready && value["type"]=="glow.ready" && value["id"]==scene.name{
                                if !scene.words.is_empty(){
                                    signal(&mut out,json!({"type":"glow.dictionary","words":scene.words})).await?;
                                }
                                signal(&mut out,json!({"type":"glow.state","mode":"typing","keyboardBrightness":0.35,"voiceBrightness":1})).await?;
                                signal(&mut out,json!({"type":"glow.lifecycle","phase":"active"})).await?;
                                ready=true;
                                line(&mut out,"reveal").await?;
                            }
                        }
                        "reading" if ready && !accepted => reading = true,
                        "accept" if reading && !accepted => {
                            if !peer.active() {cancelled=true; break}
                            accepted = peer.update_settings(|s| s.guided = true).is_some();
                            if accepted {begin=Instant::now();}
                            line(&mut out,if accepted { "enter" } else { "retry" }).await?;
                        }
                        "active" if ready && accepted && session.is_none()=>{
                            if stop.load(Ordering::Acquire) || !peer.active() {break}
                            let start=Instant::now();
                            let when={
                                let now=crate::local_time::now();
                                format!("{}.{:03}{}",now.strftime("%Y-%m-%dT%H:%M:%S"),now.datetime().subsec_nanosecond()/1_000_000,now.strftime("%:z"))
                            };
                            let draft=Draft::open(root,when)?;
                            session=Some(Session{draft,start,last:start,mic:None,level:0.,writing:vec![]});
                            if let Some(s)=session.as_mut(){s.mode(false,&settings,&mut out).await?;}
                        }
                        "closed"=>{
                            cancelled = reading;
                            break
                        },
                        _=>{
                            let Some(s)=session.as_mut() else{return Err(io::ErrorKind::InvalidData.into())};
                            match verb{
                                "typing"|"voice"=>s.mode(verb=="typing",&settings,&mut out).await?,
                                "edit"=>{
                                    s.draft.begin_edit()?;
                                    if s.mic.is_some(){s.mode(true,&settings,&mut out).await?;}
                                    s.writing.clear();
                                }
                                "bytes"=>s.writing.extend(b64_decode(args).ok_or(io::ErrorKind::InvalidData)?),
                                "end"=>{
                                    let text=String::from_utf8(std::mem::take(&mut s.writing)).map_err(|_|io::ErrorKind::InvalidData)?;
                                    s.draft.replace(s.ms(),text)?;
                                }
                                _=>return Err(io::ErrorKind::InvalidData.into()),
                            }
                        }
                    }
                }
                None=>{
                    let now=std::time::SystemTime::now();
                    if !now.duration_since(last_wall).is_ok_and(|dt|dt<=Duration::from_secs(3)){break}
                    last_wall=now;
                    if let Some(s)=session.as_mut(){
                        let ms=s.ms();
                        if s.last.elapsed()>=Duration::from_millis(250) || (ms>=3000 && s.last.duration_since(s.start).as_millis()<3000){
                            if !peer.active(){break}
                            s.draft.checkpoint(ms)?;
                            s.last=Instant::now();
                        }
                        if let Some(mic)=&mut s.mic{
                            let lost=mic.input.is_closed();
                            if let Some(peak)=mic.drain(&mut s.draft,s.start,None)?{
                                if !mic.started{
                                    mic.started=true;
                                    signal(&mut out,json!({"type":"glow.state","mode":"voice","keyboardBrightness":0.35,"voiceBrightness":1})).await?;
                                    line(&mut out,"voice").await?;
                                }
                                let level=meter(peak,settings.sensitivity);
                                signal(&mut out,json!({"type":"glow.voice","level":level,"onset":level>0.08 && s.level<=0.08})).await?;
                                s.level=level;
                            }
                            if lost{
                                let started=mic.started;
                                let missing=mic.halt().await?;
                                s.mic=None;
                                s.mode(true,&settings,&mut out).await?;
                                let reason=if started && missing{"lost"}else if !missing{"unavailable"}else if settings.microphone.is_some(){"selected"}else{"missing"};
                                line(&mut out,reason).await?;
                            }
                        }
                    }else if reading && !accepted {
                        if checked.elapsed()>=Duration::from_millis(250) {
                            if !peer.active(){cancelled=true; break}
                            checked=Instant::now();
                        }
                    }else if begin.elapsed()>Duration::from_secs(20){return Err(io::ErrorKind::TimedOut.into())}
                }
            }
        }
        Ok(())
    }.await;
    child.stop();
    let closed = if let Some(s) = &mut session {
        s.close().await
    } else if cancelled || stop.load(Ordering::Acquire) || !peer.valid() {
        Ok(())
    } else {
        Err(io::ErrorKind::NotConnected.into())
    };
    closed?;
    if stop.load(Ordering::Acquire)
        && result
            .as_ref()
            .is_err_and(|e| e.kind() == io::ErrorKind::Interrupted)
    {
        return Ok(());
    }
    interruptible(&stop, child.wait()).await?;
    result
}

#[test]
fn glow_guide_payload_matches_helper_wire_keys() {
    use std::collections::BTreeSet;
    assert!(guide_texts(true).is_none());
    let entries = guide_texts(false).expect("unguided session emits guide payload");
    let header_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tile-viewer/glow_guide.h");
    let header = std::fs::read_to_string(&header_path).expect("read tile-viewer/glow_guide.h");
    let mut header_keys = Vec::new();
    let mut in_macro = false;
    for raw_line in header.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with("#define GG_GUIDE_WIRE_KEYS_INIT") {
            in_macro = true;
            continue;
        }
        if !in_macro {
            continue;
        }
        if let Some(start) = trimmed.find('"')
            && let Some(end) = trimmed[start + 1..].find('"')
        {
            header_keys.push(trimmed[start + 1..start + 1 + end].to_owned());
        }
        if !trimmed.ends_with('\\') {
            break;
        }
    }
    assert_eq!(header_keys.len(), 15);
    let rust_keys: Vec<String> = entries.iter().map(|(k, _)| (*k).to_owned()).collect();
    assert_eq!(rust_keys, header_keys);
    let unique: BTreeSet<&str> = entries.iter().map(|(k, _)| *k).collect();
    assert_eq!(unique.len(), entries.len());
    assert!(!unique.contains("first"));
    assert!(!unique.contains("second"));
    for (key, value) in entries {
        assert!(!key.is_empty() && !key.contains(char::is_whitespace));
        assert!(!value.is_empty());
        assert!(value.len() <= 4096);
        assert!(!value.contains('\0'));
    }
}

#[test]
fn glow_meter_changes_response_only() {
    assert_eq!(meter(0., 3.), 0.);
    assert_eq!(meter(f32::NAN, 3.), 0.);
    assert!(meter(0.002, 3.) > meter(0.002, 1.));
    assert!(meter(0.9, 3.) > meter(0.2, 3.));
    assert!(meter(1., 8.) <= 1.);
}

#[tokio::test]
async fn glow_drain_uses_sample_clock_and_excludes_post_stop_queue() {
    let dir = tempfile::tempdir().unwrap();
    let mut draft = Draft::open(dir.path(), "2026-12-12T23:59:59.999-07:00".into()).unwrap();
    let start = Instant::now();
    let at = |ms| start + Duration::from_millis(ms);
    let (tx, input) = mpsc::channel(8);
    let mut mic = Mic {
        stop: Arc::default(),
        task: tokio::spawn(async { false }),
        input,
        started: false,
    };
    tx.try_send((at(40), 0, vec![1; 320])).unwrap();
    mic.drain(&mut draft, start, None).unwrap();
    tx.try_send((at(79), 0, vec![2; 640])).unwrap();
    mic.drain(&mut draft, start, None).unwrap();
    tx.try_send((at(81), 0, vec![3; 16])).unwrap();
    tx.try_send((at(84), 32, vec![4; 16])).unwrap();
    tx.try_send((at(85), 0, vec![5; 16])).unwrap();
    mic.drain(&mut draft, start, Some(at(84))).unwrap();
    draft.stop_audio(Duration::from_millis(84));
    let live = dir.path().join("live");
    assert_eq!(
        std::fs::read(live.join("mic-0")).unwrap(),
        [[1, 0].repeat(320), [2, 0].repeat(640), [3, 0].repeat(16)].concat()
    );
    assert_eq!(
        std::fs::read(live.join("mic-1")).unwrap(),
        [4, 0].repeat(16)
    );
}

#[test]
fn glow_live_prepare_command_offloads_env_probe_off_two_worker_runtime() {
    use std::sync::mpsc as std_mpsc;

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let (entered_tx, entered_rx) = std_mpsc::channel();
    let (rel1_tx, rel1_rx) = std_mpsc::channel();
    let (rel2_tx, rel2_rx) = std_mpsc::channel();
    let e1 = entered_tx.clone();
    let e2 = entered_tx;
    let t1 = rt.spawn(prepare_command_with(move || {
        let _ = e1.send(());
        let _ = rel1_rx.recv_timeout(Duration::from_secs(10));
        Vec::new()
    }));
    let t2 = rt.spawn(prepare_command_with(move || {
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
    probe_result.expect("async workers were starved by glow::live::prepare_command_with");
    rt.block_on(async {
        t1.await.unwrap().unwrap();
        t2.await.unwrap().unwrap();
    });
}

#[tokio::test]
async fn glow_requires_the_complete_seal_before_ready() {
    for bytes in [
        b"".as_slice(),
        b"sealed",
        b"sealed extra\n",
        b"sealed\r\n",
        b"data 1 e30=\n",
        b"input\nsealed\n",
    ] {
        assert!(sealed(&mut &*bytes).await.is_err());
    }
    let mut input = &b"sealed\ndata 1 e30=\n"[..];
    sealed(&mut input).await.unwrap();
    assert_eq!(input, b"data 1 e30=\n");
}

#[tokio::test(start_paused = true)]
async fn lock_interrupts_a_stalled_handshake_and_a_full_output_pipe() {
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, _rx) = tokio::io::duplex(1);
    let mut output = Output {
        pipe: Box::pin(tx),
        stop: Arc::clone(&stop),
    };
    let task = tokio::spawn(async move { line(&mut output, "wait").await });
    let flag = Arc::clone(&stop);
    let held = tokio::spawn(async move {
        interruptible(&flag, std::future::pending::<io::Result<()>>()).await
    });
    tokio::task::yield_now().await;
    stop.store(true, Ordering::Release);
    timeout(Duration::from_millis(100), async {
        assert!(held.await.unwrap().unwrap().is_none());
        assert_eq!(
            task.await.unwrap().unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
    })
    .await
    .unwrap();
}
