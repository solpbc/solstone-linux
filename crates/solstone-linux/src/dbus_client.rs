// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use std::time::Duration;
use zbus::Connection;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
pub const PAIRING_TIMEOUT: Duration = crate::window_control::PAIR_BOUND;
// Covers a social-capability probe over a LAN-then-relay dial plus browser launch.
const OPEN_JOURNAL_TIMEOUT: Duration = Duration::from_secs(20);
// The pair itself, plus the journal's mint and the app's own proof around it.
const CONNECT_LOCAL_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum ControlClientError {
    NoOwner,
    LostOwner,
    UnknownMethod,
    Timeout,
    Transport(String),
    Call(String),
}

impl ControlClientError {
    /// Returns `true` when the error indicates the underlying D-Bus session
    /// connection may be broken or wedged and should be discarded from a pool.
    pub fn is_connection_broken(&self) -> bool {
        matches!(self, Self::Transport(_) | Self::Timeout)
    }
}

impl std::fmt::Display for ControlClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoOwner => write!(f, "service has no owner"),
            Self::LostOwner => write!(f, "service owner changed during call"),
            Self::UnknownMethod => write!(f, "method not supported by service"),
            Self::Timeout => write!(f, "call timed out"),
            Self::Transport(msg) => write!(f, "dbus transport failed: {msg}"),
            Self::Call(msg) => write!(f, "dbus call failed: {msg}"),
        }
    }
}

impl std::error::Error for ControlClientError {}

impl From<zbus::Error> for ControlClientError {
    fn from(err: zbus::Error) -> Self {
        classify_zbus_error(&err)
    }
}

impl From<zbus::fdo::Error> for ControlClientError {
    fn from(err: zbus::fdo::Error) -> Self {
        classify_zbus_error(&zbus::Error::from(err))
    }
}

pub fn classify_zbus_error(err: &zbus::Error) -> ControlClientError {
    match err {
        zbus::Error::MethodError(name, _, _) => {
            let name_str = name.as_str();
            if name_str == "org.freedesktop.DBus.Error.UnknownMethod" {
                ControlClientError::UnknownMethod
            } else if name_str == "org.freedesktop.DBus.Error.NoReply"
                || name_str == "org.freedesktop.DBus.Error.Timeout"
                || name_str == "org.freedesktop.DBus.Error.TimedOut"
            {
                ControlClientError::Timeout
            } else if name_str == "org.freedesktop.DBus.Error.ServiceUnknown"
                || name_str == "org.freedesktop.DBus.Error.NameHasNoOwner"
            {
                ControlClientError::NoOwner
            } else if name_str == "org.freedesktop.DBus.Error.Disconnected"
                || name_str == "org.freedesktop.DBus.Error.IOError"
            {
                ControlClientError::Transport(name_str.to_string())
            } else {
                ControlClientError::Call(name_str.to_string())
            }
        }
        zbus::Error::FDO(boxed_fdo) => match boxed_fdo.as_ref() {
            zbus::fdo::Error::UnknownMethod(_) => ControlClientError::UnknownMethod,
            zbus::fdo::Error::Timeout(_)
            | zbus::fdo::Error::NoReply(_)
            | zbus::fdo::Error::TimedOut(_) => ControlClientError::Timeout,
            zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_) => {
                ControlClientError::NoOwner
            }
            zbus::fdo::Error::Disconnected(_) | zbus::fdo::Error::IOError(_) => {
                ControlClientError::Transport(boxed_fdo.to_string())
            }
            other => ControlClientError::Call(other.to_string()),
        },
        zbus::Error::InputOutput(_)
        | zbus::Error::Handshake(_)
        | zbus::Error::Address(_)
        | zbus::Error::MissingParameter(_) => ControlClientError::Transport(err.to_string()),
        other => ControlClientError::Call(other.to_string()),
    }
}

struct BusPool<C> {
    cached: std::sync::Mutex<Option<(u64, C)>>,
    next_gen: std::sync::atomic::AtomicU64,
    connect_lock: tokio::sync::Mutex<()>,
}

impl<C> BusPool<C> {
    fn new() -> Self {
        Self {
            cached: std::sync::Mutex::new(None),
            next_gen: std::sync::atomic::AtomicU64::new(1),
            connect_lock: tokio::sync::Mutex::new(()),
        }
    }

    async fn get_or_connect<F, Fut>(&self, connect: F) -> Result<(u64, C), ControlClientError>
    where
        C: Clone,
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<C, ControlClientError>>,
    {
        if let Some(entry) = self
            .cached
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Ok(entry);
        }
        let _guard = self.connect_lock.lock().await;
        if let Some(entry) = self
            .cached
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
        {
            return Ok(entry);
        }
        let conn = connect().await?;
        let gen_id = self
            .next_gen
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let entry = (gen_id, conn);
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = Some(entry.clone());
        Ok(entry)
    }

    fn invalidate(&self) {
        *self.cached.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn invalidate_generation(&self, gen_id: u64) {
        let mut guard = self.cached.lock().unwrap_or_else(|e| e.into_inner());
        if guard.as_ref().is_some_and(|(cur, _)| *cur == gen_id) {
            *guard = None;
        }
    }
}

/// Caller-owned single-flight session bus connection pool.
///
/// Reuses one `zbus::Connection::session()` across calls so callers do not
/// open a fresh D-Bus socket (`Hello`) on every poll. Call `invalidate_client()`
/// whenever a call reports `ControlClientError::is_connection_broken()`.
pub struct SessionBusPool {
    inner: BusPool<Connection>,
}

impl Default for SessionBusPool {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionBusPool {
    pub fn new() -> Self {
        Self {
            inner: BusPool::new(),
        }
    }

    pub async fn client(&self) -> Result<ControlClient, ControlClientError> {
        let (gen_id, conn) = self
            .inner
            .get_or_connect(|| async {
                tokio::time::timeout(DEFAULT_TIMEOUT, Connection::session())
                    .await
                    .map_err(|_| ControlClientError::Timeout)?
                    .map_err(ControlClientError::from)
            })
            .await?;
        Ok(ControlClient::new(conn).with_pool_generation(gen_id))
    }

    pub fn invalidate(&self) {
        self.inner.invalidate();
    }

    /// Evicts the cached connection only if it matches `client`'s pool
    /// generation, preventing stale in-flight failures from evicting a newer
    /// healthy connection.
    pub fn invalidate_client(&self, client: &ControlClient) {
        if let Some(gen_id) = client.pool_generation() {
            self.inner.invalidate_generation(gen_id);
        }
    }

    pub fn invalidate_generation(&self, generation: u64) {
        self.inner.invalidate_generation(generation);
    }
}

async fn run_with_verified_owner<T, FOwner, FutOwner, FBody, FutBody>(
    expected_owner: Option<&str>,
    get_owner: FOwner,
    body: FBody,
) -> Result<(String, T), ControlClientError>
where
    FOwner: Fn() -> FutOwner,
    FutOwner: std::future::Future<Output = Result<String, ControlClientError>>,
    FBody: FnOnce(String) -> FutBody,
    FutBody: std::future::Future<Output = Result<T, ControlClientError>>,
{
    let owner = get_owner().await?;
    if let Some(expected) = expected_owner {
        verify_owner(Some(&owner), expected)?;
    }
    let value = body(owner.clone()).await?;
    let current = get_owner().await?;
    verify_owner(Some(&current), &owner)?;
    Ok((owner, value))
}

/// Handle passed inside [`ControlClient::with_verified_owner`] whose calls
/// address the bracket's immutable unique bus owner directly without repeating
/// `GetNameOwner` on every sub-call.
pub struct OwnerPinnedClient {
    connection: Connection,
    owner: String,
}

impl OwnerPinnedClient {
    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub async fn get_connection_unix_process_id(&self) -> Result<u32, ControlClientError> {
        ControlClient::new(self.connection.clone())
            .get_connection_unix_process_id(&self.owner)
            .await
    }

    async fn call_method(
        &self,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
        timeout: Duration,
    ) -> Result<String, ControlClientError> {
        call_method_to_owner(&self.connection, &self.owner, method, body, timeout).await
    }

    pub async fn get_control_state(&self) -> Result<String, ControlClientError> {
        self.call_method("GetControlState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn local_journal_offer(&self) -> Result<String, ControlClientError> {
        self.call_method("LocalJournalOffer", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn known_vaults(&self) -> Result<String, ControlClientError> {
        self.call_method("KnownVaults", &(), DEFAULT_TIMEOUT).await
    }

    pub async fn obsidian_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ObsidianState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportState", &(), DEFAULT_TIMEOUT).await
    }

    pub async fn import_discovery_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportDiscoveryState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn takeout_photos_state(&self) -> Result<String, ControlClientError> {
        self.call_method("TakeoutPhotosState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn folders_state(&self) -> Result<String, ControlClientError> {
        self.call_method("FoldersState", &(), DEFAULT_TIMEOUT).await
    }

    pub async fn agent_sessions_status(&self) -> Result<String, ControlClientError> {
        self.call_method("AgentSessionsStatus", &(), DEFAULT_TIMEOUT)
            .await
    }
}

async fn call_method_to_owner<T>(
    connection: &Connection,
    owner: &str,
    method: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
    timeout: Duration,
) -> Result<T, ControlClientError>
where
    T: for<'de> serde::Deserialize<'de> + zbus::zvariant::Type,
{
    let interface = crate::desktop_component::OBSERVER_BUS_NAME;
    #[cfg(feature = "glow")]
    let interface = if method == "Glow" {
        "org.solpbc.solstone.Glow1"
    } else {
        interface
    };
    #[cfg(feature = "spl2")]
    let interface = if method == "VerifiedPairing" {
        "org.solpbc.solstone.Pairing1"
    } else {
        interface
    };
    let call_future = connection.call_method(
        Some(owner),
        crate::shell::OBSERVER_PATH,
        Some(interface),
        method,
        body,
    );
    let reply = tokio::time::timeout(timeout, call_future)
        .await
        .map_err(|_| ControlClientError::Timeout)?
        .map_err(|error| match &error {
            // The name can be owned before the control object is exported.
            zbus::Error::MethodError(name, _, _)
                if method == "WriteSetting"
                    && name.as_str() == "org.freedesktop.DBus.Error.UnknownObject" =>
            {
                ControlClientError::UnknownMethod
            }
            _ => ControlClientError::from(error),
        })?;

    let result: T = reply
        .body()
        .deserialize()
        .map_err(ControlClientError::from)?;
    Ok(result)
}

pub fn verify_owner(
    current_owner: Option<&str>,
    expected_owner: &str,
) -> Result<(), ControlClientError> {
    match current_owner {
        None => Err(ControlClientError::NoOwner),
        Some(owner) if owner == expected_owner => Ok(()),
        Some(_) => Err(ControlClientError::LostOwner),
    }
}

pub struct ControlClient {
    connection: Connection,
    expected_owner: Option<String>,
    pool_generation: Option<u64>,
}

impl ControlClient {
    pub fn new(connection: Connection) -> Self {
        Self {
            connection,
            expected_owner: None,
            pool_generation: None,
        }
    }

    fn with_pool_generation(mut self, generation: u64) -> Self {
        self.pool_generation = Some(generation);
        self
    }

    pub fn pool_generation(&self) -> Option<u64> {
        self.pool_generation
    }

    pub fn expect_owner(mut self, owner: String) -> Self {
        self.expected_owner = Some(owner);
        self
    }

    pub async fn session() -> Result<Self, ControlClientError> {
        let connection = tokio::time::timeout(DEFAULT_TIMEOUT, Connection::session())
            .await
            .map_err(|_| ControlClientError::Timeout)??;
        Ok(Self::new(connection))
    }

    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Runs a batch of calls against one unique bus owner, verifying `GetNameOwner`
    /// once on entry and once on exit before returning the batch result.
    pub async fn with_verified_owner<T, F, Fut>(
        &self,
        f: F,
    ) -> Result<(String, T), ControlClientError>
    where
        F: FnOnce(OwnerPinnedClient) -> Fut,
        Fut: std::future::Future<Output = Result<T, ControlClientError>>,
    {
        run_with_verified_owner(
            self.expected_owner.as_deref(),
            || self.get_owner(),
            |owner| {
                let pinned = OwnerPinnedClient {
                    connection: self.connection.clone(),
                    owner,
                };
                f(pinned)
            },
        )
        .await
    }

    pub async fn get_owner(&self) -> Result<String, ControlClientError> {
        tokio::time::timeout(DEFAULT_TIMEOUT, self.get_owner_inner())
            .await
            .map_err(|_| ControlClientError::Timeout)?
    }

    async fn get_owner_inner(&self) -> Result<String, ControlClientError> {
        let dbus_proxy = zbus::fdo::DBusProxy::new(&self.connection).await?;
        let name: zbus::names::BusName = crate::desktop_component::OBSERVER_BUS_NAME
            .try_into()
            .map_err(|e: zbus::names::Error| ControlClientError::Call(e.to_string()))?;
        match dbus_proxy.get_name_owner(name).await {
            Ok(owner) => Ok(owner.to_string()),
            Err(err) => Err(ControlClientError::from(err)),
        }
    }

    pub async fn get_connection_unix_process_id(
        &self,
        bus_name: &str,
    ) -> Result<u32, ControlClientError> {
        tokio::time::timeout(DEFAULT_TIMEOUT, self.get_pid_inner(bus_name))
            .await
            .map_err(|_| ControlClientError::Timeout)?
    }

    async fn get_pid_inner(&self, bus_name: &str) -> Result<u32, ControlClientError> {
        let dbus_proxy = zbus::fdo::DBusProxy::new(&self.connection).await?;
        let name: zbus::names::BusName = bus_name
            .try_into()
            .map_err(|e: zbus::names::Error| ControlClientError::Call(e.to_string()))?;
        match dbus_proxy.get_connection_unix_process_id(name).await {
            Ok(pid) => Ok(pid),
            Err(err) => Err(ControlClientError::from(err)),
        }
    }

    async fn call_method(
        &self,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
        timeout: Duration,
    ) -> Result<String, ControlClientError> {
        self.call_method_reply::<String>(method, body, timeout)
            .await
    }

    async fn call_method_reply<T>(
        &self,
        method: &str,
        body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
        timeout: Duration,
    ) -> Result<T, ControlClientError>
    where
        T: for<'de> serde::Deserialize<'de> + zbus::zvariant::Type,
    {
        let initial_owner = self.get_owner().await?;
        if let Some(expected) = &self.expected_owner {
            verify_owner(Some(&initial_owner), expected)?;
        }

        let result: T =
            call_method_to_owner(&self.connection, &initial_owner, method, body, timeout).await?;

        let current_owner = self.get_owner().await?;
        verify_owner(Some(&current_owner), &initial_owner)?;

        Ok(result)
    }

    pub async fn get_control_state(&self) -> Result<String, ControlClientError> {
        self.call_method("GetControlState", &(), DEFAULT_TIMEOUT)
            .await
    }

    #[cfg(feature = "spl2")]
    pub async fn verified_pairing(
        &self,
        action: &str,
        first: &str,
        second: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "VerifiedPairing",
            &(action, first, second),
            CONNECT_LOCAL_TIMEOUT,
        )
        .await
    }

    pub async fn begin_pairing(&self, link: &str) -> Result<String, ControlClientError> {
        self.call_method("BeginPairing", &(link.to_string(),), PAIRING_TIMEOUT)
            .await
    }

    pub async fn local_journal_offer(&self) -> Result<String, ControlClientError> {
        self.call_method("LocalJournalOffer", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn connect_local_journal(
        &self,
        instance_id: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "ConnectLocalJournal",
            &(instance_id.to_string(),),
            CONNECT_LOCAL_TIMEOUT,
        )
        .await
    }

    pub async fn answer_pairing(
        &self,
        attempt_id: &str,
        pairing_id: &str,
        accept: bool,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "AnswerPairing",
            &(attempt_id.to_string(), pairing_id.to_string(), accept),
            DEFAULT_TIMEOUT,
        )
        .await
    }

    pub async fn cancel_pairing(&self, attempt_id: &str) -> Result<String, ControlClientError> {
        self.call_method("CancelPairing", &(attempt_id.to_string(),), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn write_setting(
        &self,
        key: &str,
        value: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "WriteSetting",
            &(key.to_string(), value.to_string()),
            DEFAULT_TIMEOUT,
        )
        .await
    }

    pub async fn open_journal(&self) -> Result<String, ControlClientError> {
        self.call_method("OpenJournal", &(), OPEN_JOURNAL_TIMEOUT)
            .await
    }

    pub async fn notice_history(&self) -> Result<String, ControlClientError> {
        self.call_method("NoticeHistory", &(), Duration::from_secs(40))
            .await
    }
    pub async fn open_journal_at_path(&self, path: &str) -> Result<String, ControlClientError> {
        self.call_method("OpenJournalAtPath", &(path,), OPEN_JOURNAL_TIMEOUT)
            .await
    }

    /// Open the journal, or a page of it, from a press in the app's window. `token` is
    /// what the desktop gave that window to hand its focus on with.
    pub async fn open_journal_in_front(
        &self,
        path: Option<&str>,
        token: &str,
    ) -> Result<String, ControlClientError> {
        let opened = self
            .call_method(
                "OpenJournalInFront",
                &(path.unwrap_or("/"), token),
                OPEN_JOURNAL_TIMEOUT,
            )
            .await;
        // An older app that is still running after an update doesn't know this call.
        match (opened, path) {
            (Err(ControlClientError::UnknownMethod), None) => self.open_journal().await,
            (Err(ControlClientError::UnknownMethod), Some(path)) => {
                self.open_journal_at_path(path).await
            }
            (opened, _) => opened,
        }
    }

    pub async fn open_journal_view(
        &self,
        number: u8,
        token: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method("OpenJournalView", &(number, token), OPEN_JOURNAL_TIMEOUT)
            .await
    }

    pub async fn retry_held_invite(&self) -> Result<String, ControlClientError> {
        self.call_method("RetryHeldInvite", &(), OPEN_JOURNAL_TIMEOUT)
            .await
    }

    pub async fn discard_held_invite(&self) -> Result<String, ControlClientError> {
        self.call_method("DiscardHeldInvite", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn known_vaults(&self) -> Result<String, ControlClientError> {
        self.call_method("KnownVaults", &(), DEFAULT_TIMEOUT).await
    }
    pub async fn refresh_known_sources(&self, detail: bool) -> Result<String, ControlClientError> {
        self.call_method("RefreshKnownSources", &(detail,), DEFAULT_TIMEOUT)
            .await
    }
    pub async fn sources_catalog(&self, locale: &str) -> Result<String, ControlClientError> {
        self.call_method("SourcesCatalog", &(locale,), OPEN_JOURNAL_TIMEOUT)
            .await
    }
    #[cfg(feature = "glow")]
    pub async fn glow(&self, request: &str) -> Result<String, ControlClientError> {
        self.call_method("Glow", &(request,), DEFAULT_TIMEOUT).await
    }
    /// Whether tiles are on and the pinned list, as a tiles document.
    pub async fn tile_pins(&self) -> Result<String, ControlClientError> {
        self.call_method("TilePins", &(), OPEN_JOURNAL_TIMEOUT)
            .await
    }
    /// The stored icon bytes for one pinned tile, or none.
    pub async fn tile_icon(&self, cid: &str) -> Result<Vec<u8>, ControlClientError> {
        self.call_method_reply::<Vec<u8>>("TileIcon", &(cid,), DEFAULT_TIMEOUT)
            .await
    }
    pub async fn unpin_tile(&self, tile_id: &str) -> Result<String, ControlClientError> {
        self.call_method("UnpinTile", &(tile_id,), OPEN_JOURNAL_TIMEOUT)
            .await
    }
    pub async fn open_web_tile(
        &self,
        tile_id: &str,
        manifest_cid: &str,
        title: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "OpenWebTile",
            &(tile_id, manifest_cid, title),
            OPEN_JOURNAL_TIMEOUT,
        )
        .await
    }
    pub async fn obsidian_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ObsidianState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_discovery_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportDiscoveryState", &(), DEFAULT_TIMEOUT)
            .await
    }
    pub async fn import_discovery_action(
        &self,
        action: &str,
        id: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "ImportDiscoveryAction",
            &(action, id),
            Duration::from_secs(24 * 60 * 60),
        )
        .await
    }
    pub async fn takeout_photos_state(&self) -> Result<String, ControlClientError> {
        self.call_method("TakeoutPhotosState", &(), DEFAULT_TIMEOUT)
            .await
    }
    pub async fn takeout_photos_action(
        &self,
        action: &str,
        id: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "TakeoutPhotosAction",
            &(action, id),
            Duration::from_secs(120),
        )
        .await
    }
    pub async fn import_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportState", &(), DEFAULT_TIMEOUT).await
    }

    pub async fn import_files(&self, paths: Vec<String>) -> Result<String, ControlClientError> {
        self.call_method("ImportFiles", &(paths,), Duration::from_secs(24 * 60 * 60))
            .await
    }

    pub async fn import_retry(&self, id: &str) -> Result<String, ControlClientError> {
        self.call_method("ImportRetry", &(id,), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_cancel(&self, id: &str) -> Result<String, ControlClientError> {
        self.call_method("ImportCancel", &(id,), Duration::from_secs(30))
            .await
    }

    pub async fn retry_screen(&self) -> Result<String, ControlClientError> {
        self.call_method("RetryScreen", &(), DEFAULT_TIMEOUT).await
    }

    pub async fn terminal_recheck(&self) -> Result<String, ControlClientError> {
        self.call_method("TerminalRecheck", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn remove_held_segment(
        &self,
        segment_key: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method("RemoveHeldSegment", &(segment_key,), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_begin_remove(&self, id: &str) -> Result<String, ControlClientError> {
        self.call_method("ImportBeginRemove", &(id,), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_cancel_remove(
        &self,
        id: &str,
        token: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method("ImportCancelRemove", &(id, token), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_remove(
        &self,
        id: &str,
        token: &str,
        may_have_saved: bool,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "ImportRemove",
            &(id, token, may_have_saved),
            DEFAULT_TIMEOUT,
        )
        .await
    }

    pub async fn import_dismiss_interrupted(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportDismissInterrupted", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_reconcile(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportReconcile", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn import_reopen_store(&self) -> Result<String, ControlClientError> {
        self.call_method("ImportReopenStore", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_state(&self) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsState", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_turn_on(&self) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsTurnOn", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_turn_off(&self) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsTurnOff", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_choose_folder(
        &self,
        path: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "ScreenshotsChooseFolder",
            &(path.to_string(),),
            DEFAULT_TIMEOUT,
        )
        .await
    }

    pub async fn screenshots_count(&self, span: &str) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsCount", &(span.to_string(),), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_confirm(&self, span: &str) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsConfirm", &(span.to_string(),), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn screenshots_retry(&self) -> Result<String, ControlClientError> {
        self.call_method("ScreenshotsRetry", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn folders_state(&self) -> Result<String, ControlClientError> {
        self.call_method("FoldersState", &(), DEFAULT_TIMEOUT).await
    }

    pub async fn agent_sessions_status(&self) -> Result<String, ControlClientError> {
        self.call_method("AgentSessionsStatus", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn agent_sessions_set(
        &self,
        agent: &str,
        action: &str,
    ) -> Result<String, ControlClientError> {
        self.call_method(
            "AgentSessionsSet",
            &(agent.to_string(), action.to_string()),
            DEFAULT_TIMEOUT,
        )
        .await
    }

    pub async fn folders_check_path(&self, path: &str) -> Result<String, ControlClientError> {
        self.call_method("FoldersCheckPath", &(path.to_string(),), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn folders_action(&self, payload: &str) -> Result<String, ControlClientError> {
        self.call_method("FoldersAction", &(payload.to_string(),), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn obsidian_turn_on(&self, path: &str) -> Result<String, ControlClientError> {
        self.call_method("ObsidianTurnOn", &(path.to_string(),), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn obsidian_turn_off(&self) -> Result<String, ControlClientError> {
        self.call_method("ObsidianTurnOff", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn obsidian_try_again(&self) -> Result<String, ControlClientError> {
        self.call_method("ObsidianTryAgain", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn obsidian_continue(&self) -> Result<String, ControlClientError> {
        self.call_method("ObsidianContinue", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn obsidian_cancel(&self) -> Result<String, ControlClientError> {
        self.call_method("ObsidianCancel", &(), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn pause(&self, duration_seconds: i32) -> Result<String, ControlClientError> {
        self.call_method("Pause", &(duration_seconds,), DEFAULT_TIMEOUT)
            .await
    }

    pub async fn resume(&self) -> Result<String, ControlClientError> {
        self.call_method("Resume", &(), DEFAULT_TIMEOUT).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_message() -> zbus::message::Message {
        zbus::message::Message::method_call("/", "m")
            .unwrap()
            .build(&())
            .unwrap()
    }

    #[test]
    fn owner_verification_matches_current() {
        assert_eq!(verify_owner(Some(":1.42"), ":1.42"), Ok(()));
        assert_eq!(
            verify_owner(Some(":1.43"), ":1.42"),
            Err(ControlClientError::LostOwner)
        );
        assert_eq!(
            verify_owner(None, ":1.42"),
            Err(ControlClientError::NoOwner)
        );
    }

    #[test]
    fn error_classification_maps_known_dbus_errors() {
        let unknown = zbus::Error::MethodError(
            zbus::names::ErrorName::from_static_str("org.freedesktop.DBus.Error.UnknownMethod")
                .unwrap()
                .into(),
            None,
            dummy_message(),
        );
        assert_eq!(
            classify_zbus_error(&unknown),
            ControlClientError::UnknownMethod
        );

        let timeout = zbus::Error::MethodError(
            zbus::names::ErrorName::from_static_str("org.freedesktop.DBus.Error.Timeout")
                .unwrap()
                .into(),
            None,
            dummy_message(),
        );
        assert_eq!(classify_zbus_error(&timeout), ControlClientError::Timeout);

        let no_reply = zbus::Error::MethodError(
            zbus::names::ErrorName::from_static_str("org.freedesktop.DBus.Error.NoReply")
                .unwrap()
                .into(),
            None,
            dummy_message(),
        );
        assert_eq!(classify_zbus_error(&no_reply), ControlClientError::Timeout);

        let no_owner = zbus::Error::MethodError(
            zbus::names::ErrorName::from_static_str("org.freedesktop.DBus.Error.NameHasNoOwner")
                .unwrap()
                .into(),
            None,
            dummy_message(),
        );
        assert_eq!(classify_zbus_error(&no_owner), ControlClientError::NoOwner);

        let service_unknown = zbus::Error::MethodError(
            zbus::names::ErrorName::from_static_str("org.freedesktop.DBus.Error.ServiceUnknown")
                .unwrap()
                .into(),
            None,
            dummy_message(),
        );
        assert_eq!(
            classify_zbus_error(&service_unknown),
            ControlClientError::NoOwner
        );

        let fdo_no_owner = zbus::Error::from(zbus::fdo::Error::NameHasNoOwner("test".to_string()));
        assert_eq!(
            classify_zbus_error(&fdo_no_owner),
            ControlClientError::NoOwner
        );

        let fdo_service_unknown =
            zbus::Error::from(zbus::fdo::Error::ServiceUnknown("test".to_string()));
        assert_eq!(
            classify_zbus_error(&fdo_service_unknown),
            ControlClientError::NoOwner
        );

        let fdo_unknown = zbus::Error::from(zbus::fdo::Error::UnknownMethod("test".to_string()));
        assert_eq!(
            classify_zbus_error(&fdo_unknown),
            ControlClientError::UnknownMethod
        );

        let fdo_timeout = zbus::Error::from(zbus::fdo::Error::Timeout("test".to_string()));
        assert_eq!(
            classify_zbus_error(&fdo_timeout),
            ControlClientError::Timeout
        );
    }

    #[test]
    fn transport_errors_are_classified_and_distinguished_from_service_errors() {
        let io_err = zbus::Error::from(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "broken pipe",
        ));
        let mapped = classify_zbus_error(&io_err);
        assert!(matches!(mapped, ControlClientError::Transport(_)));
        assert!(mapped.is_connection_broken());
        assert!(ControlClientError::Timeout.is_connection_broken());

        let disconnected_method = zbus::Error::MethodError(
            zbus::names::ErrorName::from_static_str("org.freedesktop.DBus.Error.Disconnected")
                .unwrap()
                .into(),
            None,
            dummy_message(),
        );
        assert!(matches!(
            classify_zbus_error(&disconnected_method),
            ControlClientError::Transport(_)
        ));
        assert!(classify_zbus_error(&disconnected_method).is_connection_broken());

        let fdo_disconnected =
            zbus::Error::from(zbus::fdo::Error::Disconnected("gone".to_string()));
        assert!(matches!(
            classify_zbus_error(&fdo_disconnected),
            ControlClientError::Transport(_)
        ));
        assert!(classify_zbus_error(&fdo_disconnected).is_connection_broken());

        let fdo_io = zbus::Error::from(zbus::fdo::Error::IOError("io".to_string()));
        assert!(matches!(
            classify_zbus_error(&fdo_io),
            ControlClientError::Transport(_)
        ));
        assert!(classify_zbus_error(&fdo_io).is_connection_broken());

        let fdo_no_reply = zbus::Error::from(zbus::fdo::Error::NoReply("slow".to_string()));
        assert_eq!(
            classify_zbus_error(&fdo_no_reply),
            ControlClientError::Timeout
        );

        let fdo_timed_out = zbus::Error::from(zbus::fdo::Error::TimedOut("slow".to_string()));
        assert_eq!(
            classify_zbus_error(&fdo_timed_out),
            ControlClientError::Timeout
        );

        assert!(!ControlClientError::NoOwner.is_connection_broken());
        assert!(!ControlClientError::LostOwner.is_connection_broken());
        assert!(!ControlClientError::UnknownMethod.is_connection_broken());
        assert!(!ControlClientError::Call("other".into()).is_connection_broken());
    }

    #[tokio::test]
    async fn bus_pool_coalesces_concurrent_connects_and_reconnects_after_invalidate() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicUsize, Ordering};

        let pool = Arc::new(BusPool::<usize>::new());
        let connects = Arc::new(AtomicUsize::new(0));

        let mut handles = Vec::new();
        for _ in 0..8 {
            let pool = Arc::clone(&pool);
            let connects = Arc::clone(&connects);
            handles.push(tokio::spawn(async move {
                pool.get_or_connect(|| async {
                    tokio::task::yield_now().await;
                    let n = connects.fetch_add(1, Ordering::SeqCst) + 1;
                    Ok(n)
                })
                .await
            }));
        }
        let mut results = Vec::new();
        for h in handles {
            results.push(h.await.unwrap().unwrap());
        }
        assert_eq!(connects.load(Ordering::SeqCst), 1);
        assert!(results.iter().all(|&(gen_id, v)| gen_id == 1 && v == 1));

        // Reuse returns cached handle without connecting again.
        let (reused_gen, reused) = pool
            .get_or_connect(|| async {
                connects.fetch_add(1, Ordering::SeqCst);
                Ok(99)
            })
            .await
            .unwrap();
        assert_eq!((reused_gen, reused), (1, 1));
        assert_eq!(connects.load(Ordering::SeqCst), 1);

        // Generation-matched invalidation forces a fresh connect on the next call.
        pool.invalidate_generation(reused_gen);
        let (gen2, reconnected) = pool
            .get_or_connect(|| async {
                let n = connects.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(n)
            })
            .await
            .unwrap();
        assert_eq!((gen2, reconnected), (2, 2));
        assert_eq!(connects.load(Ordering::SeqCst), 2);

        // Stale failure from generation 1 must NOT evict healthy generation 2.
        pool.invalidate_generation(reused_gen);
        let (still_gen2, still_conn2) = pool
            .get_or_connect(|| async {
                let n = connects.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(n)
            })
            .await
            .unwrap();
        assert_eq!((still_gen2, still_conn2), (2, 2));
        assert_eq!(connects.load(Ordering::SeqCst), 2);

        // Unconditional invalidate clears generation 2.
        pool.invalidate();
        let (gen3, conn3) = pool
            .get_or_connect(|| async {
                let n = connects.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(n)
            })
            .await
            .unwrap();
        assert_eq!((gen3, conn3), (3, 3));
        assert_eq!(connects.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn with_verified_owner_checks_entry_and_exit_only_and_rejects_mid_batch_swap() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // Steady owner across a multi-step batch: exactly 2 get_owner checks.
        let lookups = AtomicUsize::new(0);
        let (owner, sum) = run_with_verified_owner(
            None,
            || {
                lookups.fetch_add(1, Ordering::SeqCst);
                async { Ok(":1.42".to_string()) }
            },
            |pinned_owner| async move {
                assert_eq!(pinned_owner, ":1.42");
                Ok(1 + 2 + 3)
            },
        )
        .await
        .unwrap();
        assert_eq!(owner, ":1.42");
        assert_eq!(sum, 6);
        assert_eq!(lookups.load(Ordering::SeqCst), 2);

        // Mid-batch owner swap rejects the entire result with LostOwner.
        let swap_lookups = AtomicUsize::new(0);
        let swapped = run_with_verified_owner(
            None,
            || {
                let n = swap_lookups.fetch_add(1, Ordering::SeqCst);
                async move {
                    if n == 0 {
                        Ok(":1.42".to_string())
                    } else {
                        Ok(":1.99".to_string())
                    }
                }
            },
            |_pinned| async { Ok("stale-snapshot") },
        )
        .await;
        assert_eq!(swapped, Err(ControlClientError::LostOwner));
        assert_eq!(swap_lookups.load(Ordering::SeqCst), 2);

        // Exit lookup failure rejects the batch and preserves exact error kind (NoOwner, Timeout, Transport).
        for expected in [
            ControlClientError::NoOwner,
            ControlClientError::Timeout,
            ControlClientError::Transport("broken pipe".into()),
        ] {
            let err_lookups = AtomicUsize::new(0);
            let expected_clone = expected.clone();
            let exit_err = run_with_verified_owner(
                None,
                || {
                    let n = err_lookups.fetch_add(1, Ordering::SeqCst);
                    let err = expected_clone.clone();
                    async move {
                        if n == 0 {
                            Ok(":1.42".to_string())
                        } else {
                            Err(err)
                        }
                    }
                },
                |_pinned| async { Ok("stale-snapshot") },
            )
            .await;
            assert_eq!(exit_err, Err(expected));
            assert_eq!(err_lookups.load(Ordering::SeqCst), 2);
        }
    }
}
