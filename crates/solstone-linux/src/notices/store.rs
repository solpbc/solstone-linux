// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Atomic on-disk persistence for [`NoticeBook`] under the resolved state
//! directory, storing only a SHA-256 pairing scope hash and bounded metadata.

use std::fmt::Write as _;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use solstone_notice_presentation::book::NoticeBook;

use crate::private_file::{
    PrivateFileError, atomic_write_bytes, ensure_private_directory, open_regular_readonly,
};

pub(crate) const BOOK_FILENAME: &str = "notices-book.json";
const MAX_BOOK_BYTES: usize = 256 * 1024;

/// SHA-256 lowercase hex digest of the pairing token so raw pairing tokens are
/// never persisted into the notice book file.
pub(crate) fn scope_key(pairing_token: &str) -> String {
    if pairing_token.is_empty() {
        return String::new();
    }
    let digest = Sha256::digest(pairing_token.as_bytes());
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

pub(crate) fn book_path(state_dir: &Path) -> PathBuf {
    state_dir.join(BOOK_FILENAME)
}

/// Load the persisted notice book on a blocking thread.
///
/// Clears any persisted `outstanding` handles via `reconcile_active_os_ids(&[])`
/// so numeric D-Bus notification IDs from a previous process are never reused
/// or closed against another application's banner, while keeping `settled`,
/// `revision`, `seen_read`, `generation`, and `feed_revision` intact.
///
/// Returns `(book, needs_save)`.
pub(crate) fn load_blocking(state_dir: &Path) -> (NoticeBook, bool) {
    let path = book_path(state_dir);
    let mut file = match open_regular_readonly(&path) {
        Ok(file) => file,
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::NotFound,
            ..
        }) => {
            return (NoticeBook::new(), false);
        }
        Err(PrivateFileError::Io {
            kind: io::ErrorKind::PermissionDenied,
            ..
        }) => {
            tracing::warn!("notice book is unreadable due to permissions; starting in memory");
            return (NoticeBook::new(), false);
        }
        Err(error) => {
            tracing::warn!(%error, "could not open notice book; starting fresh");
            return (NoticeBook::new(), true);
        }
    };
    let mut bytes = Vec::new();
    if let Err(error) = file
        .by_ref()
        .take((MAX_BOOK_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
    {
        tracing::warn!(%error, "could not read notice book; starting fresh");
        return (NoticeBook::new(), true);
    }
    if bytes.len() > MAX_BOOK_BYTES {
        tracing::warn!("notice book exceeded size bound; resetting");
        return (NoticeBook::new(), true);
    }
    match NoticeBook::from_json_bytes(&bytes) {
        Ok(mut book) => {
            let dirty = book.reconcile_active_os_ids(&[]);
            (book, dirty)
        }
        Err(error) => {
            tracing::warn!(%error, "invalid notice book on disk; resetting");
            (NoticeBook::new(), true)
        }
    }
}

/// Atomically persist the notice book under `state_dir`. Must be called only
/// off Tokio worker threads (`spawn_blocking`) and only when `dirty == true`.
pub(crate) fn save_blocking(state_dir: &Path, book: &NoticeBook) -> Result<(), String> {
    let bytes = book.to_json_bytes().map_err(|error| error.to_string())?;
    ensure_private_directory(state_dir).map_err(|error| error.to_string())?;
    atomic_write_bytes(&book_path(state_dir), &bytes).map_err(|error| error.to_string())
}

/// Best-effort removal of the persisted notice book on pairing reset.
pub(crate) fn forget(state_dir: &Path) {
    if let Err(error) = std::fs::remove_file(book_path(state_dir))
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(%error, "could not remove notice book");
    }
}
