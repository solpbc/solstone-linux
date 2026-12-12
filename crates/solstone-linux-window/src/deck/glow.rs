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
    enabled: Cell<bool>,
    ready: Cell<bool>,
    loading: Cell<bool>,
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
        let page = gtk::ScrolledWindow::builder()
            .hexpand(true)
            .vexpand(true)
            .visible(false)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        chrome.body.append(&page);
        let open = button(text!("linux.glow.name"));
        open.add_css_class("pill");
        open.set_tooltip_text(Some(text!("linux.glow.home.action.hint.desktop")));
        open.set_visible(false);
        let notice = label("");
        notice.set_visible(false);
        notice.set_max_width_chars(32);
        chrome.header_extra.append(&notice);
        chrome.header_extra.append(&open);
        let parent = window.downgrade();
        let error = notice.clone();
        open.connect_clicked(move |_| {
            let Some(parent) = parent.upgrade() else {
                return;
            };
            let error = error.clone();
            glib::MainContext::default().spawn_local(async move {
                let Some(v) = status().await else { return };
                if v["ready"] != true {
                    error.set_label(text!("linux.glow.state.notready"));
                    error.set_visible(true);
                    return;
                }
                if v["settings"]["guided"] == true {
                    if action("open").await.is_none() {
                        error.set_label(text!("linux.glow.state.openfailed"));
                        error.set_visible(true);
                    }
                } else {
                    guide(&parent, v["settings"].clone(), true);
                }
            });
        });
        let key = gtk::EventControllerKey::new();
        let trigger = open.clone();
        key.connect_key_pressed(move |_, k, _, m| {
            if k == gtk::gdk::Key::g
                && m.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                && trigger.is_visible()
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
            enabled: false.into(),
            ready: false.into(),
            loading: false.into(),
        }
    }

    pub fn layout(&self, row: ShelfRow, shelf: &[ShelfWidgets]) {
        self.open
            .set_visible(self.enabled.get() && self.ready.get() && row == ShelfRow::Home);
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
        if value["tray"] == true {
            panel.open.emit_clicked();
        }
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

fn guide(window: &gtk::ApplicationWindow, mut settings: Value, launch: bool) {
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
    settings["guided"] = true.into();
    dialog.add_button(
        text!("linux.glow.guide.desktop.cta"),
        gtk::ResponseType::Accept,
    );
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.connect_response(move |d, reply| {
        d.close();
        if reply == gtk::ResponseType::Accept && launch {
            let settings = settings.to_string();
            glib::MainContext::default().spawn_local(async move {
                if action(&settings).await.is_some() {
                    action("open").await;
                }
            });
        }
    });
    dialog.present();
}

fn inset(area: &gtk::Box) {
    area.set_margin_top(24);
    area.set_margin_bottom(24);
    area.set_margin_start(24);
    area.set_margin_end(24);
    area.set_spacing(14);
}

type Choices = Rc<RefCell<Settings>>;
fn change(settings: &Choices, edit: impl FnOnce(&mut Settings)) {
    edit(&mut settings.borrow_mut());
    let current = settings.clone();
    glib::MainContext::default().spawn_local(async move {
        let Ok(client) = ControlClient::session().await else {
            return;
        };
        let Ok(body) = serde_json::to_string(&*current.borrow()) else {
            return;
        };
        let _ = client.glow(&body).await;
    });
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
    let caption = gtk::Label::new(Some(name));
    card.append(&caption);
    button.set_child(Some(&card));
    button.connect_toggled(move |b| {
        if b.is_active() {
            b.add_css_class("suggested-action");
        } else {
            b.remove_css_class("suggested-action");
        }
    });
    button
}

pub(super) fn settings(state: &Rc<DeckState>) {
    let page = state.ui.glow.page.clone();
    page.set_child(None::<&gtk::Widget>);
    let window = state.ui.window.clone();
    glib::MainContext::default().spawn_local(async move {
        let Some(value) = status().await else { return };
        let Ok(saved) = serde_json::from_value::<Settings>(value["settings"].clone()) else {
            return;
        };
        let current = Rc::new(RefCell::new(saved.clone()));
        let area = gtk::Box::new(gtk::Orientation::Vertical, 14);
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
                    change(&choices, |s| s.garden = second)
                }
            });
            pair.append(&option);
        }
        area.append(&pair);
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
        let choices = current.clone();
        let weak = reset.downgrade();
        slider.connect_value_changed(move |slider| {
            if let Some(reset) = weak.upgrade() {
                reset.set_visible(slider.value() != 3.);
            }
            change(&choices, |s| s.sensitivity = slider.value() as f32);
        });
        area.append(&label(text!("linux.glow.settings.inputs.heading")));
        area.append(&label(text!("linux.glow.settings.mic.label")));
        let devices = gtk::ComboBoxText::new();
        devices.append(Some(""), text!("linux.glow.settings.mic.default"));
        area.append(&devices);
        let replay = button(text!("linux.glow.settings.guide.button"));
        let parent = window.downgrade();
        replay.connect_clicked(move |_| {
            if let Some(w) = parent.upgrade() {
                guide(&w, Value::Null, false)
            }
        });
        area.append(&replay);
        page.set_child(Some(&area));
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
            change(&current, |s| s.microphone = selected);
        });
    });
}
