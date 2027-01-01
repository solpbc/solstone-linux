// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The kept note of which journal has accepted something from this computer, so
//! a newly connected journal isn't told that everything is already in it.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

const FILE: &str = "first_delivery.json";

#[derive(Serialize, Deserialize)]
struct Record {
    journal: String,
}

#[derive(Default)]
struct State {
    /// The journal of the installed pairing.
    current: Option<String>,
    /// The journal last known to have accepted something.
    delivered: Option<String>,
    path: Option<PathBuf>,
}

#[derive(Default)]
pub(crate) struct DeliveryRecord {
    state: Mutex<State>,
}

impl DeliveryRecord {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keep the record under `state_dir`, restoring an earlier run's. A record
    /// that can't be read confirms nothing.
    pub(crate) fn keep_in(&self, state_dir: &Path) {
        let path = state_dir.join(FILE);
        let restored = fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Record>(&bytes).ok())
            .map(|record| record.journal);
        let mut state = self.state();
        state.delivered = restored;
        state.path = Some(path);
    }

    pub(crate) fn connected_to(&self, journal: &str) {
        self.state().current = Some(journal.to_owned());
    }

    /// Note that `journal` accepted something from this computer.
    pub(crate) fn note(&self, journal: &str) {
        if journal.is_empty() {
            return;
        }
        let mut state = self.state();
        if state.delivered.as_deref() == Some(journal) {
            return;
        }
        state.delivered = Some(journal.to_owned());
        let Some(path) = state.path.clone() else {
            return;
        };
        let record = Record {
            journal: journal.to_owned(),
        };
        let written = serde_json::to_vec(&record)
            .map_err(std::io::Error::other)
            .and_then(|bytes| {
                if let Some(parent) = path.parent() {
                    fs::create_dir_all(parent)?;
                }
                crate::private_file::atomic_write_bytes(&path, &bytes)
                    .map_err(std::io::Error::other)
            });
        if let Err(error) = written {
            tracing::warn!(%error, "delivery record not kept");
        }
    }

    /// The installed journal has accepted a recorded memory from this computer,
    /// or `imported` names it as having accepted an imported item.
    pub(crate) fn confirmed(&self, imported: Option<&str>) -> bool {
        let state = self.state();
        state.current.as_deref().is_some_and(|journal| {
            !journal.is_empty()
                && (state.delivered.as_deref() == Some(journal) || imported == Some(journal))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivery_confirms_only_the_journal_that_took_it() {
        let record = DeliveryRecord::default();
        assert!(!record.confirmed(None));
        record.connected_to("one");
        assert!(!record.confirmed(None));
        record.note("one");
        assert!(record.confirmed(None));

        record.connected_to("two");
        assert!(!record.confirmed(None));
        assert!(!record.confirmed(Some("one")));
        assert!(record.confirmed(Some("two")));
    }

    #[test]
    fn the_record_survives_a_restart_and_a_damaged_one_confirms_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let record = DeliveryRecord::default();
        record.keep_in(dir.path());
        record.note("one");

        let restarted = DeliveryRecord::default();
        restarted.keep_in(dir.path());
        restarted.connected_to("one");
        assert!(restarted.confirmed(None));

        fs::write(dir.path().join(FILE), b"not json").unwrap();
        let damaged = DeliveryRecord::default();
        damaged.keep_in(dir.path());
        damaged.connected_to("one");
        assert!(!damaged.confirmed(None));
    }
}
