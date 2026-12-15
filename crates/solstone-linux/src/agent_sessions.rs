// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use crate::{observer::StateSnapshot, upload::UploadClient};
use solstone_agent_sessions::{CAPABILITY, Delivery, dispatch};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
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

async fn cycle(
    dir: &Path,
    client: &UploadClient,
    paused: &watch::Receiver<StateSnapshot>,
) -> Option<()> {
    let asked = client.capture_association();
    let writer = asked.capability.as_ref()?.writer();
    let status = command(dir, "scan", "", writer.pairing_id()).await?;
    if !["claude_code", "codex"]
        .iter()
        .any(|a| status[a]["pending"].as_u64().unwrap_or_default() > 0)
    {
        return Some(());
    }
    if !client.association_is_current(&asked) {
        return None;
    }
    if !client
        .capability()?
        .system_capabilities()
        .await
        .unwrap_or_default()
        .iter()
        .any(|c| c == CAPABILITY)
    {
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
    loop {
        if !paused.borrow().paused && client.has_capability() && !client.is_revoked() {
            let _ = cycle(&dir, &client, &paused).await;
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}
