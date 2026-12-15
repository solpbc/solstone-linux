// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use solstone_linux::dbus_client::{ControlClient, ControlClientError, SessionBusPool};
use std::sync::OnceLock;

fn pool() -> &'static SessionBusPool {
    static POOL: OnceLock<SessionBusPool> = OnceLock::new();
    POOL.get_or_init(SessionBusPool::new)
}

pub(crate) async fn session_client() -> Result<ControlClient, ControlClientError> {
    pool().client().await
}

pub(crate) fn note_error(client: &ControlClient, err: &ControlClientError) {
    if err.is_connection_broken() {
        pool().invalidate_client(client);
    }
}

pub(crate) fn note_result<T>(
    client: &ControlClient,
    result: Result<T, ControlClientError>,
) -> Result<T, ControlClientError> {
    if let Err(ref err) = result {
        note_error(client, err);
    }
    result
}

pub(crate) async fn run_with_client<T, F, Fut>(f: F) -> Result<T, ControlClientError>
where
    F: FnOnce(ControlClient) -> Fut,
    Fut: std::future::Future<Output = Result<T, ControlClientError>>,
{
    let client = session_client().await?;
    let generation = client.pool_generation();
    let result = f(client).await;
    if let Err(ref err) = result
        && err.is_connection_broken()
        && let Some(gen_id) = generation
    {
        pool().invalidate_generation(gen_id);
    }
    result
}
