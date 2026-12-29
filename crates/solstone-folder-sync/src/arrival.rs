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
    /// Timestamp (ms) of the last completed walk reflected in this inventory.
    #[must_use]
    pub fn through(&self) -> Option<i64> {
        self.through
    }

    /// True when two inventories agree on every field other than the exact
    /// timestamp carried in `through` (still distinguishing `None` vs `Some`).
    #[must_use]
    pub fn same_membership(&self, other: &Self) -> bool {
        let Self {
            through,
            skipped,
            settling,
            outside,
        } = self;
        let Self {
            through: other_through,
            skipped: other_skipped,
            settling: other_settling,
            outside: other_outside,
        } = other;
        through.is_some() == other_through.is_some()
            && skipped == other_skipped
            && settling == other_settling
            && outside == other_outside
    }

    #[must_use]
    pub fn sight(&self, path: &str, modified: i64, now: i64, known: bool) -> Arrival {
        self.sight_with(path, modified, now, known, false)
    }

    /// ASCII case-insensitive twin of [`Self::sight`] for case-insensitive
    /// filesystems (Windows NTFS, macOS/iOS APFS).
    #[must_use]
    pub fn sight_ci(&self, path: &str, modified: i64, now: i64, known: bool) -> Arrival {
        self.sight_with(path, modified, now, known, true)
    }

    fn sight_with(
        &self,
        path: &str,
        modified: i64,
        now: i64,
        known: bool,
        case_insensitive: bool,
    ) -> Arrival {
        if let Some(first) = self.settling.get(path) {
            return *first;
        }
        let in_outside = if case_insensitive {
            path.match_indices('/').any(|(i, _)| {
                let ancestor = &path[..i];
                self.outside
                    .iter()
                    .any(|p| p.eq_ignore_ascii_case(ancestor))
            })
        } else {
            path.match_indices('/')
                .any(|(i, _)| self.outside.contains(&path[..i]))
        };
        let skipped = known || self.skipped.contains(path) || in_outside;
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

    /// Mark one previously outside prefix as covered after [`Self::finish`] has
    /// recorded any skipped or settling files seen inside it.
    pub fn cover_prefix(&mut self, prefix: &str) {
        self.outside.remove(prefix);
    }

    /// ASCII case-insensitive twin of [`Self::cover_prefix`].
    pub fn cover_prefix_ci(&mut self, prefix: &str) {
        self.outside.retain(|p| !p.eq_ignore_ascii_case(prefix));
    }

    #[must_use]
    pub fn has_outside(&self, prefix: &str) -> bool {
        self.outside.contains(prefix)
    }

    #[must_use]
    pub fn has_outside_ci(&self, prefix: &str) -> bool {
        self.outside.iter().any(|p| p.eq_ignore_ascii_case(prefix))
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

    #[test]
    fn cover_prefix_and_case_insensitive_outside_work_across_incomplete_walks() {
        let mut inventory = Inventory::default();
        let outside = BTreeSet::from(["locked".to_owned(), "Node_Modules".to_owned()]);
        inventory.finish(100, true, &outside, &BTreeSet::new(), |_| false);
        assert_eq!(
            inventory.sight_ci("node_modules/a.js", 5, 200, false),
            Arrival {
                already_there: Some(true),
                at_ms: 5,
            }
        );
        // Incomplete walk keeps locked outside, while covering Node_Modules clears only it.
        let kept = BTreeSet::from(["locked".to_owned()]);
        inventory.finish(200, false, &kept, &BTreeSet::new(), |_| false);
        inventory.cover_prefix_ci("node_modules");
        assert!(!inventory.has_outside_ci("Node_Modules"));
        assert!(inventory.has_outside("locked"));
        assert_eq!(
            inventory.sight_ci("node_modules/new.js", 5, 300, false),
            Arrival {
                already_there: Some(false),
                at_ms: 300,
            }
        );
    }
}
