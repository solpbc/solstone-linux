// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use solstone_linux::window_control::MarkRenderDocument;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Compare,
    Resume,
    Disconnect,
}

#[derive(Clone, PartialEq)]
struct Question {
    bus: String,
    attempt: String,
    id: String,
    step: Step,
    mark: Option<MarkRenderDocument>,
}

fn question(c: &Controller) -> Option<Question> {
    if c.document.durable == "confirmed" {
        return Some(Question {
            bus: c.bus_owner.clone()?,
            attempt: String::new(),
            id: c.document.disconnect_id.clone()?,
            step: Step::Disconnect,
            mark: None,
        });
    }
    let a = c.document.attempt.as_ref()?;
    if c.document.durable != "held"
        || !(a.id.starts_with("spl2-link-") || a.id.starts_with("spl2-local-"))
        || !matches!(a.state.as_str(), "approved" | "pending")
    {
        return None;
    }
    Some(Question {
        bus: c.bus_owner.clone()?,
        attempt: a.id.clone(),
        id: a.pairing_id.clone(),
        step: if a.state == "approved" {
            Step::Resume
        } else {
            Step::Compare
        },
        mark: c.document.pending_mark.clone(),
    })
}

/// The journal ended this older pairing, so a new link takes its place.
pub(super) fn replaceable(c: &Controller) -> bool {
    c.document.durable == "confirmed"
        && c.document.disconnect_id.is_none()
        && crate::copy_map::let_go(&c.document.health)
}

pub(super) fn replacement_note(c: &Controller, has_link: bool) -> Option<&'static str> {
    if !has_link || c.document.durable != "confirmed" || replaceable(c) {
        return None;
    }
    Some(if question(c).is_some() {
        text!("linux.pair.disconnectfirst")
    } else {
        text!("linux.pair.alreadypaired")
    })
}

pub(super) fn failure(c: &Controller) -> Option<&'static str> {
    Some(match c.document.fault.as_deref()? {
        "different-journal" => text!("linux.pair.localmismatch"),
        "local-connect-failed" => text!("linux.pair.localfail"),
        "mark-mismatch" => text!("linux.pair.mismatch"),
        "pairing-ended" => text!("linux.pair.ended"),
        "owner-stop-failed" if c.document.durable == "unavailable" => {
            text!("linux.copy.restartthesolstoneapp")
        }
        "storage-failed" => CopyKey::PairingSaveFailed.as_str(),
        "disconnect-failed" => text!("linux.pair.disconnectfailed"),
        "malformed-link" => text!("linux.pair.invalid"),
        "insecure-relay" => CopyKey::PairingInsecureRelay.as_str(),
        "pair-failed" => text!("linux.pair.interrupted"),
        _ => return None,
    })
}

pub(super) fn recovery(c: &Controller) -> Option<&'static str> {
    Some(match c.document.fault.as_deref()? {
        "pairing-ended" if c.document.durable == "unpaired" => text!("linux.copy.pairagain"),
        "mark-mismatch" | "pair-failed" | "malformed-link" | "insecure-relay"
        | "different-journal" => {
            text!("linux.pair.link")
        }
        _ => return None,
    })
}

pub(super) fn consumed(c: &Controller) -> bool {
    c.pairing.is_none()
        && (question(c).is_some_and(|q| q.step != Step::Disconnect) || recovery(c).is_some())
}

type WeakChanged = std::rc::Weak<RefCell<Option<Rc<dyn Fn()>>>>;

pub(super) struct Panel {
    area: gtk::Box,
    checking: gtk::Label,
    shown: Rc<RefCell<Option<Question>>>,
    controller: Rc<RefCell<Controller>>,
    changed: WeakChanged,
}

fn button(value: &str) -> gtk::Button {
    let button = gtk::Button::with_label(value);
    button.set_height_request(44);
    button.set_receives_default(false);
    button
}

/// A button of the question itself looks like the rest of the app, not the desktop theme.
fn answer(value: &str) -> gtk::Button {
    let button = button(value);
    button.add_css_class("sol-action");
    button.set_halign(gtk::Align::Start);
    button
}

fn label(value: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(value));
    crate::format::wrap_label(&label);
    label.set_xalign(0.);
    label
}

fn full(mark: &MarkRenderDocument) -> String {
    let a = &mark.icon1;
    let b = &mark.icon2;
    format!(
        "{} {} {}° · {} {} {}° · {} · {}",
        a.color.name, a.name, a.rot, b.color.name, b.name, b.rot, mark.words[0], mark.words[1]
    )
}

fn card(mark: &MarkRenderDocument) -> Option<gtk::Picture> {
    if [&mark.icon1, &mark.icon2]
        .iter()
        .any(|i| i.name.is_empty() || i.svg.is_empty() || i.color.name.is_empty())
        || mark.words.iter().any(String::is_empty)
    {
        return None;
    }
    let svg = crate::mark_card::build_mark_card_svg(mark);
    let pixels = crate::mark_card::render_mark_card_svg(&svg, 2.)?;
    let (w, h) = (pixels.width() as i32, pixels.height() as i32);
    let bytes = glib::Bytes::from_owned(pixels.take());
    let image = gtk::gdk::MemoryTexture::new(
        w,
        h,
        gtk::gdk::MemoryFormat::R8g8b8a8Premultiplied,
        &bytes,
        w as usize * 4,
    );
    let picture = gtk::Picture::for_paintable(&image);
    picture.set_size_request(w / 2, h / 2);
    picture.set_halign(gtk::Align::Center);
    picture.set_alternative_text(Some(&crate::mark_card::mark_card_accessible_name(mark)));
    Some(picture)
}

impl Panel {
    pub(super) fn new(
        parent: &gtk::Box,
        controller: &Rc<RefCell<Controller>>,
        changed: &Changed,
    ) -> Self {
        let area = gtk::Box::new(gtk::Orientation::Vertical, 8);
        area.set_visible(false);
        parent.append(&area);
        let checking = gtk::Label::builder()
            .label(text!("linux.pair.checking"))
            .accessible_role(gtk::AccessibleRole::Status)
            .xalign(0.)
            .build();
        crate::format::wrap_label(&checking);
        checking.set_visible(false);
        parent.append(&checking);
        Self {
            area,
            checking,
            controller: controller.clone(),
            changed: Rc::downgrade(changed),
            shown: Rc::new(RefCell::new(None)),
        }
    }

    pub(super) fn update(&self, c: &Controller) -> bool {
        let next = question(c);
        let active = next.is_some();
        self.checking.set_visible(
            active
                && c.pairing.as_ref().is_some_and(|p| {
                    matches!(p.payload, PairingCommand::Verified { checking: true, .. })
                }),
        );
        self.area.set_visible(active);
        self.area.set_sensitive(c.pairing.is_none());
        if *self.shown.borrow() == next {
            return active;
        }
        while let Some(child) = self.area.first_child() {
            self.area.remove(&child);
        }
        *self.shown.borrow_mut() = next.clone();
        let Some(shown) = next else {
            return false;
        };
        if shown.step != Step::Compare {
            let disconnect = shown.step == Step::Disconnect;
            let choices = gtk::Box::new(gtk::Orientation::Vertical, 8);
            let (caption, keep_label, action) = if disconnect {
                (
                    text!("linux.pair.disconnect"),
                    text!("linux.pair.keeppaired"),
                    "disconnect",
                )
            } else {
                self.area.append(&label(text!("linux.pair.unfinished")));
                self.area.append(&label(text!("linux.pair.pending")));
                choices.append(&self.action(text!("linux.copy.tryagain"), "retry", &shown));
                (
                    text!("linux.pair.restart"),
                    text!("linux.pair.keep"),
                    "abandon",
                )
            };
            let restart = button(caption);
            choices.append(&restart);
            self.area.append(&choices);
            let confirm = gtk::Box::new(gtk::Orientation::Vertical, 8);
            if disconnect {
                let title = gtk::Label::builder()
                    .label(text!("linux.pair.disconnecttitle"))
                    .accessible_role(gtk::AccessibleRole::Heading)
                    .xalign(0.)
                    .build();
                crate::format::wrap_label(&title);
                title.add_css_class("heading");
                confirm.append(&title);
                confirm.append(&label(text!("linux.pair.disconnectbody")));
            } else {
                confirm.append(&label(text!("linux.pair.abandon")));
                confirm.append(&label(text!("linux.pair.abandonbody")));
            }
            let keep = button(keep_label);
            confirm.append(&keep);
            let commit = self.action(caption, action, &shown);
            commit.add_css_class("destructive-action");
            confirm.append(&commit);
            let keys = gtk::EventControllerKey::new();
            let cancel = keep.downgrade();
            keys.connect_key_pressed(move |_, key, _, _| {
                if key == gtk::gdk::Key::Escape
                    && let Some(button) = cancel.upgrade()
                {
                    button.emit_clicked();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            });
            confirm.add_controller(keys);
            confirm.set_visible(false);
            self.area.append(&confirm);
            let back = restart.downgrade();
            let focus = keep.downgrade();
            let (a, b) = (choices.downgrade(), confirm.downgrade());
            restart.connect_clicked(move |_| {
                if let (Some(a), Some(b), Some(f)) = (a.upgrade(), b.upgrade(), focus.upgrade()) {
                    a.set_visible(false);
                    b.set_visible(true);
                    f.grab_focus();
                }
            });
            let (a, b) = (choices.downgrade(), confirm.downgrade());
            keep.connect_clicked(move |_| {
                if let (Some(a), Some(b), Some(f)) = (a.upgrade(), b.upgrade(), back.upgrade()) {
                    b.set_visible(false);
                    a.set_visible(true);
                    f.grab_focus();
                }
            });
            return true;
        }
        let Some((mark, picture)) = shown
            .mark
            .as_ref()
            .and_then(|mark| card(mark).map(|p| (mark, p)))
        else {
            self.area.append(&label(text!("linux.pair.unreadable")));
            let retry = answer(text!("linux.copy.tryagain"));
            let cached = self.shown.clone();
            retry.connect_clicked(move |_| {
                cached.borrow_mut().take();
            });
            if let Some(changed) = self.changed.upgrade() {
                connect_refresh(&retry, self.controller.clone(), changed);
            }
            self.area.append(&retry);
            return true;
        };
        let local = shown.attempt.starts_with("spl2-local-");
        self.area.append(&label(if local {
            text!("linux.pair.local")
        } else {
            text!("linux.copy.doesthismatchyourjournal")
        }));
        self.area.append(&label(if local {
            text!("linux.pair.localcheck")
        } else {
            text!("linux.pair.compare")
        }));
        self.area.append(&picture);
        let details = label(&format!("{}\n{}", text!("linux.pair.details"), full(mark)));
        details.set_selectable(true);
        details.set_focusable(true);
        self.area.append(&details);
        self.area
            .append(&self.action(text!("linux.copy.thatdoesntmatch"), "no", &shown));
        self.area
            .append(&self.action(text!("linux.copy.yesthisismyjournal"), "yes", &shown));
        details.grab_focus();
        // GTK selects the whole text when it gets the focus, as if the owner had.
        details.select_region(0, 0);
        true
    }

    fn action(&self, caption: &str, action: &'static str, shown: &Question) -> gtk::Button {
        let button = match action {
            "yes" | "no" => answer(caption),
            _ => button(caption),
        };
        if action == "yes" {
            button.add_css_class("sol-primary");
        }
        let shown = shown.clone();
        let ctrl = self.controller.clone();
        let changed = self.changed.clone();
        button.connect_clicked(move |_| {
            let Some(changed) = changed.upgrade() else {
                return;
            };
            let mut c = ctrl.borrow_mut();
            if c.pairing.is_some() || question(&c).as_ref() != Some(&shown) {
                return;
            }
            let id = c.start_pairing(
                &shown.bus,
                PairingCommand::Verified {
                    attempt: shown.attempt.clone(),
                    id: shown.id.clone(),
                    checking: matches!(action, "yes" | "retry"),
                },
            );
            drop(c);
            notify(&changed);
            let ctrl = ctrl.clone();
            let q = shown.clone();
            glib::MainContext::default().spawn_local(async move {
                let owner = q.bus.clone();
                let result = crate::dbus_session::run_with_client(move |client| async move {
                    client
                        .expect_owner(q.bus)
                        .verified_pairing(action, &q.attempt, &q.id)
                        .await
                })
                .await;
                ctrl.borrow_mut().apply_pairing_reply(id, &owner, result);
                notify(&changed);
                crate::deck::read_service_soon();
            });
        });
        button
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstone_linux::window_control::{MarkColorDocument, MarkIconDocument};

    #[test]
    fn keyed_disconnect_failure_offers_restart_and_non_https_06_offers_new_link() {
        let mut c = Controller::new();
        c.document.durable = "unavailable".into();
        c.document.fault = Some("disconnect-failed".into());
        assert_eq!(failure(&c), Some(text!("linux.pair.disconnectfailed")));
        assert!(recovery(&c).is_none());
        c.document.fault = Some("owner-stop-failed".into());
        assert_eq!(failure(&c), Some(text!("linux.copy.restartthesolstoneapp")));
        assert!(recovery(&c).is_none());
        c.document.durable = "unpaired".into();
        c.document.fault = Some("insecure-relay".into());
        assert_eq!(failure(&c), Some(text!("linux.pair.insecurerelay")));
        assert_eq!(recovery(&c), Some(text!("linux.pair.link")));
    }

    #[test]
    fn keyed_replacement_note_requires_a_link_and_an_available_disconnect_control() {
        let mut c = Controller::new();
        c.bus_owner = Some(":1.12".into());
        c.document.durable = "confirmed".into();
        assert!(replacement_note(&c, false).is_none());
        assert_eq!(
            replacement_note(&c, true),
            Some(text!("linux.pair.alreadypaired"))
        );
        c.document.health = "re-pair-required".into();
        assert!(replaceable(&c), "the journal ended it");
        assert!(replacement_note(&c, true).is_none());
        c.document.disconnect_id = Some("active".into());
        assert!(!replaceable(&c));
        assert_eq!(
            replacement_note(&c, true),
            Some(text!("linux.pair.disconnectfirst"))
        );
        c.document.durable = "unpaired".into();
        assert!(replacement_note(&c, true).is_none());
    }

    #[test]
    fn keyed_disconnect_survives_lost_contact_and_tracks_the_displayed_pairing() {
        let mut c = Controller::new();
        c.bus_owner = Some(":1.12".into());
        c.document.durable = "confirmed".into();
        assert!(question(&c).is_none());
        c.document.disconnect_id = Some("first".into());
        let shown = question(&c).unwrap();
        assert!(shown.step == Step::Disconnect);
        c.document.health = "disconnected".into();
        assert!(question(&c).as_ref() == Some(&shown));
        c.document.disconnect_id = Some("second".into());
        assert!(question(&c).as_ref() != Some(&shown));
        c.document.durable = "held".into();
        assert!(question(&c).is_none());
    }

    #[test]
    fn accessible_details_include_both_pictures_and_angles() {
        let icon = |color: &str, name: &str, rot| MarkIconDocument {
            name: name.into(),
            color: MarkColorDocument {
                name: color.into(),
                hex: "#ffd700".into(),
            },
            svg: String::new(),
            rot,
        };
        let mark = MarkRenderDocument {
            icon1: icon("blue", "anchor", 0),
            icon2: icon("crimson", "gem", 45),
            words: ["abacus".into(), "ability".into()],
        };
        assert_eq!(
            full(&mark),
            "blue anchor 0° · crimson gem 45° · abacus · ability"
        );
        assert!(card(&mark).is_none());
    }
}
