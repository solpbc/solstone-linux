// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Home's pane about the journal: the invitation before there is one, what
//! waits for it, and what's still to go in once the first one connects.
//!
//! It never says the memories are in the journal. A memory can also leave the
//! queue by being refused or removed, so at zero it only says it's connected.

use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use solstone_i18n::text;
use solstone_linux::shell_model::ImportPillMark;
use solstone_linux::window_control::MarkRenderDocument;

use super::{WaitingSourceTarget, note_label, visible_waiting_rows, waiting_row};
use crate::welcome::{self, Waiting};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stage {
    Invite,
    /// `None` while something waits that can't be counted yet.
    Waiting(Option<i64>),
    Connecting,
    /// Nothing is moving right now. The number is what's still waiting.
    Connected(i64),
    /// `None` while the count can't be read.
    Filling(Option<i64>),
}

/// What waited for the first journal, while it goes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FirstFill {
    /// The most that has been waiting since the journal connected.
    pub(super) most: i64,
    /// The queue has emptied once, so the next new memory is an ordinary one.
    pub(super) emptied: bool,
}

/// The pane before there's a journal. `gathered` is something kept here. When it
/// can't be counted, status has more to say about it.
pub(super) fn before_a_journal(waiting: &Waiting, gathered: bool) -> Option<Stage> {
    match waiting {
        Waiting::Count(count) if *count > 0 => Some(Stage::Waiting(Some(*count))),
        Waiting::Uncounted | Waiting::ImportsOnly(_) => Some(Stage::Waiting(None)),
        // What's still being taken in is on its way to the count.
        Waiting::Count(_) => Some(Stage::Invite),
        Waiting::Unknown => (!gathered).then_some(Stage::Invite),
    }
}

/// The pane once the first journal is confirmed, or `None` when the count can't be
/// read or something stops the memories going in, and status says what.
pub(super) fn with_first_journal(
    health: &str,
    queue: Option<i64>,
    imports: ImportPillMark,
) -> Option<Stage> {
    match (health, queue) {
        ("connecting" | "listener-ready" | "not-reported", _) => Some(Stage::Connecting),
        ("syncing", left) => Some(Stage::Filling(left.map(|left| left.max(0)))),
        ("waiting", Some(left)) if left > 0 => Some(Stage::Connected(left)),
        ("connected", Some(left)) if left > 0 || imports == ImportPillMark::Good => {
            Some(Stage::Connected(left.max(0)))
        }
        _ => None,
    }
}

impl FirstFill {
    /// The next step for what the journal says now, or `None` once it's over. An import
    /// to review isn't in the queue, so it doesn't hold this open.
    pub(super) fn advanced(self, health: &str, queue: Option<i64>) -> Option<Self> {
        match with_first_journal(health, queue, ImportPillMark::Good) {
            Some(Stage::Connecting) => Some(self),
            Some(Stage::Connected(0)) => Some(Self {
                emptied: true,
                ..self
            }),
            _ if self.emptied => None,
            _ => Some(Self {
                most: self.most.max(queue.unwrap_or(0)),
                ..self
            }),
        }
    }
}

#[derive(PartialEq)]
struct Painted {
    stage: Stage,
    most: i64,
    rows: Vec<WaitingSourceTarget>,
    mark: Option<MarkRenderDocument>,
}

pub(super) struct JournalPane {
    pub(super) root: gtk::ScrolledWindow,
    mark: gtk::Box,
    heading: gtk::Label,
    sources: gtk::Box,
    line: gtk::Label,
    progress: gtk::ProgressBar,
    pub(super) choices: welcome::HomeActions,
    pub(super) open: gtk::Button,
    painted: RefCell<Option<Painted>>,
}

impl JournalPane {
    pub(super) fn new() -> Rc<Self> {
        let root = gtk::ScrolledWindow::new();
        root.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        root.set_propagate_natural_width(false);
        root.set_vexpand(true);
        root.set_hexpand(true);
        root.set_visible(false);

        let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
        body.set_hexpand(true);
        let title = gtk::Label::new(Some(text!("linux.window.yourjournal")));
        title.add_css_class("sol-display");
        title.add_css_class("sol-pane-title");
        title.add_css_class("sol-ink");
        title.set_halign(gtk::Align::Start);
        let mark = gtk::Box::new(gtk::Orientation::Vertical, 0);
        mark.set_halign(gtk::Align::Start);
        let heading = gtk::Label::new(None);
        heading.add_css_class("sol-ink");
        heading.add_css_class("sol-display");
        heading.add_css_class("sol-lead");
        heading.set_halign(gtk::Align::Start);
        heading.set_xalign(0.0);
        crate::format::wrap_label(&heading);
        let sources = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let progress = gtk::ProgressBar::new();
        progress.add_css_class("sol-import-progress");
        let line = note_label(None);
        line.set_max_width_chars(32);
        let choices = gtk::Box::new(gtk::Orientation::Vertical, 8);
        choices.set_halign(gtk::Align::Start);
        for (caption, destination, primary) in [
            (
                text!("linux.welcome.create"),
                welcome::Destination::Create,
                true,
            ),
            (
                text!("linux.welcome.existing"),
                welcome::Destination::Connect,
                false,
            ),
        ] {
            let button = welcome::action_styled(caption, destination, primary);
            button.set_halign(gtk::Align::Start);
            choices.append(&button);
        }
        let choices = welcome::HomeActions::new(choices);
        let open = gtk::Button::with_label(text!("linux.copy.openyourjournal"));
        open.set_height_request(44);
        open.add_css_class("sol-action");
        open.add_css_class("sol-primary");
        open.set_halign(gtk::Align::Start);

        body.append(&title);
        body.append(&mark);
        body.append(&heading);
        body.append(&sources);
        body.append(&progress);
        body.append(&line);
        body.append(&choices.root);
        body.append(&open);
        root.set_child(Some(&body));
        Rc::new(Self {
            root,
            mark,
            heading,
            sources,
            line,
            progress,
            choices,
            open,
            painted: RefCell::new(None),
        })
    }

    pub(super) fn paint(
        &self,
        stage: Stage,
        most: i64,
        waiting_sources: &[String],
        mark: Option<&MarkRenderDocument>,
    ) {
        let before = matches!(stage, Stage::Invite | Stage::Waiting(_));
        let next = Painted {
            stage,
            most,
            rows: if matches!(stage, Stage::Waiting(_)) {
                visible_waiting_rows(waiting_sources)
            } else {
                Vec::new()
            },
            mark: mark.filter(|_| !before).cloned(),
        };
        let mut painted = self.painted.borrow_mut();
        if painted.as_ref() == Some(&next) {
            return;
        }

        self.heading.set_text(&heading(stage));
        if painted.as_ref().is_none_or(|last| last.mark != next.mark) {
            while let Some(child) = self.mark.first_child() {
                self.mark.remove(&child);
            }
            self.mark.append(&match next.mark.clone() {
                Some(mark) => crate::mark_card::create_mark_card_widget(mark),
                // The stand-in, until the journal's own mark is known.
                None => crate::mark_card::create_empty_mark_widget(false),
            });
        }
        if painted.as_ref().is_none_or(|last| last.rows != next.rows) {
            while let Some(child) = self.sources.first_child() {
                self.sources.remove(&child);
            }
            for target in &next.rows {
                self.sources.append(&waiting_row(*target));
            }
        }
        self.sources.set_visible(!next.rows.is_empty());

        let left = match stage {
            Stage::Connected(left) if left > 0 => Some(left),
            Stage::Filling(left) => left,
            _ => None,
        };
        self.progress.set_visible(left.is_some());
        if let Some(left) = left {
            let most = most.max(left).max(1);
            self.progress
                .set_fraction((most - left) as f64 / most as f64);
        }
        let line = match stage {
            Stage::Invite => Some(text!("linux.local.homeinvite").to_owned()),
            Stage::Waiting(_) => Some(text!("linux.local.homewaitingline").to_owned()),
            _ => left
                .filter(|left| *left > 0)
                .map(|left| counted("linux.local.homeleft", left)),
        };
        self.line.set_visible(line.is_some());
        self.line.set_text(line.as_deref().unwrap_or_default());
        self.choices.root.set_visible(before);
        self.open.set_visible(!before && stage != Stage::Connecting);
        *painted = Some(next);
    }
}

fn counted(id: &str, count: i64) -> String {
    solstone_i18n::cardinal(
        id,
        count,
        &[(
            "formatted",
            solstone_i18n::Value::String(&crate::format::format_integer(count)),
        )],
    )
}

fn heading(stage: Stage) -> String {
    match stage {
        Stage::Invite => text!("linux.local.home").to_owned(),
        Stage::Waiting(Some(count)) => counted("linux.local.homewaiting", count),
        Stage::Waiting(None) => text!("linux.welcome.some").to_owned(),
        Stage::Connecting => text!("linux.copy.connecting").to_owned(),
        Stage::Connected(_) => text!("linux.local.homeconnected").to_owned(),
        Stage::Filling(_) => text!("linux.local.homefilling").to_owned(),
    }
}

/// The same case in one row above the tiles, where a narrow window has no pane.
pub(super) struct JournalWaitingRow {
    pub(super) root: gtk::Box,
    label: gtk::Label,
    pub(super) action: welcome::HomeActions,
}

impl JournalWaitingRow {
    pub(super) fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("sol-journal-waiting");
        root.set_visible(false);
        let label = gtk::Label::new(None);
        label.add_css_class("sol-ink");
        label.add_css_class("sol-import-name");
        label.set_halign(gtk::Align::Start);
        label.set_xalign(0.0);
        crate::format::wrap_label(&label);
        let create = welcome::action_styled(
            text!("linux.welcome.create"),
            welcome::Destination::Create,
            true,
        );
        let start = gtk::Box::new(gtk::Orientation::Vertical, 0);
        start.set_halign(gtk::Align::Start);
        start.append(&create);
        let action = welcome::HomeActions::new(start);
        root.append(&label);
        root.append(&action.root);
        Self {
            root,
            label,
            action,
        }
    }

    pub(super) fn paint(&self, stage: Option<Stage>) {
        if let Some(stage @ Stage::Waiting(_)) = stage {
            self.label.set_text(&heading(stage));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CALM: ImportPillMark = ImportPillMark::Good;

    #[test]
    fn invites_then_counts_and_leaves_the_rest_to_status() {
        assert_eq!(
            before_a_journal(&Waiting::Count(0), false),
            Some(Stage::Invite)
        );
        assert_eq!(
            before_a_journal(&Waiting::Count(0), true),
            Some(Stage::Invite)
        );
        assert_eq!(before_a_journal(&Waiting::Unknown, true), None);
        assert_eq!(
            before_a_journal(&Waiting::Unknown, false),
            Some(Stage::Invite)
        );
        assert_eq!(
            before_a_journal(&Waiting::Count(12), true),
            Some(Stage::Waiting(Some(12)))
        );
        assert_eq!(
            before_a_journal(&Waiting::Uncounted, true),
            Some(Stage::Waiting(None))
        );
    }

    #[test]
    fn an_unread_count_is_never_an_empty_one() {
        assert_eq!(
            with_first_journal("syncing", None, CALM),
            Some(Stage::Filling(None))
        );
        let fill = FirstFill {
            most: 5,
            emptied: false,
        };
        assert_eq!(fill.advanced("syncing", None), Some(fill));
    }

    #[test]
    fn hands_over_to_status_when_memories_cant_go_in() {
        for health in [
            "offline",
            "transport-unavailable",
            "re-pair-required",
            "pairing-required",
            "update-required",
            "journal-mark-held",
        ] {
            assert_eq!(with_first_journal(health, Some(3), CALM), None, "{health}");
        }
        for health in ["waiting", "connected"] {
            assert_eq!(with_first_journal(health, None, CALM), None, "{health}");
        }
        assert_eq!(
            with_first_journal("connected", Some(0), ImportPillMark::Review),
            None
        );
    }

    #[test]
    fn the_first_fill_ends_with_the_next_ordinary_memory() {
        let fill = FirstFill {
            most: 5,
            emptied: false,
        };
        assert_eq!(fill.advanced("connecting", Some(0)), Some(fill));
        let fill = fill.advanced("syncing", Some(7)).unwrap();
        assert_eq!(fill.most, 7);
        for (health, queue) in [("offline", Some(2)), ("connected", None)] {
            assert!(!fill.advanced(health, queue).unwrap().emptied, "{health}");
        }
        let fill = fill.advanced("connected", Some(0)).unwrap();
        assert!(fill.emptied);
        assert_eq!(fill.advanced("waiting", Some(1)), None);
    }
}
