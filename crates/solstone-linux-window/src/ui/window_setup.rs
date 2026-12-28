// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! No journal target is held here. The ordinary Open action remains live
//! throughout, with its original pairing checks and browser recovery.
use super::*;
use solstone_linux::doctor::{self, WindowAuthorization, WindowOutcome, WindowStatus};

struct Pane {
    open: glib::WeakRef<gtk::Button>,
    checks: WindowChecks,
    label: gtk::Label,
    details: gtk::Expander,
    shown: RefCell<Option<WindowStatus>>,
    incomplete: Cell<bool>,
    pending: Cell<bool>,
}

fn may_authorize(mapped: bool, stale: bool, shown: &WindowStatus, fresh: &WindowStatus) -> bool {
    mapped && !stale && shown.can_request() && shown == fresh
}

fn result_message(outcome: WindowOutcome, registered: bool, ready: bool) -> &'static str {
    match outcome {
        WindowOutcome::Cancelled => text!("linux.windows.cancelled"),
        WindowOutcome::Unavailable => text!("linux.windows.noadmin"),
        WindowOutcome::Failed => text!("linux.windows.failed"),
        WindowOutcome::CheckWindows if !registered => text!("linux.windows.incomplete"),
        WindowOutcome::CheckWindows if !ready => text!("linux.windows.failed"),
        WindowOutcome::CheckWindows => text!("linux.windows.ready"),
    }
}

impl Pane {
    fn mapped(&self) -> bool {
        self.open.upgrade().is_some_and(|open| open.is_mapped())
    }

    fn reset(&self, message: Option<&str>) {
        self.shown.take();
        self.details.set_expanded(false);
        self.details.set_visible(false);
        self.label.set_text(message.unwrap_or_default());
        self.label.set_visible(message.is_some());
    }

    fn render(&self, status: WindowStatus, result: Option<&str>) {
        let message = result.or_else(|| {
            (self.incomplete.get() && status.can_request())
                .then(|| text!("linux.windows.incomplete"))
        });
        let lines = [message, status.notice.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n");
        self.reset((!lines.is_empty()).then_some(&lines));
        if status.can_request() {
            self.shown.replace(Some(status));
            self.details.set_visible(true);
        }
    }

    fn start(self: &Rc<Self>, approve: bool) {
        if !self.checks.start(self.mapped()) {
            return;
        }
        let requested = approve.then(|| self.shown.take()).flatten();
        self.reset(approve.then(|| text!("linux.windows.waiting")));
        let pane = Rc::clone(self);
        glib::MainContext::default().spawn_local(async move {
            let mut request = requested;
            loop {
                let result = pane.check(request.take()).await;
                if pane.checks.repeat(pane.mapped()) {
                    continue;
                }
                if pane.mapped() {
                    match result {
                        Some((status, message)) => {
                            pane.checks.finished.take();
                            pane.render(status, message);
                        }
                        None => pane.reset(Some(text!("linux.windows.failed"))),
                    }
                }
                break;
            }
        });
    }

    async fn check(
        self: &Rc<Self>,
        request: Option<WindowStatus>,
    ) -> Option<(WindowStatus, Option<&'static str>)> {
        // A slow transaction survives navigation. No callback can repaint a
        // later visit, and no new approval is offered while it is pending.
        let previous = self.checks.finished.get();
        if let Some(WindowOutcome::CheckWindows) = previous {
            return self.verify().await;
        }
        let (mut current, approval) = gio::spawn_blocking(doctor::prepare_window_setup)
            .await
            .ok()?;
        if self.pending.get() {
            current.setup = doctor::WindowSetup::Unavailable;
            return Some((current, Some(text!("linux.windows.pending"))));
        }
        if let Some(result) = previous {
            return Some((current, Some(result_message(result, false, false))));
        }
        let Some(shown) = request else {
            return Some((current, None));
        };
        if !may_authorize(self.mapped(), self.checks.stale.get(), &shown, &current) {
            return Some((current, Some(text!("linux.windows.failed"))));
        }
        let approval = approval?;
        self.reset(Some(text!("linux.windows.pending")));
        let outcome = gio::spawn_blocking(move || approval.authorize())
            .await
            .ok()?;
        let message = match outcome {
            WindowAuthorization::Pending(child) => {
                self.pending.set(true);
                let pane = Rc::downgrade(self);
                glib::source::child_watch_add_local(glib::Pid(child.id()), move |_, status| {
                    if let Some(pane) = pane.upgrade() {
                        pane.pending.set(false);
                        if pane.checks.complete(child.finished(status)) {
                            pane.start(false);
                        }
                    }
                });
                current.setup = doctor::WindowSetup::Unavailable;
                text!("linux.windows.pending")
            }
            WindowAuthorization::Finished(outcome) => {
                self.checks.finished.set(Some(outcome));
                result_message(outcome, false, false)
            }
        };
        Some((current, Some(message)))
    }

    async fn verify(&self) -> Option<(WindowStatus, Option<&'static str>)> {
        if !self.checks.stale.get() && self.mapped() {
            self.reset(Some(text!("linux.windows.checking")));
        }
        let (registered, status) =
            gio::spawn_blocking(|| (doctor::windows_registered(), doctor::window_status()))
                .await
                .ok()?;
        self.incomplete.set(!registered);
        let message = result_message(WindowOutcome::CheckWindows, registered, status.ready);
        Some((status, Some(message)))
    }
}

pub(super) fn section(open: &gtk::Button, check: &gtk::Button) -> gtk::Box {
    let area = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let label = gtk::Label::builder()
        .halign(gtk::Align::Start)
        .xalign(0.0)
        .visible(false)
        .build();
    crate::format::wrap_label(&label);
    area.append(&label);
    let details = gtk::Expander::new(Some(text!("linux.windows.options")));
    details.add_css_class("sol-ink");
    details.set_visible(false);
    let content = crate::deck::labeled_group_box(
        gtk::Orientation::Vertical,
        8,
        text!("linux.windows.options"),
    );
    content.set_margin_top(8);
    for message in [
        text!("linux.windows.permission"),
        text!("linux.windows.updates"),
        text!("linux.windows.remove"),
    ] {
        let note = crate::deck::note_label(Some(message));
        note.set_selectable(true);
        content.append(&note);
    }
    let approve = gtk::Button::with_label(text!("linux.windows.approve"));
    let later = gtk::Button::with_label(text!("linux.panel.notnow"));
    for button in [&approve, &later] {
        button.set_halign(gtk::Align::Start);
        button.set_height_request(44);
        content.append(button);
    }
    approve.add_css_class("sol-action");
    later.set_has_frame(false);
    details.set_child(Some(&content));
    area.append(&details);
    let pane = Rc::new(Pane {
        open: open.downgrade(),
        checks: WindowChecks::default(),
        label,
        details,
        shown: RefCell::default(),
        incomplete: Cell::default(),
        pending: Cell::default(),
    });
    let weak = Rc::downgrade(&pane);
    approve.connect_clicked(move |button| {
        if button.is_mapped()
            && let Some(pane) = weak.upgrade()
            && pane.details.is_expanded()
        {
            pane.start(true);
        }
    });
    let weak = pane.details.downgrade();
    later.connect_clicked(move |_| {
        if let Some(details) = weak.upgrade() {
            details.set_expanded(false);
            details.grab_focus();
        }
    });
    open.connect_unmap({
        let pane = Rc::clone(&pane);
        move |_| {
            pane.checks.unmap();
            pane.reset(None);
        }
    });
    open.connect_map({
        let pane = Rc::clone(&pane);
        move |_| pane.start(false)
    });
    check.connect_clicked(move |_| pane.start(false));
    area
}

#[cfg(test)]
mod tests {
    use super::*;
    use doctor::WindowSetup;

    #[test]
    fn completion_survives_a_status_race_and_an_interrupted_verification() {
        for outcome in [
            WindowOutcome::CheckWindows,
            WindowOutcome::Cancelled,
            WindowOutcome::Unavailable,
        ] {
            let checks = WindowChecks::default();
            assert!(checks.start(true));
            assert!(!checks.complete(outcome));
            assert!(checks.repeat(true));
            assert_eq!(checks.finished.get(), Some(outcome));
            checks.unmap();
            assert!(!checks.start(true));
            assert!(checks.repeat(true));
            assert_eq!(checks.finished.get(), Some(outcome));
            assert!(!checks.repeat(true));
            assert_eq!(checks.finished.take(), Some(outcome));
            assert_eq!(checks.finished.get(), None);
        }
    }

    #[test]
    fn approval_requires_the_same_disclosure_on_the_same_visit() {
        let offer = WindowStatus {
            ready: false,
            notice: Some("one".into()),
            setup: WindowSetup::Offer,
        };
        let mut changed = offer.clone();
        changed.notice = Some("two".into());
        assert!(may_authorize(true, false, &offer, &offer));
        assert!(!may_authorize(false, false, &offer, &offer));
        assert!(!may_authorize(true, true, &offer, &offer));
        assert!(!may_authorize(true, false, &offer, &changed));
        changed = offer.clone();
        changed.setup = WindowSetup::ServiceFailed;
        assert!(!may_authorize(true, false, &offer, &changed));
        assert!(!may_authorize(true, false, &changed, &changed));
    }

    #[test]
    fn registration_and_window_checks_are_both_required() {
        let ready = result_message(WindowOutcome::CheckWindows, true, true);
        assert_ne!(
            ready,
            result_message(WindowOutcome::CheckWindows, true, false)
        );
        assert_ne!(
            ready,
            result_message(WindowOutcome::CheckWindows, false, true)
        );
        for outcome in [
            WindowOutcome::Failed,
            WindowOutcome::Cancelled,
            WindowOutcome::Unavailable,
        ] {
            assert_ne!(ready, result_message(outcome, true, true));
        }
    }
}
