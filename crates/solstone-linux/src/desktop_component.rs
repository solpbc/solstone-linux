// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{
    config::Config, observer::StateSnapshot, private_link::OpenJournalAccess,
    sync_health::SyncHealth, tray_model,
};
use solstone_i18n::{message, text};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub const OBSERVER_BUS_NAME: &str = "org.solpbc.solstone.Observer1";
fn already_running_message() -> &'static str {
    text!("linux.desktop.anothercopyisalreadyrunning")
}
pub(crate) fn open_journal_remediation() -> &'static str {
    text!("linux.desktop.couldnotopenyourjournalwaitforthesolstoneap")
}

pub trait BusNameRequester {
    fn request_name(
        &self,
        name: &str,
        flag: zbus::fdo::RequestNameFlags,
    ) -> Result<zbus::fdo::RequestNameReply, String>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComponentSignal {
    StatusChanged(String),
    SyncProgressChanged(String),
}
pub struct SignalState {
    last_status: String,
    last_sync: String,
}
impl SignalState {
    pub fn new(snapshot: &StateSnapshot, health: &SyncHealth, progress: &str) -> Self {
        let last_status = tray_model::status_name(tray_model::status(snapshot)).to_owned();
        Self {
            last_status,
            last_sync: format!("{}:{}", health.dbus, progress),
        }
    }
    pub fn snapshot_changed(&mut self, s: &StateSnapshot) -> Option<ComponentSignal> {
        let value = tray_model::status_name(tray_model::status(s)).to_owned();
        if value == self.last_status {
            return None;
        }
        self.last_status = value.clone();
        Some(ComponentSignal::StatusChanged(value))
    }
    pub fn sync_changed(&mut self, health: &SyncHealth, progress: &str) -> Option<ComponentSignal> {
        let value = format!("{}:{}", health.dbus, progress);
        if value == self.last_sync {
            return None;
        }
        self.last_sync = value.clone();
        Some(ComponentSignal::SyncProgressChanged(value))
    }
}

/// Present while the running daemon has no session bus.
pub const NO_BUS_MARKER: &str = "no-session-bus";

#[derive(Clone)]
pub struct DesktopComponent {
    pub config: Config,
    disabled: Arc<AtomicBool>,
    open_journal: OpenJournalAccess,
}
impl DesktopComponent {
    pub fn new(config: Config) -> Self {
        Self::with_open_journal(config, OpenJournalAccess::default())
    }
    pub(crate) fn with_open_journal(config: Config, open_journal: OpenJournalAccess) -> Self {
        Self {
            config,
            disabled: Arc::new(AtomicBool::new(false)),
            open_journal,
        }
    }
    pub fn disabled(&self) -> bool {
        self.disabled.load(Ordering::Acquire)
    }
    /// Acquire this singleton before capture, registration, export, recovery, or any other side
    /// effect.
    pub fn acquire_singleton(
        &self,
        bus: &impl BusNameRequester,
        mut log: impl FnMut(&str),
    ) -> bool {
        match bus.request_name(
            std::env::var("SOLSTONE_LINUX_BUS_NAME")
                .unwrap_or_else(|_| OBSERVER_BUS_NAME.to_owned())
                .as_str(),
            zbus::fdo::RequestNameFlags::DoNotQueue,
        ) {
            Ok(
                zbus::fdo::RequestNameReply::PrimaryOwner
                | zbus::fdo::RequestNameReply::AlreadyOwner,
            ) => {
                let _ = std::fs::remove_file(self.config.state_dir().join(NO_BUS_MARKER));
                true
            }
            Ok(_) => {
                log(already_running_message());
                false
            }
            // The capture-root lock already keeps this the only copy. Without a session
            // bus the app runs on, with terminal capture and sync.
            Err(error) => {
                let _ = std::fs::write(self.config.state_dir().join(NO_BUS_MARKER), b"");
                tracing::warn!(%error, "No session bus; running without window control, the panel icon and screen sharing");
                true
            }
        }
    }

    pub async fn watch_until_lost(
        &self,
        mut receiver: tokio::sync::watch::Receiver<StateSnapshot>,
        mut render: impl FnMut(&StateSnapshot) -> Result<(), String>,
    ) {
        let mut cadence = tokio::time::interval(std::time::Duration::from_secs(1));
        cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut dirty = true;
        loop {
            tokio::select! {
                changed=receiver.changed()=>match changed { Ok(())=>{receiver.borrow_and_update();dirty=true},Err(_)=>{tracing::warn!("observer snapshot subscription lost; disabling tray");self.disabled.store(true,Ordering::Release);return}},
                _=cadence.tick()=>{if dirty || receiver.has_changed().unwrap_or(false){let snapshot=receiver.borrow_and_update().clone();if let Err(error)=render(&snapshot){tracing::warn!(%error,"tray model recompute failed; retaining last known layout");}dirty=false}else{let snapshot=receiver.borrow().clone();if let Err(error)=render(&snapshot){tracing::warn!(%error,"tray countdown recompute failed; retaining last known layout");}}}
            }
        }
    }

    /// Watches observer snapshots at 1 Hz only while a StatusNotifierWatcher is online.
    ///
    /// While `watcher_online` is `false`, this task parks on `shutdown` and
    /// `watcher_online` alone with zero periodic timers and zero snapshot renders. On
    /// returning online, it resets the 1 Hz interval and renders once immediately with
    /// the latest snapshot.
    pub(crate) async fn watch_until_lost_while_online(
        &self,
        mut receiver: tokio::sync::watch::Receiver<StateSnapshot>,
        mut watcher_online: tokio::sync::watch::Receiver<bool>,
        mut shutdown: tokio::sync::watch::Receiver<bool>,
        mut render: impl FnMut(&StateSnapshot) -> Result<(), String>,
    ) {
        if *shutdown.borrow() {
            return;
        }
        let mut cadence = tokio::time::interval(std::time::Duration::from_secs(1));
        cadence.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut dirty = true;
        loop {
            if !*watcher_online.borrow() {
                let online = tokio::select! {
                    biased;
                    _ = shutdown.wait_for(|&stopped| stopped) => return,
                    res = watcher_online.wait_for(|&online| online) => res.is_ok(),
                };
                if !online || *shutdown.borrow() {
                    return;
                }
                let snapshot = receiver.borrow_and_update().clone();
                if let Err(error) = render(&snapshot) {
                    tracing::warn!(
                        %error,
                        "tray model recompute failed; retaining last known layout"
                    );
                }
                cadence.reset();
                dirty = false;
                if receiver.has_changed().is_err() {
                    tracing::warn!("observer snapshot subscription lost; disabling tray");
                    self.disabled.store(true, Ordering::Release);
                    return;
                }
                continue;
            }
            tokio::select! {
                biased;
                _ = shutdown.wait_for(|&stopped| stopped) => return,
                res = watcher_online.wait_for(|&online| !online) => {
                    if res.is_err() {
                        return;
                    }
                }
                changed = receiver.changed() => match changed {
                    Ok(()) => {
                        receiver.borrow_and_update();
                        dirty = true;
                    }
                    Err(_) => {
                        tracing::warn!("observer snapshot subscription lost; disabling tray");
                        self.disabled.store(true, Ordering::Release);
                        return;
                    }
                },
                _ = cadence.tick() => {
                    if dirty || receiver.has_changed().unwrap_or(false) {
                        let snapshot = receiver.borrow_and_update().clone();
                        if let Err(error) = render(&snapshot) {
                            tracing::warn!(
                                %error,
                                "tray model recompute failed; retaining last known layout"
                            );
                        }
                        dirty = false;
                    } else {
                        let snapshot = receiver.borrow().clone();
                        if let Err(error) = render(&snapshot) {
                            tracing::warn!(
                                %error,
                                "tray countdown recompute failed; retaining last known layout"
                            );
                        }
                    }
                }
            }
        }
    }
    pub fn command_url<'a>(&'a self, command: &'a crate::tray::TrayCommand) -> Option<&'a str> {
        match command {
            crate::tray::TrayCommand::OpenUrl(url) => Some(url),
            _ => None,
        }
    }
    pub fn perform_desktop_command(&self, command: crate::tray::TrayCommand) -> Result<(), String> {
        match command {
            // Handled by the observer before a command reaches this point.
            #[cfg(feature = "glow")]
            crate::tray::TrayCommand::Glow => Ok(()),
            crate::tray::TrayCommand::SetDesktopCapture(_, _) => Ok(()),
            crate::tray::TrayCommand::OpenJournal => self
                .open_journal
                .open()
                .map_err(|_| open_journal_remediation().into()),
            crate::tray::TrayCommand::OpenUrl(url) => open_detached(url),
            crate::tray::TrayCommand::ReportProblem(status, about) => open_detached(
                crate::support::report_url(crate::tray_model::status_name(status), &about),
            ),
            crate::tray::TrayCommand::OpenConfig => open_detached(self.config.config_path()),
            crate::tray::TrayCommand::CopyAbout(about) => {
                let session = std::env::var_os("XDG_SESSION_TYPE");
                let display = wayland_display();
                let wayland = crate::clipboard::is_wayland(session.as_deref(), display.as_deref());
                match crate::clipboard::copy(&about.text, wayland) {
                    Ok(true) => Ok(()),
                    // Name the one tool this session needs; the notification is the only
                    // place an owner on the portable archive learns it.
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(
                        message!("linux.desktop.couldntcopywithoutxinstallitorrunsolstonel", "value1" => if wayland { "wl-clipboard" } else { "xclip" }),
                    ),
                    _ => Err(
                        text!("linux.desktop.couldntcopyrunsolstonelinuxabouttoselectand").into(),
                    ),
                }
            }
            crate::tray::TrayCommand::CopyInstructions => {
                let text = crate::clipboard::agent_instructions(
                    &self.config.config_path().display().to_string(),
                    &self.config.captures_dir().display().to_string(),
                );
                let session_type = std::env::var_os("XDG_SESSION_TYPE");
                let display = wayland_display();
                let wayland =
                    crate::clipboard::is_wayland(session_type.as_deref(), display.as_deref());
                crate::clipboard::copy(&text, wayland)
                    .map_err(|e| e.to_string())
                    .and_then(|ok| {
                        if ok {
                            Ok(())
                        } else {
                            Err(text!("linux.desktop.clipboardcommandexitedunsuccessfully").into())
                        }
                    })
            }
            crate::tray::TrayCommand::Control(_)
            | crate::tray::TrayCommand::Pause(_)
            | crate::tray::TrayCommand::PauseIndefinite
            | crate::tray::TrayCommand::Resume
            | crate::tray::TrayCommand::RetryScreen
            | crate::tray::TrayCommand::Quit => {
                Err(text!("linux.desktop.observercommandmustberoutedbytherunloopowne").into())
            }
        }
    }
}

/// Opens a file or link with the owner's handler, giving it the display this app
/// may have learned only after it started.
pub(crate) fn open_detached(target: impl AsRef<std::ffi::OsStr>) -> Result<(), String> {
    let mut last = None;
    for mut command in open::commands(target) {
        command
            .envs(crate::desktop_session::display_environment_for_children())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        match command.spawn() {
            Ok(_) => return Ok(()),
            Err(error) => last = Some(error),
        }
    }
    Err(last.map_or_else(
        || "nothing can open this".to_owned(),
        |error| error.to_string(),
    ))
}

fn wayland_display() -> Option<std::ffi::OsString> {
    crate::desktop_session::startup_environment()
        .wayland_display
        .filter(|value| !value.is_empty())
        .map(Into::into)
        .or_else(|| std::env::var_os("WAYLAND_DISPLAY"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::observer::Mode;
    fn snap() -> StateSnapshot {
        StateSnapshot {
            mode: Mode::Idle,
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
        }
    }
    #[test]
    fn component_uses_config() {
        let c = Config {
            base_dir: "/tmp/solstone-test".into(),
            ..Default::default()
        };
        let d = DesktopComponent::new(c.clone());
        assert_eq!(d.config, c);
        assert_eq!(
            d.config.captures_dir(),
            std::path::PathBuf::from("/tmp/solstone-test/captures")
        );
        assert_eq!(d.config.config_path(), c.config_path());
    }

    #[test]
    fn public_links_remain_distinct_from_open_journal() {
        let component = DesktopComponent::new(Config::default());
        let commands = [
            (
                crate::tray::TrayCommand::OpenUrl("https://solstone.app/observers"),
                "https://solstone.app/observers",
            ),
            (
                crate::tray::TrayCommand::OpenUrl("https://github.com/solpbc/solstone-linux"),
                "https://github.com/solpbc/solstone-linux",
            ),
            (
                crate::tray::TrayCommand::OpenUrl("https://solpbc.org/privacy"),
                "https://solpbc.org/privacy",
            ),
        ];
        for (command, expected) in &commands {
            assert_eq!(component.command_url(command), Some(*expected));
        }
        assert_eq!(
            component.command_url(&crate::tray::TrayCommand::OpenJournal),
            None
        );
    }
    #[test]
    fn unavailable_open_journal_has_one_owner_visible_remediation() {
        assert_eq!(
            DesktopComponent::new(Config::default())
                .perform_desktop_command(crate::tray::TrayCommand::OpenJournal),
            Err(
                "could not open your journal. wait for the solstone app to reconnect, then try again."
                    .to_owned()
            )
        );
    }
    #[test]
    fn no_transition_means_no_signal() {
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);
        let s = snap();
        let mut state = SignalState::new(&s, &health, "");
        assert_eq!(state.snapshot_changed(&s), None)
    }
    #[test]
    fn sync_payload_is_composite_and_deduped() {
        let h = crate::sync_health::derive_health(
            &crate::sync_health::SyncFacts::default(),
            0.0,
            600.0,
        );
        let mut s = SignalState::new(&snap(), &h, "");
        assert_eq!(
            s.sync_changed(&h, "3/10"),
            Some(ComponentSignal::SyncProgressChanged(
                "not-reported:3/10".into()
            ))
        );
        assert_eq!(s.sync_changed(&h, "3/10"), None)
    }
    #[test]
    fn pause_emits_paused_status() {
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);
        let initial = snap();
        let mut state = SignalState::new(&initial, &health, "");
        let mut paused = initial;
        paused.paused = true;
        assert_eq!(
            state.snapshot_changed(&paused),
            Some(ComponentSignal::StatusChanged("paused".into()))
        );
    }
    #[test]
    fn resume_emits_status_for_current_mode() {
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);
        for (mode, expected) in [(Mode::Screencast, "recording"), (Mode::Idle, "idle")] {
            let mut paused = snap();
            paused.mode = mode;
            paused.paused = true;
            let mut state = SignalState::new(&paused, &health, "");
            let mut resumed = paused;
            resumed.paused = false;
            assert_eq!(
                state.snapshot_changed(&resumed),
                Some(ComponentSignal::StatusChanged(expected.into()))
            );
        }
    }
    #[test]
    fn auto_resume_emits_current_mode_status() {
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);
        let mut paused = snap();
        paused.mode = Mode::Screencast;
        paused.paused = true;
        paused.pause_until = Some(1.0);
        let mut state = SignalState::new(&paused, &health, "");
        paused.paused = false;
        paused.pause_until = None;
        assert_eq!(
            state.snapshot_changed(&paused),
            Some(ComponentSignal::StatusChanged("recording".into()))
        );
    }
    #[test]
    fn mode_boundary_emits_new_status() {
        let health = crate::sync_health::derive_health(&Default::default(), 0.0, 600.0);
        let initial = snap();
        let mut state = SignalState::new(&initial, &health, "");
        let mut recording = initial;
        recording.mode = Mode::Screencast;
        assert_eq!(
            state.snapshot_changed(&recording),
            Some(ComponentSignal::StatusChanged("recording".into()))
        );
    }
    #[test]
    fn progress_change_emits_syncing_composite() {
        let health = crate::sync_health::derive_health(
            &crate::sync_health::SyncFacts {
                in_progress: true,
                progress: "30s until probe".into(),
                last_successful_contact: Some(0.0),
                link: Some(crate::private_link::LinkFactState {
                    carrier_proven: true,
                    observer_registered: true,
                    ..Default::default()
                }),
                ..Default::default()
            },
            0.0,
            600.0,
        );
        let initial = snap();
        let mut state = SignalState::new(&initial, &health, "");
        assert_eq!(
            state.sync_changed(&health, "30s until probe"),
            Some(ComponentSignal::SyncProgressChanged(
                "syncing:30s until probe".into()
            ))
        );
    }
    #[tokio::test]
    async fn sender_drop_disables_without_panic() {
        let (sink, rx) = crate::observer::WatchStateSink::channel(snap());
        let d = DesktopComponent::new(Config::default());
        drop(sink);
        d.watch_until_lost(rx, |_| Ok(())).await;
        assert!(d.disabled())
    }
    #[tokio::test]
    async fn recompute_failure_keeps_task_alive_until_terminal_loss() {
        let (mut sink, rx) = crate::observer::WatchStateSink::channel(snap());
        let d = DesktopComponent::new(Config::default());
        let disabled = d.disabled.clone();
        let task =
            tokio::spawn(async move { d.watch_until_lost(rx, |_| Err("boom".into())).await });
        crate::observer::StateSink::publish(&mut sink, snap());
        tokio::task::yield_now().await;
        assert!(!disabled.load(Ordering::Acquire));
        drop(sink);
        assert!(task.await.is_ok())
    }
    #[tokio::test(start_paused = true)]
    async fn burst_has_a_trailing_render_at_one_hz() {
        let (mut sink, rx) = crate::observer::WatchStateSink::channel(snap());
        let d = DesktopComponent::new(Config::default());
        let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let seen = count.clone();
        let task = tokio::spawn(async move {
            d.watch_until_lost(rx, move |_| {
                seen.fetch_add(1, Ordering::AcqRel);
                Ok(())
            })
            .await
        });
        tokio::task::yield_now().await;
        for _ in 0..5 {
            crate::observer::StateSink::publish(&mut sink, snap());
        }
        tokio::task::yield_now().await;
        assert_eq!(count.load(Ordering::Acquire), 1);
        tokio::time::advance(std::time::Duration::from_secs(1)).await;
        tokio::task::yield_now().await;
        assert_eq!(count.load(Ordering::Acquire), 2);
        drop(sink);
        assert!(task.await.is_ok())
    }
    #[test]
    fn lifecycle_setup_precedes_recovery() {
        let config = Config::default();
        let order = std::cell::RefCell::new(Vec::new());
        let code = crate::observer::lifecycle(
            &config,
            || {
                order.borrow_mut().push("setup");
                true
            },
            |_, _| order.borrow_mut().push("recovery"),
            || Ok(()),
            || Ok(()),
            || false,
        );
        assert_eq!(code, 0);
        assert_eq!(*order.borrow(), ["setup", "recovery"]);
    }
    struct NameBus {
        reply: zbus::fdo::RequestNameReply,
        requested: std::cell::RefCell<Vec<(String, zbus::fdo::RequestNameFlags)>>,
    }
    impl BusNameRequester for NameBus {
        fn request_name(
            &self,
            name: &str,
            flag: zbus::fdo::RequestNameFlags,
        ) -> Result<zbus::fdo::RequestNameReply, String> {
            self.requested.borrow_mut().push((name.to_owned(), flag));
            Ok(match self.reply {
                zbus::fdo::RequestNameReply::PrimaryOwner => {
                    zbus::fdo::RequestNameReply::PrimaryOwner
                }
                zbus::fdo::RequestNameReply::InQueue => zbus::fdo::RequestNameReply::InQueue,
                zbus::fdo::RequestNameReply::Exists => zbus::fdo::RequestNameReply::Exists,
                zbus::fdo::RequestNameReply::AlreadyOwner => {
                    zbus::fdo::RequestNameReply::AlreadyOwner
                }
            })
        }
    }
    #[test]
    fn singleton_name_taken_logs_and_lifecycle_exits_one_before_recovery() {
        let bus = NameBus {
            reply: zbus::fdo::RequestNameReply::Exists,
            requested: Default::default(),
        };
        let component = DesktopComponent::new(Config::default());
        let messages = std::cell::RefCell::new(Vec::new());
        let recovered = std::cell::Cell::new(false);
        let config = Config::default();
        let code = crate::observer::lifecycle(
            &config,
            || {
                component.acquire_singleton(&bus, |message| {
                    messages.borrow_mut().push(message.to_owned())
                })
            },
            |_, _| recovered.set(true),
            || Ok(()),
            || Ok(()),
            || false,
        );
        assert_eq!(code, 1);
        assert!(!recovered.get());
        assert_eq!(*messages.borrow(), [already_running_message()]);
        assert_eq!(
            *bus.requested.borrow(),
            [(
                OBSERVER_BUS_NAME.to_owned(),
                zbus::fdo::RequestNameFlags::DoNotQueue
            )]
        );
    }
    #[test]
    fn singleton_accepts_primary_and_already_owner() {
        for reply in [
            zbus::fdo::RequestNameReply::PrimaryOwner,
            zbus::fdo::RequestNameReply::AlreadyOwner,
        ] {
            let bus = NameBus {
                reply,
                requested: Default::default(),
            };
            assert!(DesktopComponent::new(Config::default()).acquire_singleton(&bus, |_| {}));
        }
    }
}
