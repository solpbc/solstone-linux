// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Only an inventory that could have seen a name can establish its absence.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Arrival {
    pub already_there: Option<bool>,
    pub at_ms: i64,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Inventory {
    through: Option<i64>,
    // Tracked names already live in the folder ledger. Keep only the exceptions.
    skipped: BTreeSet<String>,
    settling: BTreeMap<String, Arrival>,
    outside: BTreeSet<String>,
}

impl Inventory {
    #[must_use]
    pub fn sight(&self, path: &str, modified: i64, now: i64, known: bool) -> Arrival {
        if let Some(first) = self.settling.get(path) {
            return *first;
        }
        let skipped = known
            || self.skipped.contains(path)
            || path
                .match_indices('/')
                .any(|(i, _)| self.outside.contains(&path[..i]));
        let already_there = if skipped {
            Some(true)
        } else {
            self.through.map(|_| false)
        };
        let at_ms =
            if already_there == Some(false) && self.through.is_some_and(|last| modified < last) {
                now
            } else {
                modified.min(now)
            };
        Arrival {
            already_there,
            at_ms,
        }
    }

    pub fn defer(&mut self, path: &str, sight: Arrival) {
        self.settling.insert(path.to_owned(), sight);
    }

    /// Once a file settles, any later exclusion must count as a skip.
    pub fn settled(&mut self, path: &str) {
        self.settling.remove(path);
    }

    /// Reconsidering a file because the rules changed does not make it new.
    pub fn skipped(&mut self, path: &str) {
        self.settled(path);
        self.skipped.insert(path.to_owned());
    }

    /// Partial walks can prove presence but never absence.
    pub fn finish(
        &mut self,
        now: i64,
        complete: bool,
        outside: &BTreeSet<String>,
        seen: &BTreeSet<String>,
        tracked: impl Fn(&str) -> bool,
    ) {
        if complete {
            self.through = Some(now);
            self.outside.clone_from(outside);
            self.skipped.clear();
        } else {
            self.outside.extend(outside.iter().cloned());
        }
        self.settling
            .retain(|path, _| (!complete || seen.contains(path)) && !tracked(path));
        for path in seen {
            if !tracked(path) && !self.settling.contains_key(path) {
                self.skipped.insert(path.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incomplete_walks_only_prove_presence() {
        let mut inventory = Inventory::default();
        let outside = BTreeSet::from(["cloud".to_owned()]);
        let seen = BTreeSet::from(["held".to_owned()]);
        inventory.finish(100, false, &outside, &seen, |_| false);
        assert_eq!(
            inventory.sight("unknown", 5, 200, false).already_there,
            None
        );
        assert_eq!(
            inventory.sight("held", 5, 200, false).already_there,
            Some(true)
        );
        inventory.finish(200, true, &outside, &seen, |_| false);
        assert_eq!(
            inventory.sight("cloud/x", 5, 300, false).already_there,
            Some(true)
        );
        assert_eq!(inventory.sight("clouds/x", 5, 300, false).at_ms, 300);
        assert_eq!(inventory.sight("new", 200, 300, false).at_ms, 200);
    }
}
