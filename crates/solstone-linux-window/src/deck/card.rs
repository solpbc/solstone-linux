// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! A home card: a vertical box that takes keyboard focus itself and can be
//! activated. A focusable `gtk::Box` never takes focus in GTK 4 (its focus
//! goes only to its children), and it offers assistive tech no action, so a
//! card built on one could be reached by neither the keyboard nor a screen
//! reader. Focus lands on the card first, then on anything inside it, such
//! as a switch.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;

mod imp {
    use std::sync::OnceLock;

    use gtk::glib::subclass::Signal;

    use super::*;

    #[derive(Default)]
    pub struct Card;

    #[glib::object_subclass]
    impl ObjectSubclass for Card {
        const NAME: &'static str = "SolCard";
        type Type = super::Card;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BoxLayout>();
            klass.set_css_name("solcard");
            klass.set_accessible_role(gtk::AccessibleRole::Button);
            // The action assistive tech offers, and what the keys run.
            klass.install_action("card.activate", None, |card, _, _| {
                card.emit_by_name::<()>("activate", &[]);
            });
            for key in [
                gtk::gdk::Key::Return,
                gtk::gdk::Key::KP_Enter,
                gtk::gdk::Key::ISO_Enter,
                gtk::gdk::Key::space,
                gtk::gdk::Key::KP_Space,
            ] {
                klass.add_binding_action(key, gtk::gdk::ModifierType::empty(), "card.activate");
            }
        }
    }

    impl ObjectImpl for Card {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![Signal::builder("activate").action().build()])
        }

        fn constructed(&self) {
            self.parent_constructed();
            let card = self.obj();
            card.set_focusable(true);
            if let Some(layout) = card.layout_manager().and_downcast::<gtk::BoxLayout>() {
                layout.set_orientation(gtk::Orientation::Vertical);
                layout.set_spacing(6);
            }
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for Card {
        // A widget's own handlers pass focus to its children only, so the
        // card takes it itself.
        fn grab_focus(&self) -> bool {
            let card = self.obj();
            if !card.is_focusable() {
                return false;
            }
            let Some(root) = card.root() else {
                return false;
            };
            root.set_focus(Some(&*card));
            true
        }

        // Tab reaches the card, then what is inside it, and Shift+Tab from
        // inside comes back to the card.
        fn focus(&self, direction: gtk::DirectionType) -> bool {
            let card = self.obj();
            if card.is_focus() {
                return direction == gtk::DirectionType::TabForward && self.parent_focus(direction);
            }
            if card.focus_child().is_some() {
                return self.parent_focus(direction)
                    || (direction == gtk::DirectionType::TabBackward && card.grab_focus());
            }
            if direction == gtk::DirectionType::TabBackward && self.parent_focus(direction) {
                return true;
            }
            card.grab_focus()
        }
    }
}

glib::wrapper! {
    pub struct Card(ObjectSubclass<imp::Card>)
        @extends gtk::Widget,
        @implements gtk::Buildable, gtk::ConstraintTarget;
}

impl Card {
    /// Add `child` below the card's other children.
    pub fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.set_parent(self);
    }

    /// Run `f` when the card is activated: Enter or Space while it has focus,
    /// or assistive tech's action. A click is wired by the caller.
    pub fn connect_activated<F: Fn(&Self) + 'static>(&self, f: F) -> glib::SignalHandlerId {
        self.connect_closure(
            "activate",
            false,
            glib::closure_local!(move |card: &Card| f(card)),
        )
    }

    /// Activate the card, as the keys and assistive tech do.
    pub fn activate_card(&self) {
        self.emit_by_name::<()>("activate", &[]);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    fn settle() {
        let context = glib::MainContext::default();
        while context.iteration(false) {}
    }

    /// Needs a display, so it runs on request: under Xvfb,
    /// `cargo test -p solstone-linux-window card_ -- --ignored`.
    #[test]
    #[ignore = "needs a display"]
    fn card_takes_focus_from_tab_and_activates() {
        gtk::init().expect("a display");

        // The bug this replaces: a focusable box is passed over by Tab.
        let old = gtk::Box::new(gtk::Orientation::Vertical, 6);
        old.set_focusable(true);
        old.append(&gtk::Label::new(Some("before")));
        let old_window = gtk::Window::new();
        old_window.set_child(Some(&old));
        old_window.present();
        settle();
        gtk::prelude::GtkWindowExt::set_focus(&old_window, None::<&gtk::Widget>);
        old_window.child_focus(gtk::DirectionType::TabForward);
        assert!(
            !old.is_focus(),
            "control: a focusable box never takes focus"
        );
        old_window.destroy();

        let (card, name, _hint) = crate::deck::described_box_button(true);
        name.expect("a labelled card has a name label")
            .set_label("Journal");
        assert_eq!(
            card.property::<gtk::AccessibleRole>("accessible-role"),
            gtk::AccessibleRole::Button
        );
        let switch = gtk::Switch::new();
        card.append(&switch);
        let hits = Rc::new(Cell::new(0));
        {
            let hits = Rc::clone(&hits);
            card.connect_activated(move |_| hits.set(hits.get() + 1));
        }
        let window = gtk::Window::new();
        window.set_child(Some(&card));
        window.present();
        settle();

        // Showing the window focuses the card; start from nothing instead.
        assert!(card.is_focus(), "the window's first focus is the card");
        gtk::prelude::GtkWindowExt::set_focus(&window, None::<&gtk::Widget>);
        // Tab lands on the card itself, then on what is inside it.
        window.child_focus(gtk::DirectionType::TabForward);
        assert!(card.is_focus(), "Tab reaches the card");
        window.child_focus(gtk::DirectionType::TabForward);
        assert!(switch.is_focus(), "the next Tab reaches the switch inside");
        window.child_focus(gtk::DirectionType::TabBackward);
        assert!(card.is_focus(), "Shift+Tab comes back to the card");

        // The action the keys and assistive tech run opens it.
        card.activate_action("card.activate", None)
            .expect("the card has its action");
        assert_eq!(hits.get(), 1);
        card.activate_card();
        assert_eq!(hits.get(), 2);
        window.destroy();
    }
}
