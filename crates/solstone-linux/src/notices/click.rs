// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Probe status classification, bounded pending-open click coordination, and
//! the owned [`NoticesHandle`] wired into `Observer1` and `DaemonLiveSettings`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use solstone_notice_presentation::protocol::{
    ListMeta, ListProbeResult, ProbeResult, classify_list_probe, classify_ready_probe,
};
use tokio::sync::{Notify, watch};

use crate::private_link::{NoticeHttp, NoticeRead, OpenJournalAccess, OpenJournalCapability};
use crate::upload::UploadClient;

use super::dbus::open_path_blocking_for;
use super::store;
use super::{
    COPY_API_ONLY, COPY_DENIED, COPY_LOCKED, COPY_OFFLINE, COPY_UNSUPPORTED, HISTORY_PATH,
};

pub(crate) const PENDING_OPEN_TTL: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Support {
    #[default]
    Unknown,
    Offline,
    Locked,
    Denied,
    Transient,
    Unsupported,
    PageReady,
    ApiOnly,
}

impl Support {
    pub(crate) fn subscribed(self) -> bool {
        matches!(self, Self::PageReady)
    }

    pub(crate) fn parked_for_upgrade(self) -> bool {
        matches!(self, Self::Unsupported | Self::ApiOnly)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PendingOpen {
    pub(crate) pairing: String,
    pub(crate) path: &'static str,
    pub(crate) expires_at: Instant,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ClickState {
    pub(crate) pairing: Option<String>,
    pub(crate) support: Support,
    pub(crate) pending: Option<PendingOpen>,
}

pub(crate) fn lock_state(state: &Mutex<ClickState>) -> MutexGuard<'_, ClickState> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn set_support(click_state: &Mutex<ClickState>, pairing: &str, support: Support) {
    let mut state = lock_state(click_state);
    if state.pairing.is_none() || state.pairing.as_deref() == Some(pairing) {
        state.pairing = Some(pairing.to_owned());
        state.support = support;
        if support.parked_for_upgrade() {
            state.pending = None;
        }
    }
}

pub(crate) fn current_support(click_state: &Mutex<ClickState>, pairing: &str) -> Support {
    let state = lock_state(click_state);
    if state.pairing.as_deref() == Some(pairing) {
        state.support
    } else {
        Support::Unknown
    }
}

pub(crate) fn active_pending_deadline(
    click_state: &Mutex<ClickState>,
    pairing: &str,
    now: Instant,
) -> Option<Instant> {
    let mut state = lock_state(click_state);
    let pending = state.pending.as_ref()?;
    if pending.pairing != pairing || now >= pending.expires_at {
        state.pending = None;
        None
    } else {
        Some(pending.expires_at)
    }
}

pub(crate) fn take_valid_pending(
    click_state: &Mutex<ClickState>,
    pairing: &str,
    now: Instant,
) -> Option<&'static str> {
    let mut state = lock_state(click_state);
    let pending = state.pending.take()?;
    (pending.pairing == pairing && now < pending.expires_at).then_some(pending.path)
}

pub(crate) fn classify_list_http(http: &NoticeHttp) -> (ListProbeResult, Support) {
    match http {
        NoticeHttp::Transport => (ListProbeResult::Retry, Support::Offline),
        NoticeHttp::LocalRejected => (ListProbeResult::Retry, Support::Transient),
        NoticeHttp::Answered { status, body } => {
            let result = classify_list_probe(Some(*status), Some(body), false);
            let support = match &result {
                ListProbeResult::NeedsReady { .. } => Support::Unknown,
                ListProbeResult::Older => Support::Unsupported,
                ListProbeResult::Locked => Support::Locked,
                ListProbeResult::Denied => Support::Denied,
                ListProbeResult::Retry => Support::Transient,
            };
            (result, support)
        }
    }
}

pub(crate) fn classify_ready_http(meta: ListMeta, http: &NoticeHttp) -> (ProbeResult, Support) {
    match http {
        NoticeHttp::Transport => (ProbeResult::Retry, Support::Offline),
        NoticeHttp::LocalRejected => (ProbeResult::Retry, Support::Transient),
        NoticeHttp::Answered { status, body } => {
            let result = classify_ready_probe(meta, Some(*status), Some(body), false);
            let support = match &result {
                ProbeResult::Ready { .. } => Support::PageReady,
                ProbeResult::ApiOnly => Support::ApiOnly,
                ProbeResult::Locked => Support::Locked,
                ProbeResult::Denied => Support::Denied,
                ProbeResult::Retry => Support::Transient,
            };
            (result, support)
        }
    }
}

pub(crate) async fn fetch_notice(
    upload: &UploadClient,
    expected_pairing: &str,
    read: NoticeRead,
) -> NoticeHttp {
    let Some(capability) = upload.capability() else {
        return NoticeHttp::Transport;
    };
    if capability.pairing_token() != expected_pairing {
        return NoticeHttp::Transport;
    }
    capability.notice_get(read).await
}

enum ClickPlan {
    Open {
        path: &'static str,
        pairing: String,
        opener: Option<OpenJournalCapability>,
        wake: bool,
    },
    Copy {
        copy: &'static str,
        wake: bool,
    },
}

fn click_json(opened: Option<&str>, copy: &str) -> String {
    match opened {
        Some(path) => serde_json::json!({ "opened": path }).to_string(),
        None => serde_json::json!({ "copy": copy }).to_string(),
    }
}

fn apply_click_probe(
    state: &mut ClickState,
    sent_pairing: &str,
    now_pairing: Option<&str>,
    probe: &NoticeHttp,
    ready: Option<&NoticeHttp>,
    now: Instant,
) -> (Option<&'static str>, &'static str, bool) {
    if now_pairing != Some(sent_pairing)
        || state
            .pairing
            .as_deref()
            .is_some_and(|cur| cur != sent_pairing)
    {
        return (None, COPY_OFFLINE, false);
    }
    state.pairing = Some(sent_pairing.to_owned());
    let (list_res, list_support) = classify_list_http(probe);
    let support = match list_res.list_meta() {
        Some(meta) => ready.map_or(Support::ApiOnly, |r| classify_ready_http(meta, r).1),
        None => list_support,
    };
    state.support = support;
    match support {
        Support::PageReady => {
            state.pending = None;
            (Some(HISTORY_PATH), "", true)
        }
        Support::Unsupported => {
            state.pending = None;
            (None, COPY_UNSUPPORTED, false)
        }
        Support::ApiOnly => {
            state.pending = None;
            (None, COPY_API_ONLY, false)
        }
        other => {
            state.pending = Some(PendingOpen {
                pairing: sent_pairing.to_owned(),
                path: HISTORY_PATH,
                expires_at: now + PENDING_OPEN_TTL,
            });
            let copy = match other {
                Support::Locked => COPY_LOCKED,
                Support::Denied => COPY_DENIED,
                _ => COPY_OFFLINE,
            };
            (None, copy, true)
        }
    }
}

pub(crate) async fn click_with<P, S, F, Fut, O, OFut>(
    state: &Mutex<ClickState>,
    probe_wake: &Notify,
    now: Instant,
    mut pairing: P,
    mut snapshot: S,
    mut fetch: F,
    mut open: O,
) -> String
where
    P: FnMut() -> Option<String>,
    S: FnMut() -> Option<OpenJournalCapability>,
    F: FnMut(&str, NoticeRead) -> Fut,
    Fut: std::future::Future<Output = NoticeHttp>,
    O: FnMut(Option<OpenJournalCapability>, &'static str, String) -> OFut,
    OFut: std::future::Future<Output = Result<(), ()>>,
{
    // Snapshot opener before reading upload pairing so a concurrent swap cannot mismatch them.
    let initial_opener = snapshot();
    let initial_pairing = pairing();
    let cached = {
        let mut current = lock_state(state);
        if current.support == Support::PageReady
            && let Some(p) = initial_pairing.as_ref()
            && current.pairing.as_deref() == Some(p.as_str())
        {
            current.pending = None;
            Some(ClickPlan::Open {
                path: HISTORY_PATH,
                pairing: p.clone(),
                opener: initial_opener,
                wake: false,
            })
        } else {
            None
        }
    };
    let plan = match cached {
        Some(plan) => plan,
        None => {
            let Some(sent) = initial_pairing else {
                return click_json(None, COPY_OFFLINE);
            };
            let probe = fetch(&sent, NoticeRead::Probe).await;
            let ready = if matches!(
                classify_list_http(&probe).0,
                ListProbeResult::NeedsReady { .. }
            ) {
                Some(fetch(&sent, NoticeRead::Ready).await)
            } else {
                None
            };
            let opener = snapshot();
            let now_pairing = pairing();
            let (opened, copy, wake) = apply_click_probe(
                &mut lock_state(state),
                &sent,
                now_pairing.as_deref(),
                &probe,
                ready.as_ref(),
                now,
            );
            match (opened, now_pairing) {
                (Some(path), Some(pairing)) => ClickPlan::Open {
                    path,
                    pairing,
                    opener,
                    wake,
                },
                (Some(_), None) => ClickPlan::Copy {
                    copy: COPY_OFFLINE,
                    wake: false,
                },
                (None, _) => ClickPlan::Copy { copy, wake },
            }
        }
    };
    match plan {
        ClickPlan::Copy { copy, wake } => {
            if wake {
                probe_wake.notify_one();
            }
            click_json(None, copy)
        }
        ClickPlan::Open {
            path,
            pairing,
            opener,
            wake,
        } => {
            if wake {
                probe_wake.notify_one();
            }
            match open(opener, path, pairing).await {
                Ok(()) => click_json(Some(path), ""),
                Err(()) => click_json(None, COPY_OFFLINE),
            }
        }
    }
}

pub(crate) struct HandleInner {
    pub(crate) upload: Arc<UploadClient>,
    pub(crate) open_journal: OpenJournalAccess,
    pub(crate) click_state: Arc<Mutex<ClickState>>,
    pub(crate) alerts_tx: watch::Sender<bool>,
    pub(crate) reset_tx: Option<watch::Sender<u64>>,
    pub(crate) state_dir: PathBuf,
    pub(crate) probe_wake: Arc<Notify>,
}

/// Owned handle to the notification subscriber and history-click handler.
#[derive(Clone, Default)]
pub(crate) struct NoticesHandle {
    inner: Option<Arc<HandleInner>>,
}

impl NoticesHandle {
    pub(crate) fn from_inner(inner: HandleInner) -> Self {
        Self {
            inner: Some(Arc::new(inner)),
        }
    }

    pub(crate) async fn click(&self) -> String {
        let Some(inner) = self.inner.as_ref() else {
            return click_json(None, COPY_OFFLINE);
        };
        let upload_pair = Arc::clone(&inner.upload);
        let upload_fetch = Arc::clone(&inner.upload);
        let open_snap = inner.open_journal.clone();
        let open_check = inner.open_journal.clone();
        click_with(
            &inner.click_state,
            &inner.probe_wake,
            Instant::now(),
            move || upload_pair.capability().map(|c| c.pairing_token()),
            move || open_snap.snapshot().ok(),
            move |expected, read| {
                let upload = Arc::clone(&upload_fetch);
                let expected = expected.to_owned();
                async move { fetch_notice(&upload, &expected, read).await }
            },
            move |opener, path, expected| {
                let access = open_check.clone();
                async move { open_path_blocking_for(&expected, opener, access, path).await }
            },
        )
        .await
    }

    pub(crate) fn set_alerts_enabled(&self, enabled: bool) {
        if let Some(inner) = self.inner.as_ref() {
            let _ = inner.alerts_tx.send(enabled);
            inner.probe_wake.notify_one();
        }
    }

    pub(crate) fn reset_pairing(&self) {
        let Some(inner) = self.inner.as_ref() else {
            return;
        };
        {
            let mut state = lock_state(&inner.click_state);
            state.pairing = None;
            state.support = Support::Unknown;
            state.pending = None;
        }
        if let Some(reset_tx) = &inner.reset_tx {
            reset_tx.send_modify(|n| *n = n.wrapping_add(1));
        } else if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let dir = inner.state_dir.clone();
            handle.spawn_blocking(move || store::forget(&dir));
        } else {
            store::forget(&inner.state_dir);
        }
    }
}
