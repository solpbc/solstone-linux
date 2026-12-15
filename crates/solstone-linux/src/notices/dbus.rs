// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Single shared session D-Bus client for `org.freedesktop.Notifications`.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use solstone_notice_presentation::protocol::valid_notice_id;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use zbus::message::Type as MessageType;
use zbus::{Connection, MatchRule, Message, MessageStream};

use crate::private_link::{OpenJournalAccess, OpenJournalCapability};

pub(crate) const NOTIFICATIONS_DEST: &str = "org.freedesktop.Notifications";
pub(crate) const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";
pub(crate) const NOTIFICATIONS_IFACE: &str = "org.freedesktop.Notifications";
const DBUS_DEST: &str = "org.freedesktop.DBus";
const DBUS_IFACE: &str = "org.freedesktop.DBus";

const PROBE_TIMEOUT: Duration = Duration::from_millis(800);
const POST_TIMEOUT: Duration = Duration::from_secs(5);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(2);
const CLOSE_ALL_TIMEOUT: Duration = Duration::from_secs(2);

pub(crate) type ActionOpener = Arc<
    dyn Fn(
            String,
            OpenJournalCapability,
            OpenJournalAccess,
            String,
        ) -> Pin<Box<dyn Future<Output = ()> + Send>>
        + Send
        + Sync,
>;

/// Escape journal text for freedesktop notification markup bodies.
pub(crate) fn notice_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) fn activate_path(id: &str) -> Option<String> {
    valid_notice_id(id).then(|| format!("/app/notifications/{id}"))
}

pub(crate) async fn open_path_blocking_for(
    expected_pairing: &str,
    capability: Option<OpenJournalCapability>,
    access: OpenJournalAccess,
    path: &str,
) -> Result<(), ()> {
    let capability = capability.ok_or(())?;
    if capability.pairing_token().as_deref() != Some(expected_pairing) {
        return Err(());
    }
    let expected = expected_pairing.to_owned();
    let target = path.to_owned();
    tokio::task::spawn_blocking(move || {
        let still_valid = || {
            capability.pairing_token().as_deref() == Some(expected.as_str())
                && access
                    .snapshot()
                    .ok()
                    .is_some_and(|now| capability.same_target(&now))
        };
        if !still_valid() {
            return Err(());
        }
        capability.open_at_path_if(&target, still_valid)
    })
    .await
    .unwrap_or(Err(()))
}

/// Checks whether `org.freedesktop.Notifications` is owned or D-Bus-activatable.
pub(crate) async fn notification_service_available(connection: &Connection) -> bool {
    if !connection.is_bus() {
        return true;
    }
    let Ok(Ok(proxy)) =
        tokio::time::timeout(PROBE_TIMEOUT, zbus::fdo::DBusProxy::new(connection)).await
    else {
        return false;
    };
    let Ok(bus_name) = zbus::names::BusName::try_from(NOTIFICATIONS_DEST) else {
        return false;
    };
    let has_owner = tokio::time::timeout(PROBE_TIMEOUT, proxy.name_has_owner(bus_name))
        .await
        .ok()
        .and_then(Result::ok)
        .unwrap_or(false);
    if has_owner {
        return true;
    }
    let activatable = tokio::time::timeout(PROBE_TIMEOUT, proxy.list_activatable_names())
        .await
        .ok()
        .and_then(Result::ok)
        .is_some_and(|names| names.iter().any(|n| n.as_str() == NOTIFICATIONS_DEST));
    super::notification_service_present(has_owner, activatable)
}

struct ActiveBanner {
    id: String,
    origin: OpenJournalCapability,
    expected_pairing: String,
}

enum Cmd {
    Post {
        id: String,
        title: String,
        body: String,
        origin: OpenJournalCapability,
        expected_pairing: String,
        reply: oneshot::Sender<Result<String, ()>>,
    },
    Close {
        os_id: String,
        reply: oneshot::Sender<()>,
    },
    CloseAll {
        reply: oneshot::Sender<()>,
    },
}

struct SignalStreams {
    primary: MessageStream,
    owner: Option<Box<MessageStream>>,
}

impl SignalStreams {
    async fn next(&mut self) -> Option<zbus::Result<Message>> {
        if let Some(owner) = self.owner.as_mut() {
            tokio::select! {
                item = self.primary.next() => item,
                item = owner.next() => item,
            }
        } else {
            self.primary.next().await
        }
    }
}

pub(crate) struct DbusNotifier {
    cmd_tx: Option<mpsc::Sender<Cmd>>,
    task: Option<JoinHandle<()>>,
}

impl DbusNotifier {
    pub(crate) async fn start(
        connection: Connection,
        open_journal: OpenJournalAccess,
        active_tx: watch::Sender<Vec<String>>,
        service_tx: watch::Sender<u64>,
    ) -> Result<Self, ()> {
        let opener: ActionOpener = Arc::new(|expected, origin, access, path| {
            Box::pin(async move {
                let _ = open_path_blocking_for(&expected, Some(origin), access, &path).await;
            })
        });
        Self::start_with_opener(connection, open_journal, active_tx, service_tx, opener).await
    }

    pub(crate) async fn start_with_opener(
        connection: Connection,
        open_journal: OpenJournalAccess,
        active_tx: watch::Sender<Vec<String>>,
        service_tx: watch::Sender<u64>,
        opener: ActionOpener,
    ) -> Result<Self, ()> {
        let streams = subscribe_streams(&connection).await?;
        let (cmd_tx, cmd_rx) = mpsc::channel(32);
        let task = tokio::spawn(run_actor(
            connection,
            streams,
            cmd_rx,
            active_tx,
            service_tx,
            open_journal,
            opener,
        ));
        Ok(Self {
            cmd_tx: Some(cmd_tx),
            task: Some(task),
        })
    }

    pub(crate) async fn post(
        &self,
        id: String,
        title: String,
        body: String,
        origin: OpenJournalCapability,
        expected_pairing: String,
    ) -> Result<String, ()> {
        let tx = self.cmd_tx.as_ref().ok_or(())?;
        let (reply, rx) = oneshot::channel();
        tx.send(Cmd::Post {
            id,
            title,
            body,
            origin,
            expected_pairing,
            reply,
        })
        .await
        .map_err(|_| ())?;
        rx.await.unwrap_or(Err(()))
    }

    pub(crate) async fn close(&self, os_id: &str) {
        if let Some(tx) = self.cmd_tx.as_ref() {
            let (reply, rx) = oneshot::channel();
            if tx
                .send(Cmd::Close {
                    os_id: os_id.to_owned(),
                    reply,
                })
                .await
                .is_ok()
            {
                let _ = rx.await;
            }
        }
    }

    pub(crate) async fn close_all(&self) {
        if let Some(tx) = self.cmd_tx.as_ref() {
            let (reply, rx) = oneshot::channel();
            if tx.send(Cmd::CloseAll { reply }).await.is_ok() {
                let _ = rx.await;
            }
        }
    }

    pub(crate) async fn shutdown(mut self) {
        self.cmd_tx.take();
        if let Some(mut task) = self.task.take()
            && tokio::time::timeout(CLOSE_ALL_TIMEOUT, &mut task)
                .await
                .is_err()
        {
            task.abort();
            let _ = tokio::time::timeout(Duration::from_millis(200), task).await;
        }
    }
}

async fn subscribe_streams(connection: &Connection) -> Result<SignalStreams, ()> {
    if !connection.is_bus() {
        return Ok(SignalStreams {
            primary: MessageStream::from(connection),
            owner: None,
        });
    }
    let notif_rule = MatchRule::builder()
        .msg_type(MessageType::Signal)
        .interface(NOTIFICATIONS_IFACE)
        .and_then(|r| r.path(NOTIFICATIONS_PATH))
        .map(|r| r.build())
        .map_err(|_| ())?;
    let primary = tokio::time::timeout(
        PROBE_TIMEOUT,
        MessageStream::for_match_rule(notif_rule, connection, None),
    )
    .await
    .map_err(|_| {
        tracing::warn!("timed out subscribing to notification D-Bus signals");
    })?
    .map_err(|error| {
        tracing::warn!(%error, "could not subscribe to notification D-Bus signals");
    })?;
    let owner = match MatchRule::builder()
        .msg_type(MessageType::Signal)
        .sender(DBUS_DEST)
        .and_then(|r| r.interface(DBUS_IFACE))
        .and_then(|r| r.member("NameOwnerChanged"))
        .and_then(|r| r.add_arg(NOTIFICATIONS_DEST))
        .map(|r| r.build())
    {
        Ok(rule) => match tokio::time::timeout(
            PROBE_TIMEOUT,
            MessageStream::for_match_rule(rule, connection, None),
        )
        .await
        {
            Ok(Ok(stream)) => Some(Box::new(stream)),
            Ok(Err(error)) => {
                tracing::warn!(%error, "could not subscribe to notification service owner changes");
                None
            }
            Err(_) => {
                tracing::warn!("timed out subscribing to notification service owner changes");
                None
            }
        },
        Err(error) => {
            tracing::warn!(%error, "could not build NameOwnerChanged match rule");
            None
        }
    };
    Ok(SignalStreams { primary, owner })
}

async fn run_actor(
    connection: Connection,
    mut streams: SignalStreams,
    mut cmd_rx: mpsc::Receiver<Cmd>,
    active_tx: watch::Sender<Vec<String>>,
    service_tx: watch::Sender<u64>,
    open_journal: OpenJournalAccess,
    opener: ActionOpener,
) {
    let mut active: HashMap<u32, ActiveBanner> = HashMap::new();
    let mut service_seq: u64 = 0;
    let mut stream_open = true;

    loop {
        if stream_open {
            tokio::select! {
                cmd = cmd_rx.recv() => {
                    let Some(cmd) = cmd else { break };
                    handle_cmd(cmd, &connection, &mut active, &active_tx).await;
                }
                msg = streams.next() => match msg {
                    Some(Ok(message)) => handle_signal(
                        &message, &mut active, &active_tx, &service_tx,
                        &mut service_seq, &open_journal, &opener,
                    ),
                    Some(Err(error)) => tracing::warn!(%error, "notification D-Bus signal error"),
                    None => {
                        stream_open = false;
                        if !active.is_empty() {
                            active.clear();
                            publish_active(&active_tx, &active);
                        }
                    }
                }
            }
        } else {
            let Some(cmd) = cmd_rx.recv().await else {
                break;
            };
            handle_cmd(cmd, &connection, &mut active, &active_tx).await;
        }
    }
}

async fn handle_cmd(
    cmd: Cmd,
    connection: &Connection,
    active: &mut HashMap<u32, ActiveBanner>,
    active_tx: &watch::Sender<Vec<String>>,
) {
    match cmd {
        Cmd::Post {
            id,
            title,
            body,
            origin,
            expected_pairing,
            reply,
        } => {
            let result =
                match tokio::time::timeout(POST_TIMEOUT, send_notify(connection, &title, &body))
                    .await
                {
                    Ok(Ok(dbus_id)) if dbus_id != 0 => {
                        active.insert(
                            dbus_id,
                            ActiveBanner {
                                id,
                                origin,
                                expected_pairing,
                            },
                        );
                        publish_active(active_tx, active);
                        Ok(dbus_id.to_string())
                    }
                    Ok(Ok(_)) => Err(()),
                    Ok(Err(error)) => {
                        tracing::warn!(%error, "failed to post desktop notification");
                        Err(())
                    }
                    Err(_) => {
                        tracing::warn!("desktop notification post timed out");
                        Err(())
                    }
                };
            let _ = reply.send(result);
        }
        Cmd::Close { os_id, reply } => {
            if let Ok(dbus_id) = os_id.parse::<u32>() {
                let removed = active.remove(&dbus_id).is_some();
                let _ = tokio::time::timeout(CLOSE_TIMEOUT, send_close(connection, dbus_id)).await;
                if removed {
                    publish_active(active_tx, active);
                }
            }
            let _ = reply.send(());
        }
        Cmd::CloseAll { reply } => {
            let ids: Vec<u32> = active.drain().map(|(id, _)| id).collect();
            publish_active(active_tx, active);
            if !ids.is_empty() {
                let closes = ids.into_iter().map(|id| send_close(connection, id));
                let _ =
                    tokio::time::timeout(CLOSE_ALL_TIMEOUT, futures_util::future::join_all(closes))
                        .await;
            }
            let _ = reply.send(());
        }
    }
}

fn handle_signal(
    message: &Message,
    active: &mut HashMap<u32, ActiveBanner>,
    active_tx: &watch::Sender<Vec<String>>,
    service_tx: &watch::Sender<u64>,
    service_seq: &mut u64,
    open_journal: &OpenJournalAccess,
    opener: &ActionOpener,
) {
    let header = message.header();
    if header.message_type() != MessageType::Signal {
        return;
    }
    match (
        header.interface().map(|i| i.as_str()),
        header.member().map(|m| m.as_str()),
    ) {
        (Some(NOTIFICATIONS_IFACE), Some("ActionInvoked")) => {
            if let Ok((dbus_id, action_key)) = message.body().deserialize::<(u32, String)>()
                && action_key == "default"
                && let Some(banner) = active.get(&dbus_id)
                && let Some(path) = activate_path(&banner.id)
            {
                tokio::spawn((opener)(
                    banner.expected_pairing.clone(),
                    banner.origin.clone(),
                    open_journal.clone(),
                    path,
                ));
            }
        }
        (Some(NOTIFICATIONS_IFACE), Some("NotificationClosed")) => {
            if let Ok((dbus_id, _)) = message.body().deserialize::<(u32, u32)>()
                && active.remove(&dbus_id).is_some()
            {
                publish_active(active_tx, active);
            }
        }
        (Some(DBUS_IFACE), Some("NameOwnerChanged")) => {
            if let Ok((name, old_owner, new_owner)) =
                message.body().deserialize::<(String, String, String)>()
                && name == NOTIFICATIONS_DEST
            {
                if !old_owner.is_empty() && old_owner != new_owner && !active.is_empty() {
                    active.clear();
                    publish_active(active_tx, active);
                }
                *service_seq = service_seq.wrapping_add(1);
                let _ = service_tx.send(*service_seq);
            }
        }
        _ => {}
    }
}

fn publish_active(active_tx: &watch::Sender<Vec<String>>, active: &HashMap<u32, ActiveBanner>) {
    let mut ids: Vec<u32> = active.keys().copied().collect();
    ids.sort_unstable();
    let _ = active_tx.send(ids.into_iter().map(|id| id.to_string()).collect());
}

async fn send_notify(connection: &Connection, title: &str, body: &str) -> zbus::Result<u32> {
    let escaped = notice_text(body);
    let actions = [
        "default",
        solstone_i18n::text!("linux.copy.noticehistoryopen"),
    ];
    let hints: HashMap<&str, zbus::zvariant::Value<'_>> = HashMap::new();
    let reply = connection
        .call_method(
            connection.is_bus().then_some(NOTIFICATIONS_DEST),
            NOTIFICATIONS_PATH,
            Some(NOTIFICATIONS_IFACE),
            "Notify",
            &(
                solstone_i18n::text!("linux.metadata.name"),
                0u32,
                "",
                title,
                escaped.as_str(),
                actions.as_slice(),
                hints,
                0i32,
            ),
        )
        .await?;
    reply.body().deserialize::<u32>()
}

async fn send_close(connection: &Connection, dbus_id: u32) {
    let _ = connection
        .call_method(
            connection.is_bus().then_some(NOTIFICATIONS_DEST),
            NOTIFICATIONS_PATH,
            Some(NOTIFICATIONS_IFACE),
            "CloseNotification",
            &(dbus_id,),
        )
        .await;
}
