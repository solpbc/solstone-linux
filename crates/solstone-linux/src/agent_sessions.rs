// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{observer::StateSnapshot, upload::UploadClient};
use solstone_agent_sessions::{CAPABILITY, Delivery, FINALS_CAPABILITY, dispatch};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

/// How often to ask a journal that has not yet listed final replies.
const FINALS_RETRY: Duration = Duration::from_secs(600);
use tokio::sync::watch;

async fn command(dir: &Path, op: &str, source: &str, token: &str) -> Option<serde_json::Value> {
    let (dir, op, source, token) = (
        dir.to_owned(),
        op.to_owned(),
        source.to_owned(),
        token.to_owned(),
    );
    tokio::task::spawn_blocking(move || dispatch(&dir, &op, &source, &token))
        .await
        .ok()?
        .ok()
}

pub(crate) async fn control(dir: PathBuf, agent: &str, action: &str) -> String {
    if matches!(action, "status" | "on" | "once" | "off")
        && let Some(value) = command(&dir, action, agent, "").await
    {
        return value.to_string();
    }
    String::new()
}

/// Turns last replies on or off by what the journal listed. Only a list the
/// journal returned decides.
async fn settle<E>(
    dir: &Path,
    listed: &Result<Vec<String>, E>,
    status: &serde_json::Value,
    pairing: &str,
) -> Option<()> {
    let Ok(listed) = listed else {
        return Some(());
    };
    let takes = listed.iter().any(|c| c == FINALS_CAPABILITY);
    if takes && status["finals"] != true {
        command(dir, "finals", "", pairing).await?;
    } else if !takes && status["finals"] == true {
        command(dir, "finals", "", "").await?;
    }
    Some(())
}

async fn cycle(
    dir: &Path,
    client: &UploadClient,
    paused: &watch::Receiver<StateSnapshot>,
    asked_finals: &mut Option<Instant>,
) -> Option<()> {
    let asked = client.capture_association();
    let writer = asked.capability.as_ref()?.writer();
    let pairing = writer.pairing_id();
    // Settle last replies before reading, so that a one-time import that
    // finishes in one pass is read with them. Asked again only after the
    // journal last answered or last replies were last on a while ago.
    let mut fetched = None;
    if asked_finals.is_none_or(|at| at.elapsed() >= FINALS_RETRY) {
        let before = command(dir, "status", "", "").await?;
        let any_on = ["claude_code", "codex"]
            .iter()
            .any(|a| before[a]["enabled"] == true || before[a]["busy"] == true);
        if any_on && before["finals"] != true {
            if !client.association_is_current(&asked) {
                return None;
            }
            let listed = client.capability()?.system_capabilities().await;
            settle(dir, &listed, &before, pairing).await?;
            if listed.is_ok() {
                *asked_finals = Some(Instant::now());
            }
            fetched = Some(listed);
        }
    }
    let status = command(dir, "scan", "", pairing).await?;
    if status["finals"] == true {
        *asked_finals = Some(Instant::now());
    }
    let pending = ["claude_code", "codex"]
        .iter()
        .any(|a| status[a]["pending"].as_u64().unwrap_or_default() > 0);
    if !pending {
        return Some(());
    }
    if !client.association_is_current(&asked) {
        return None;
    }
    let fetched = match fetched {
        Some(listed) => listed,
        None => client.capability()?.system_capabilities().await,
    };
    settle(dir, &fetched, &status, pairing).await?;
    let listed = fetched.unwrap_or_default();
    if !listed.iter().any(|c| c == CAPABILITY) {
        for source in ["claude_code", "codex"] {
            if status[source]["pending"].as_u64().unwrap_or_default() > 0 {
                command(dir, "trouble", source, "").await?;
            }
        }
        return None;
    }
    loop {
        let Some(d) =
            serde_json::from_value::<Option<Delivery>>(command(dir, "next", "", "").await?).ok()?
        else {
            return Some(());
        };
        if command(dir, "ready", &d.source, "").await? != true {
            continue;
        }
        if paused.borrow().paused || client.is_revoked() || !client.association_is_current(&asked) {
            return None;
        }
        let reply = client
            .upload_source_segment(
                &d.day,
                &d.segment,
                std::slice::from_ref(&d.path),
                None,
                Some(&d.source),
            )
            .await;
        if reply.stale_capability || !client.association_is_current(&asked) {
            return None;
        }
        if !reply.success {
            command(dir, "trouble", &d.source, "").await?;
            continue;
        }
        command(dir, "ack", &d.source, &d.token).await?;
    }
}

pub(crate) async fn run(
    dir: PathBuf,
    client: Arc<UploadClient>,
    paused: watch::Receiver<StateSnapshot>,
) {
    let mut asked_finals = None;
    loop {
        if !paused.borrow().paused && client.has_capability() && !client.is_revoked() {
            let _ = cycle(&dir, &client, &paused, &mut asked_finals).await;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}
