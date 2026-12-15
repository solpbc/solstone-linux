// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use solstone_linux::window_control::MarkRenderDocument;

#[derive(Clone, PartialEq)]
struct Question {
    bus: String,
    attempt: String,
    id: String,
    approved: bool,
    mark: Option<MarkRenderDocument>,
}

fn question(c: &Controller) -> Option<Question> {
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
        approved: a.state == "approved",
        mark: c.document.pending_mark.clone(),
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
        "malformed-link" => text!("linux.pair.invalid"),
        "pair-failed" => text!("linux.pair.interrupted"),
        _ => return None,
    })
}

pub(super) fn recovery(c: &Controller) -> Option<&'static str> {
    Some(match c.document.fault.as_deref()? {
        "pairing-ended" if c.document.durable == "unpaired" => text!("linux.copy.pairagain"),
        "mark-mismatch" | "pair-failed" | "malformed-link" | "different-journal" => {
            text!("linux.pair.link")
        }
        _ => return None,
    })
}

pub(super) fn consumed(c: &Controller) -> bool {
    c.pairing.is_none() && (question(c).is_some() || recovery(c).is_some())
}

type WeakChanged = std::rc::Weak<RefCell<Option<Rc<dyn Fn()>>>>;

pub(super) struct Panel {
    area: gtk::Box,
    checking: gtk::Label,
    shown: Rc<RefCell<Option<Question>>>,
    controller: Rc<RefCell<Controller>>,
    changed: WeakChanged,
}

fn label(value: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(value));
    label.set_wrap(true);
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
        let checking = label(text!("linux.pair.checking"));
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
        if shown.approved {
            self.area.append(&label(text!("linux.pair.unfinished")));
            self.area.append(&label(text!("linux.pair.pending")));
            let choices = gtk::Box::new(gtk::Orientation::Vertical, 8);
            choices.append(&self.action(text!("linux.copy.tryagain"), "retry", &shown));
            let restart = gtk::Button::with_label(text!("linux.pair.restart"));
            choices.append(&restart);
            self.area.append(&choices);
            let confirm = gtk::Box::new(gtk::Orientation::Vertical, 8);
            confirm.append(&label(text!("linux.pair.abandon")));
            confirm.append(&label(text!("linux.pair.abandonbody")));
            let keep = gtk::Button::with_label(text!("linux.pair.keep"));
            confirm.append(&keep);
            confirm.append(&self.action(text!("linux.pair.restart"), "abandon", &shown));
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
            let retry = gtk::Button::with_label(text!("linux.copy.tryagain"));
            let changed = self.changed.clone();
            let cached = self.shown.clone();
            retry.connect_clicked(move |_| {
                cached.borrow_mut().take();
                if let Some(changed) = changed.upgrade() {
                    notify(&changed);
                }
            });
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
        true
    }

    fn action(&self, caption: &str, action: &'static str, shown: &Question) -> gtk::Button {
        let button = gtk::Button::with_label(caption);
        button.set_receives_default(false);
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
