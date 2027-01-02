// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Home's part of the keys it shares with the journal window: Ctrl+W closes it,
//! and Ctrl+1 to Ctrl+9 open the journal at a view of its menu.

use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::Cell;
use std::rc::Rc;

pub(crate) fn attach(window: &gtk::ApplicationWindow) {
    let keys = gtk::EventControllerKey::new();
    // Before the focused widget, so a text field can't keep them.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let down = Rc::new(Down::default());
    let left = Rc::clone(&down);
    window.connect_is_active_notify(move |_| left.clear());
    let released = Rc::clone(&down);
    let window_weak = window.downgrade();
    keys.connect_key_released(move |controller, _, code, _| {
        if let (Some(number), Some(window)) = (released.let_go(code), window_weak.upgrade()) {
            open_view(number, focus_token(&window, key_event(controller).as_ref()));
        }
    });
    let window_weak = window.downgrade();
    keys.connect_key_pressed(move |controller, key, code, modifiers| {
        let Some(window) = window_weak.upgrade() else {
            return glib::Propagation::Proceed;
        };
        if matches!(key, gdk::Key::Control_L | gdk::Key::Control_R) {
            down.control.set(code);
        }
        if modifiers & gtk::accelerator_get_default_mod_mask() != gdk::ModifierType::CONTROL_MASK {
            return glib::Propagation::Proceed;
        }
        let event = key_event(controller);
        if event.as_ref().is_some_and(|event| closes(event, key)) {
            window.close();
            return glib::Propagation::Stop;
        }
        match number(key, &on_the_key(&window, event.as_ref(), code), code) {
            Some(number @ 1..=9) => {
                // A key that is held down counts once.
                let first = down.number.replace(code) != code;
                if first && on_x11(&window) {
                    open_view(number, focus_token(&window, event.as_ref()));
                } else if first {
                    down.waiting.set(Some(number));
                }
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    });
    window.add_controller(keys);
}

/// The keys that are down, by their place, and the view that waits for them.
///
/// GNOME takes a key's token only while that key is down, or when it was the last
/// one let go. The journal can need longer than a short press, so on Wayland the
/// last key let go asks.
#[derive(Default)]
struct Down {
    number: Cell<u32>,
    control: Cell<u32>,
    waiting: Cell<Option<u8>>,
}

impl Down {
    fn clear(&self) {
        self.number.set(0);
        self.control.set(0);
        self.waiting.set(None);
    }

    fn let_go(&self, code: u32) -> Option<u8> {
        for key in [&self.number, &self.control] {
            if key.get() == code {
                key.set(0);
            }
        }
        if self.number.get() != 0 || self.control.get() != 0 {
            return None;
        }
        self.waiting.take()
    }
}

fn on_x11(window: &gtk::ApplicationWindow) -> bool {
    is_x11(&WidgetExt::display(window))
}

fn is_x11(display: &gdk::Display) -> bool {
    display.type_().name().starts_with("GdkX11")
}

fn key_event(controller: &gtk::EventControllerKey) -> Option<gdk::KeyEvent> {
    controller.current_event()?.downcast().ok()
}

fn closes(event: &gdk::KeyEvent, key: gdk::Key) -> bool {
    match event.matches(gdk::Key::w, gdk::ModifierType::CONTROL_MASK) {
        gdk::KeyMatch::Exact => true,
        // Another layout's W counts only on a keyboard with no Latin letters.
        gdk::KeyMatch::Partial => key.to_unicode().is_some_and(|typed| !typed.is_ascii()),
        _ => false,
    }
}

/// What the key's own layout has on it, without and with Shift.
fn on_the_key(
    window: &gtk::ApplicationWindow,
    event: Option<&gdk::KeyEvent>,
    code: u32,
) -> Vec<gdk::Key> {
    let Some(event) = event else {
        return Vec::new();
    };
    let layout = i32::try_from(event.layout()).unwrap_or_default();
    WidgetExt::display(window)
        .map_keycode(code)
        .unwrap_or_default()
        .into_iter()
        .filter(|(place, _)| place.group() == layout && place.level() < 2)
        .map(|(_, key)| key)
        .collect()
}

/// The keycode of the 1. The other digits follow it, and 0 is the last.
const FIRST_DIGIT_KEY: u32 = 10;

/// The number on a key, also where a digit needs Shift, as on a French keyboard,
/// or where the layout has its own signs in that row, as a Thai one does.
fn number(typed: gdk::Key, on_the_key: &[gdk::Key], code: u32) -> Option<u8> {
    let digit = |key: gdk::Key| {
        key.to_unicode()
            .and_then(|typed| typed.to_digit(10))
            .and_then(|digit| u8::try_from(digit).ok())
    };
    let keypad = |key: gdk::Key| key.name().is_some_and(|name| name.starts_with("KP_"));
    // With Num Lock off the number pad has arrows on it.
    digit(typed).or_else(|| {
        if keypad(typed) {
            return None;
        }
        on_the_key.iter().find_map(|key| digit(*key)).or_else(|| {
            let place = code
                .checked_sub(FIRST_DIGIT_KEY)
                .filter(|place| *place < 10)?;
            u8::try_from((place + 1) % 10).ok()
        })
    })
}

/// Only the window with the focus can hand it on, with a token on Wayland and
/// with the time of the press on X11.
fn focus_token(window: &gtk::ApplicationWindow, event: Option<&gdk::KeyEvent>) -> String {
    if on_x11(window) {
        return event.map_or_else(String::new, |event| format!("_TIME{}", event.time()));
    }
    activation_token(&WidgetExt::display(window))
}

/// What lets a browser come to the front after a button press here, when it is the app
/// or `xdg-open` that starts it. Ask at the press, while this window has the focus.
/// Empty on X11, where the press has no time to give.
pub(crate) fn press_token() -> String {
    gdk::Display::default()
        .filter(|display| !is_x11(display))
        .map_or_else(String::new, |display| activation_token(&display))
}

fn activation_token(display: &gdk::Display) -> String {
    let app = gtk::gio::AppInfo::create_from_commandline(
        "solstone-linux",
        Some("solstone"),
        gtk::gio::AppInfoCreateFlags::NONE,
    );
    app.ok()
        .and_then(|app| {
            display
                .app_launch_context()
                .startup_notify_id(Some(&app), &[])
        })
        .map(Into::into)
        .unwrap_or_default()
}

/// Every press is sent, and the last one is the view that opens. There is nothing
/// to say when no journal is paired, or when it has no numbered views. When it
/// couldn't open, Home's journal page says so, with the button to try again.
fn open_view(number: u8, token: String) {
    let page = crate::deck::shown_page();
    glib::MainContext::default().spawn_local(async move {
        let answer = crate::dbus_session::run_with_client(|client| {
            let token = token.clone();
            async move { client.open_journal_view(number, &token).await }
        })
        .await;
        if answer.as_deref().is_ok_and(journal_let_go) {
            crate::deck::show_journal();
        } else if answer.as_deref().map_or(true, couldnt_open) {
            crate::ui::journal_didnt_open();
            // It can take seconds. Someone who went on is not pulled back.
            if crate::deck::shown_page() == page {
                crate::deck::show_journal();
            }
        }
    });
}

/// The journal no longer knows this computer. Home's journal page says what to do.
fn journal_let_go(answer: &str) -> bool {
    solstone_linux::window_control::decode_control_str(answer)
        .is_ok_and(|model| crate::copy_map::let_go(&model.health))
}

/// Something should have opened and didn't.
fn couldnt_open(answer: &str) -> bool {
    solstone_linux::window_control::decode_control_str(answer)
        .is_ok_and(|model| model.open_journal.as_deref() == Some("unavailable"))
}

#[cfg(test)]
mod tests {
    use super::{Down, couldnt_open, journal_let_go, number};
    use gtk::gdk::Key;

    #[test]
    fn the_last_key_let_go_asks_once() {
        const CONTROL: u32 = 37;
        const THREE: u32 = 12;
        let down = Down::default();
        let press = |control| {
            down.control.set(control);
            down.number.set(THREE);
            down.waiting.set(Some(3));
        };
        for (first, last) in [(THREE, CONTROL), (CONTROL, THREE)] {
            press(CONTROL);
            assert_eq!(down.let_go(first), None);
            assert_eq!(down.let_go(last), Some(3));
            assert_eq!(down.let_go(last), None);
        }
        press(0);
        assert_eq!(down.let_go(THREE), Some(3), "sticky keys");
        press(CONTROL);
        down.clear();
        assert_eq!(down.let_go(THREE), None, "another window has the keys");
    }

    #[test]
    fn home_answers_only_when_the_journal_let_this_computer_go() {
        // A keyed pairing is gone at once, an older one stays on this computer.
        let answer = |durable: &str, health: &str| {
            format!(
                r#"{{"v":1,"durable":"{durable}","owner":"running","attempt":null,"health":"{health}","capture":"idle","settings":{{"draw_cursor":false,"start_paused":false,"segment_interval":300}},"restart_required":null,"open_journal":null,"fault":null}}"#
            )
        };
        assert!(journal_let_go(&answer("confirmed", "re-pair-required")));
        assert!(!journal_let_go(&answer("confirmed", "connected")));
        assert!(journal_let_go(&answer("unpaired", "re-pair-required")));
        assert!(!journal_let_go(&answer("unpaired", "pairing-required")));
        assert!(!journal_let_go(""));
    }

    #[test]
    fn home_says_when_a_number_should_have_opened_the_journal() {
        let answer = |open_journal: &str| {
            format!(
                r#"{{"v":1,"durable":"confirmed","owner":"running","attempt":null,"health":"connected","capture":"idle","settings":{{"draw_cursor":false,"start_paused":false,"segment_interval":300}},"restart_required":null,"open_journal":{open_journal},"fault":null}}"#
            )
        };
        assert!(couldnt_open(&answer(r#""unavailable""#)));
        assert!(!couldnt_open(&answer(r#""opened""#)));
        assert!(!couldnt_open(&answer("null")), "no numbered views");
    }

    #[test]
    fn a_number_is_read_from_every_keyboard_that_has_it() {
        assert_eq!(number(Key::_3, &[Key::_3, Key::numbersign], 12), Some(3));
        assert_eq!(
            number(Key::quotedbl, &[Key::quotedbl, Key::_3], 12),
            Some(3),
            "French"
        );
        assert_eq!(
            number(
                Key::Thai_lakkhangyao,
                &[Key::Thai_lakkhangyao, Key::plus],
                10
            ),
            Some(1),
            "Thai"
        );
        assert_eq!(
            number(Key::parenright, &[Key::parenright], 19),
            Some(0),
            "the last key of the row"
        );
        assert_eq!(number(Key::KP_7, &[Key::KP_Home, Key::KP_7], 79), Some(7));
        assert_eq!(
            number(Key::KP_Home, &[Key::KP_Home, Key::KP_7], 79),
            None,
            "Num Lock off"
        );
        assert_eq!(number(Key::q, &[Key::q, Key::Q], 24), None);
    }
}
