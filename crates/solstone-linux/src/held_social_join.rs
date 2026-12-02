// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Durable on-device custody for a shared-space invite whose journal cannot
//! open it yet.
//!
//! Stored privately (`0600`) in the user's state directory with no time expiry.
//! Kept separate from opaque `/app/open/...` journal links so normal link opens
//! never overwrite or clear a held invite. Never log the space reference.

use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::journal_link::{social_join_path, valid_social_join_path, valid_space_ref};
use crate::private_file::{atomic_write_bytes, open_regular_readonly};

pub const FILENAME: &str = "held-social-join";
const MAX_FILE_BYTES: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum HeldSocialJoinState {
    NeedsUpdate,
    NotReady,
    Unreachable,
}

impl HeldSocialJoinState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NeedsUpdate => "needs-update",
            Self::NotReady => "not-ready",
            Self::Unreachable => "unreachable",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct HeldSocialJoin {
    space_ref: String,
    pub state: Option<HeldSocialJoinState>,
}

impl fmt::Debug for HeldSocialJoin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HeldSocialJoin")
            .field("state", &self.state)
            .field("space_ref", &"<redacted>")
            .finish()
    }
}

impl HeldSocialJoin {
    pub fn join_path(&self) -> Option<String> {
        social_join_path(&self.space_ref).filter(|path| valid_social_join_path(path))
    }

    pub(crate) fn space_ref(&self) -> &str {
        &self.space_ref
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DiskRecord {
    space: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    state: Option<HeldSocialJoinState>,
}

pub fn path_in(state_dir: &Path) -> PathBuf {
    state_dir.join(FILENAME)
}

pub fn default_state_dir() -> PathBuf {
    crate::config::resolve_config_paths(&Default::default()).state_dir()
}

fn validate_space_ref_for_storage(space_ref: &str) -> bool {
    valid_space_ref(space_ref)
        && social_join_path(space_ref).is_some_and(|path| valid_social_join_path(&path))
}

/// Durably saves a validated shared-space reference with `0600` permissions.
pub fn store(
    state_dir: &Path,
    space_ref: &str,
    state: Option<HeldSocialJoinState>,
) -> io::Result<()> {
    if !validate_space_ref_for_storage(space_ref) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid social join",
        ));
    }
    fs::create_dir_all(state_dir)?;
    let bytes = serde_json::to_vec(&DiskRecord {
        space: space_ref.to_owned(),
        state,
    })
    .map_err(|_| io::Error::other("could not encode held social join"))?;
    atomic_write_bytes(&path_in(state_dir), &bytes)
        .map_err(|error| io::Error::other(error.to_string()))
}

/// Stores `space_ref`, preserving any existing held state if the exact same
/// invite is already persisted on disk.
pub fn store_preserving_same(state_dir: &Path, space_ref: &str) -> io::Result<()> {
    let prior_state = load(state_dir)
        .filter(|existing| existing.space_ref() == space_ref)
        .and_then(|existing| existing.state);
    store(state_dir, space_ref, prior_state)
}

/// Loads and strictly validates any held social invite from `state_dir`.
/// Never expires based on file age.
pub fn load(state_dir: &Path) -> Option<HeldSocialJoin> {
    let file = open_regular_readonly(&path_in(state_dir)).ok()?;
    let mut bytes = Vec::new();
    file.take((MAX_FILE_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_FILE_BYTES {
        return None;
    }
    let record: DiskRecord = serde_json::from_slice(&bytes).ok()?;
    if !validate_space_ref_for_storage(&record.space) {
        return None;
    }
    Some(HeldSocialJoin {
        space_ref: record.space,
        state: record.state,
    })
}

/// Removes any held social invite from `state_dir`. Absent is already clear.
pub fn clear(state_dir: &Path) -> io::Result<()> {
    match fs::remove_file(path_in(state_dir)) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::time::{Duration, SystemTime};

    const SAMPLE_SPACE: &str =
        "at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c";
    const SECOND_SPACE: &str =
        "at:space/did:web:journal.example.com%3A8443/app.solstone.memory.shared/3lbtb5mvqxk2d";

    #[test]
    fn store_is_private_0600_round_trips_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        let state_dir = dir.path().join("state");
        assert_eq!(load(&state_dir), None);

        store(
            &state_dir,
            SAMPLE_SPACE,
            Some(HeldSocialJoinState::NeedsUpdate),
        )
        .unwrap();
        let path = path_in(&state_dir);
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let loaded = load(&state_dir).unwrap();
        assert_eq!(loaded.space_ref(), SAMPLE_SPACE);
        assert_eq!(loaded.state, Some(HeldSocialJoinState::NeedsUpdate));
        let join_path = loaded.join_path().unwrap();
        assert!(valid_social_join_path(&join_path));
        assert_eq!(
            crate::journal_link::social_join_space_ref(&join_path).as_deref(),
            Some(SAMPLE_SPACE)
        );

        clear(&state_dir).unwrap();
        assert_eq!(load(&state_dir), None);
        assert!(!path.exists());
        // Clearing when already absent succeeds.
        clear(&state_dir).unwrap();
    }

    #[test]
    fn held_invite_does_not_expire_when_old() {
        let dir = tempfile::tempdir().unwrap();
        let state_dir = dir.path().join("state");
        store(
            &state_dir,
            SAMPLE_SPACE,
            Some(HeldSocialJoinState::NotReady),
        )
        .unwrap();
        let path = path_in(&state_dir);
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        let ancient = SystemTime::UNIX_EPOCH + Duration::from_secs(60);
        file.set_modified(ancient).unwrap();
        drop(file);

        let loaded = load(&state_dir).unwrap();
        assert_eq!(loaded.space_ref(), SAMPLE_SPACE);
        assert_eq!(loaded.state, Some(HeldSocialJoinState::NotReady));
    }

    #[test]
    fn store_preserving_same_keeps_prior_state_and_resets_for_new_invite() {
        let dir = tempfile::tempdir().unwrap();
        let state_dir = dir.path().join("state");
        store(
            &state_dir,
            SAMPLE_SPACE,
            Some(HeldSocialJoinState::NeedsUpdate),
        )
        .unwrap();

        store_preserving_same(&state_dir, SAMPLE_SPACE).unwrap();
        assert_eq!(
            load(&state_dir).unwrap().state,
            Some(HeldSocialJoinState::NeedsUpdate)
        );

        store_preserving_same(&state_dir, SECOND_SPACE).unwrap();
        let replaced = load(&state_dir).unwrap();
        assert_eq!(replaced.space_ref(), SECOND_SPACE);
        assert_eq!(replaced.state, None);
    }

    #[test]
    fn strict_validation_rejects_invalid_corrupt_oversized_and_non_regular_files() {
        let dir = tempfile::tempdir().unwrap();
        let state_dir = dir.path().join("state");
        fs::create_dir_all(&state_dir).unwrap();
        let path = path_in(&state_dir);

        // Invalid space_ref rejected on store without leaking it in error.
        let bad = "at:space/did:plc:bad/app.solstone.memory.shared/..";
        let err = store(&state_dir, bad, None).unwrap_err();
        assert!(!err.to_string().contains(bad));
        assert!(!path.exists());

        // Malformed JSON / invalid space_ref / unknown state / unknown fields rejected on load.
        for payload in [
            b"not-json".as_slice(),
            br#"{"space":"at:space/did:plc:short/app.solstone.memory.shared/abc"}"#.as_slice(),
            br#"{"space":"/app/open/opaque"}"#.as_slice(),
            br#"{"space":"at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c","state":"unknown"}"#.as_slice(),
            br#"{"space":"at:space/did:plc:abcdefghijklmnopqrstuvwx/app.solstone.memory.shared/3lbtb5mvqxk2c","extra":true}"#.as_slice(),
        ] {
            fs::write(&path, payload).unwrap();
            assert_eq!(load(&state_dir), None);
        }

        // Oversized file rejected.
        let oversized = format!(
            r#"{{"space":"{SAMPLE_SPACE}"}}{}"#,
            " ".repeat(MAX_FILE_BYTES + 16)
        );
        fs::write(&path, oversized.as_bytes()).unwrap();
        assert_eq!(load(&state_dir), None);

        // Symlink rejected without following.
        let target = dir.path().join("outside");
        fs::write(&target, format!(r#"{{"space":"{SAMPLE_SPACE}"}}"#)).unwrap();
        fs::remove_file(&path).unwrap();
        symlink(&target, &path).unwrap();
        assert_eq!(load(&state_dir), None);
        fs::remove_file(&path).unwrap();

        // Directory rejected.
        fs::create_dir(&path).unwrap();
        assert_eq!(load(&state_dir), None);
    }

    #[test]
    fn debug_output_never_contains_space_ref() {
        let held = HeldSocialJoin {
            space_ref: SAMPLE_SPACE.to_owned(),
            state: Some(HeldSocialJoinState::NeedsUpdate),
        };
        let debug = format!("{held:?}");
        assert!(!debug.contains(SAMPLE_SPACE));
        assert!(!debug.contains("abcdefghijklmnopqrstuvwx"));
        assert!(!debug.contains("3lbtb5mvqxk2c"));
    }
}
