// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{Chrome, DeckState, ShelfRow, ShelfWidgets};
use gtk::{glib, prelude::*};
use serde_json::Value;
use solstone_i18n::{message, text};
use solstone_linux::{dbus_client::ControlClient, glow::Settings};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub(super) struct Panel {
    open: gtk::Button,
    page: gtk::ScrolledWindow,
    notice: gtk::Label,
    enabled: Rc<Cell<bool>>,
    ready: Cell<bool>,
    loading: Cell<bool>,
    failures: Failures,
}

async fn action(request: &str) -> Option<String> {
    let reply = ControlClient::session()
        .await
        .ok()?
        .glow(request)
        .await
        .ok()?;
    (!reply.is_empty()).then_some(reply)
}
async fn status() -> Option<Value> {
    serde_json::from_str(&action("status").await?).ok()
}

fn label(content: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(content));
    label.set_wrap(true);
    label.set_xalign(0.);
    label.add_css_class("sol-ink");
    label
}

fn button(content: &str) -> gtk::Button {
    let button = gtk::Button::with_label(content);
    button.set_size_request(-1, 44);
    button
}

impl Panel {
    pub fn mount(window: &gtk::ApplicationWindow, chrome: &Chrome) -> Self {
        let css = gtk::CssProvider::new();
        css.load_from_data("
            .glow-guide { background: #FEFCF8; border: 1px solid #E2D7BF; }
            .glow-guide-dark { background: #2B231C; border: 1px solid #514840; }
            .glow-guide label.sol-ink { color: #1A1A1A; }
            .glow-guide-dark label.sol-ink { color: #FCF3E4; }
            button.glow-accept { background: #E8913A; color: #1A1A1A; border-radius: 22px; padding: 0 24px; }
            button.glow-scene:checked { outline: 2px solid #B06A1A; outline-offset: -2px; }
        ");
        gtk::style_context_add_provider_for_display(
            &gtk::prelude::WidgetExt::display(window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
        );
        let page = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .visible(false)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        chrome.body.append(&page);
        let open = button(text!("linux.glow.menu.item"));
        open.set_tooltip_text(Some(text!("linux.glow.home.action.hint.desktop")));
        open.set_halign(gtk::Align::Start);
        let notice = label("");
        notice.set_visible(false);
        notice.set_max_width_chars(32);
        chrome.header_extra.append(&notice);
        let enabled = Rc::new(Cell::new(false));
        let error = notice.clone();
        open.connect_clicked(move |_| {
            let error = error.clone();
            glib::MainContext::default().spawn_local(async move {
                let _guard = SETTINGS.lock().await;
                if action("open").await.is_none() {
                    error.set_label(text!("linux.glow.state.openfailed"));
                    error.set_visible(true);
                }
            });
        });
        let key = gtk::EventControllerKey::new();
        key.set_propagation_phase(gtk::PropagationPhase::Capture);
        let trigger = open.clone();
        let available = enabled.clone();
        key.connect_key_pressed(move |_, k, _, m| {
            if k == gtk::gdk::Key::g
                && m.intersection(gtk::accelerator_get_default_mod_mask())
                    == gtk::gdk::ModifierType::CONTROL_MASK
                && available.get()
                && trigger.is_sensitive()
            {
                trigger.emit_clicked();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        window.add_controller(key);
        Self {
            open,
            notice,
            page,
            enabled,
            ready: false.into(),
            loading: false.into(),
            failures: Failures::default(),
        }
    }

    pub fn layout(&self, row: ShelfRow, shelf: &[ShelfWidgets]) {
        self.open.set_sensitive(self.ready.get());
        self.page
            .set_visible(self.enabled.get() && row == ShelfRow::Glow);
        for item in shelf {
            if item.which == ShelfRow::Glow {
                item.button.set_visible(self.enabled.get());
            }
        }
    }
}

pub(super) fn refresh(state: &Rc<DeckState>) {
    if state.ui.glow.loading.replace(true) {
        return;
    }
    let state = state.clone();
    glib::MainContext::default().spawn_local(async move {
        let value = status().await;
        let panel = &state.ui.glow;
        panel.loading.set(false);
        panel.enabled.set(value.is_some());
        let ready = value.as_ref().is_some_and(|v| v["ready"] == true);
        if panel.ready.replace(ready) != ready && state.row.get() == ShelfRow::Glow {
            settings(&state);
        }
        if value.is_none() && state.row.get() == ShelfRow::Glow {
            super::show_shelf_row(&state, ShelfRow::Home);
        }
        panel.layout(state.row.get(), &state.ui.shelf_rows);
        let Some(value) = value else {
            panel.notice.set_visible(false);
            return;
        };
        if value["failed"] == true {
            panel.notice.set_label(if value["full"] == true {
                text!("linux.glow.state.savefailed.storagefull")
            } else if value["storage"] == true {
                text!("linux.glow.state.savefailed.generic")
            } else {
                text!("linux.glow.state.openfailed")
            });
            panel.notice.set_visible(true);
        } else if value["conflict"] == true {
            panel
                .notice
                .set_label(text!("linux.glow.state.sendconflict"));
            panel.notice.set_visible(true);
        } else if value["ready"] == true {
            panel.notice.set_visible(false);
        }
    });
}

fn guide(window: &gtk::ApplicationWindow) {
    let dialog = gtk::Dialog::builder()
        .transient_for(window)
        .modal(true)
        .title(text!("linux.glow.name"))
        .default_width(400)
        .build();
    let area = dialog.content_area();
    inset(&area);
    let title = label(text!("linux.glow.guide.desktop.title"));
    title.add_css_class("sol-name");
    area.append(&title);
    for line in [
        text!("linux.glow.guide.desktop.body"),
        text!("linux.glow.guide.desktop.gestures.one"),
        text!("linux.glow.guide.desktop.gestures.two.focusends"),
    ] {
        let text = label(line);
        text.set_max_width_chars(48);
        area.append(&text);
    }
    let dark = dialog.settings().is_gtk_application_prefer_dark_theme()
        || dialog
            .settings()
            .gtk_theme_name()
            .is_some_and(|name| name.to_lowercase().contains("dark"));
    dialog.add_css_class(if dark {
        "glow-guide-dark"
    } else {
        "glow-guide"
    });
    let accept = button(text!("linux.glow.guide.desktop.cta"));
    accept.add_css_class("glow-accept");
    accept.set_halign(gtk::Align::Start);
    area.append(&accept);
    dialog.set_default_widget(Some(&accept));
    let weak = dialog.downgrade();
    accept.connect_clicked(move |_| {
        if let Some(dialog) = weak.upgrade() {
            dialog.close();
        }
    });
    dialog.connect_response(|d, _| d.destroy());
    dialog.present();
}

fn inset(area: &gtk::Box) {
    area.set_margin_top(24);
    area.set_margin_bottom(24);
    area.set_margin_start(24);
    area.set_margin_end(24);
    area.set_spacing(14);
}

// Order opens, writes and page reloads even across navigation.
static SETTINGS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

type Failures = Rc<RefCell<(String, [bool; 3])>>;

#[derive(Clone)]
struct Choices {
    failures: Failures,
    current: Rc<RefCell<Settings>>,
    errors: [gtk::Label; 3],
}
impl Choices {
    fn change(&self, field: usize, edit: impl FnOnce(&mut Settings)) {
        edit(&mut self.current.borrow_mut());
        let body = serde_json::to_string(&*self.current.borrow());
        let errors = self.errors.clone();
        let pair = self.current.borrow().pair.clone();
        let failures = self.failures.clone();
        glib::MainContext::default().spawn_local(async move {
            let _guard = SETTINGS.lock().await;
            let saved = match body {
                Ok(body) => action(&body).await.is_some(),
                Err(_) => false,
            };
            let mut state = failures.borrow_mut();
            if state.0 != pair {
                return;
            }
            if saved {
                state.1.fill(false);
            } else {
                state.1[field] = true;
            }
            for (error, visible) in errors.iter().zip(state.1) {
                error.set_visible(visible);
            }
        });
    }
}

fn scene_option(name: &str, garden: bool) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let picture = gtk::DrawingArea::new();
    picture.set_content_height(74);
    picture.set_draw_func(move |_, context, width, height| {
        let w = f64::from(width);
        let h = f64::from(height);
        for night in [false, true] {
            let x = if night { w / 2. } else { 0. };
            if night {
                context.set_source_rgb(0.01, 0.025, 0.055);
            } else {
                context.set_source_rgb(0.996, 0.988, 0.969);
            }
            context.rectangle(x, 0., w / 2., h);
            let _ = context.fill();
            if night {
                context.set_source_rgb(0.47, 0.92, 0.84);
            } else {
                context.set_source_rgb(0.72, 0.38, 0.07);
            }
            for (a, b, r) in [(0.24, 0.64, 1.5), (0.49, 0.32, 2.3), (0.74, 0.54, 1.8)] {
                let (cx, cy) = (x + w * a / 2., h * b);
                if garden {
                    context.move_to(cx, h);
                    context.line_to(cx, cy);
                    let _ = context.stroke();
                    for i in 0..6 {
                        let theta = f64::from(i) * std::f64::consts::TAU / 6.;
                        context.arc(
                            cx + 2. * r * theta.cos(),
                            cy + 2. * r * theta.sin(),
                            r,
                            0.,
                            std::f64::consts::TAU,
                        );
                        let _ = context.fill();
                    }
                } else {
                    context.arc(cx, cy, r, 0., std::f64::consts::TAU);
                    let _ = context.fill();
                }
            }
        }
    });
    card.append(&picture);
    let caption = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    caption.append(&gtk::Label::new(Some(name)));
    let check = gtk::Image::from_icon_name("object-select-symbolic");
    check.set_visible(false);
    caption.append(&check);
    card.append(&caption);
    button.set_child(Some(&card));
    button.add_css_class("glow-scene");
    button.connect_toggled(move |b| check.set_visible(b.is_active()));
    button
}

pub(super) fn settings(state: &Rc<DeckState>) {
    let page = state.ui.glow.page.clone();
    let failures = state.ui.glow.failures.clone();
    let open = state.ui.glow.open.clone();
    let area = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.set_child(Some(&area));
    let window = state.ui.window.clone();
    glib::MainContext::default().spawn_local(async move {
        let guard = SETTINGS.lock().await;
        let Some(value) = status().await else { return };
        drop(guard);
        if area.parent().is_none() {
            return;
        }
        let Ok(saved) = serde_json::from_value::<Settings>(value["settings"].clone()) else {
            inset(&area);
            area.append(&label(text!("linux.glow.state.openfailed")));
            return;
        };
        if failures.borrow().0 != saved.pair {
            *failures.borrow_mut() = (saved.pair.clone(), [false; 3]);
        }
        let visible = failures.borrow().1;
        let current = Choices {
            failures,
            current: Rc::new(RefCell::new(saved.clone())),
            errors: std::array::from_fn(|field| {
                let error = label(text!("linux.glow.settings.savefailed"));
                error.set_visible(visible[field]);
                error
            }),
        };
        area.add_css_class("sol-pane");
        inset(&area);
        let title = label(text!("linux.glow.name"));
        title.add_css_class("sol-name");
        area.append(&title);
        if value["ready"] != true {
            area.append(&label(text!("linux.glow.state.notready")));
            if value["online"] == true {
                let retry = button(text!("linux.glow.state.notready.retry"));
                retry.connect_clicked(move |_| {
                    glib::MainContext::default().spawn_local(async move {
                        action("retry").await;
                    });
                });
                area.append(&retry);
            }
        }
        area.append(&label(text!("linux.glow.settings.scene.heading")));
        let pair = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        pair.set_homogeneous(true);
        let stars = scene_option(text!("linux.glow.settings.scene.stars"), false);
        let garden = scene_option(text!("linux.glow.settings.scene.garden"), true);
        garden.set_group(Some(&stars));
        for (option, second) in [(stars, false), (garden, true)] {
            option.set_size_request(-1, 70);
            option.set_active(saved.garden == second);
            let choices = current.clone();
            option.connect_toggled(move |b| {
                if b.is_active() {
                    choices.change(0, |s| s.garden = second)
                }
            });
            pair.append(&option);
        }
        area.append(&pair);
        area.append(&current.errors[0]);
        area.append(&label(text!("linux.glow.settings.sensitivity.heading")));
        let slider = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.5, 8., 0.5);
        slider.set_draw_value(true);
        slider.set_digits(1);
        slider.set_value(saved.sensitivity.into());
        let reset = button(text!("linux.glow.settings.sensitivity.reset"));
        reset.set_visible(saved.sensitivity != 3.);
        let scale = slider.clone();
        reset.connect_clicked(move |_| scale.set_value(3.));
        area.append(&slider);
        area.append(&label(text!("linux.glow.settings.sensitivity.help")));
        area.append(&reset);
        area.append(&current.errors[1]);
        let choices = current.clone();
        let weak = reset.downgrade();
        slider.connect_value_changed(move |slider| {
            if let Some(reset) = weak.upgrade() {
                reset.set_visible(slider.value() != 3.);
            }
            choices.change(1, |s| s.sensitivity = slider.value() as f32);
        });
        area.append(&label(text!("linux.glow.settings.inputs.heading")));
        area.append(&label(text!("linux.glow.settings.mic.label")));
        let devices = gtk::ComboBoxText::new();
        devices.append(Some(""), text!("linux.glow.settings.mic.default"));
        area.append(&devices);
        area.append(&current.errors[2]);
        if let Some(old) = open.parent().and_downcast::<gtk::Box>() {
            old.remove(&open);
        }
        area.append(&open);
        let replay = button(text!("linux.glow.settings.guide.button"));
        let parent = window.downgrade();
        replay.connect_clicked(move |_| {
            if let Some(w) = parent.upgrade() {
                guide(&w)
            }
        });
        area.append(&replay);
        let Ok(Some(names)) = gtk::gio::spawn_blocking(solstone_linux::glow::glow_devices).await
        else {
            devices.set_visible(false);
            area.append(&label(text!("linux.glow.settings.mic.listfailed")));
            return;
        };
        for name in &names {
            devices.append(Some(name), name);
        }
        if let Some(name) = &saved.microphone
            && !names.contains(name)
        {
            devices.append(
                Some(name),
                &message!("linux.glow.settings.mic.selectedmissing","name"=>name.as_str()),
            );
        } else if names.is_empty() {
            area.append(&label(text!("linux.glow.settings.mic.none")));
        }
        devices.set_active_id(Some(saved.microphone.as_deref().unwrap_or("")));
        devices.connect_changed(move |c| {
            let selected = c
                .active_id()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string());
            current.change(2, |s| s.microphone = selected);
        });
    });
}
