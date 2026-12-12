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
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::ChildStdin,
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
    input: mpsc::Receiver<Vec<i16>>,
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
        out: &mut ChildStdin,
    ) -> io::Result<()> {
        let ms = self.ms();
        if let Some(mut mic) = self.mic.take() {
            mic.halt().await?;
        }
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
        let ms = self.ms();
        if let Some(mut mic) = self.mic.take() {
            mic.halt().await?;
        }
        self.draft.checkpoint(ms)
    }
}
async fn line(out: &mut ChildStdin, text: &str) -> io::Result<()> {
    timeout(
        Duration::from_secs(2),
        out.write_all(format!("{text}\n").as_bytes()),
    )
    .await?
}
async fn signal(out: &mut ChildStdin, msg: Value) -> io::Result<()> {
    line(
        out,
        &format!("ready {}", b64_encode(&serde_json::to_vec(&msg)?)),
    )
    .await
}

pub(super) async fn run(
    root: &Path,
    peer: Peer,
    scene: Scene,
    settings: Settings,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    let mut command = SystemLauncher::command()?;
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
    let mut child = command.spawn()?;
    let mut out = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
    let mut input = BufReader::new(child.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?).lines();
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
    let result:io::Result<()>=async{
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
                        "sealed"=>{
                            use solstone_i18n::text;
                            line(&mut out,"glow").await?;
                            for (name,value) in [
                                ("name",text!("linux.glow.name")),("close",text!("linux.glow.close.a11y")),
                                ("editor",text!("linux.glow.editor.placeholder.a11y")),
                                ("typing",text!("linux.glow.mode.type.a11y")),("voice",text!("linux.glow.mode.voice.a11y")),
                                ("lost",text!("linux.glow.state.miclost")),("missing",text!("linux.glow.state.micmissing")),
                                ("selected",text!("linux.glow.state.micselectedmissing")),("unavailable",text!("linux.glow.state.micunavailable"))
                            ]{line(&mut out,&format!("text {name} {}",b64_encode(value.as_bytes()))).await?;}
                            if !settings.guided {
                                for (name,value) in [
                                    ("guide",text!("linux.glow.guide.desktop.title")),
                                    ("body",text!("linux.glow.guide.desktop.body")),
                                    ("first",text!("linux.glow.guide.desktop.gestures.one")),
                                    ("second",text!("linux.glow.guide.desktop.gestures.two.focusends")),
                                    ("accept",text!("linux.glow.guide.desktop.cta")),
                                    ("saveFailed",text!("linux.glow.settings.savefailed"))
                                ]{line(&mut out,&format!("text {name} {}",b64_encode(value.as_bytes()))).await?;}
                            }
                            line(&mut out,&scene.commands).await?;
                        }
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
                            let mut pcm=Vec::new();
                            let mut peak=0.0f32;
                            while let Ok(samples)=mic.input.try_recv(){
                                let rms=(samples.iter().map(|x|(*x as f32/32768.).powi(2)).sum::<f32>()/samples.len() as f32).sqrt();
                                peak=peak.max(rms);
                                pcm.extend(samples);
                            }
                            let lost=mic.input.is_closed();
                            if !pcm.is_empty(){
                                if !mic.started{
                                    mic.started=true;
                                    signal(&mut out,json!({"type":"glow.state","mode":"voice","keyboardBrightness":0.35,"voiceBrightness":1})).await?;
                                    line(&mut out,"voice").await?;
                                }
                                s.draft.samples(s.start.elapsed(),&pcm)?;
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
    let _ = child.start_kill();
    let closed = if let Some(s) = &mut session {
        s.close().await
    } else if cancelled || stop.load(Ordering::Acquire) || !peer.valid() {
        Ok(())
    } else {
        Err(io::ErrorKind::NotConnected.into())
    };
    child.wait().await?;
    closed?;
    result
}

#[test]
fn glow_meter_changes_response_only() {
    assert_eq!(meter(0., 3.), 0.);
    assert_eq!(meter(f32::NAN, 3.), 0.);
    assert!(meter(0.002, 3.) > meter(0.002, 1.));
    assert!(meter(0.9, 3.) > meter(0.2, 3.));
    assert!(meter(1., 8.) <= 1.);
}
