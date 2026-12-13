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

const GLOW_CSS: &str = "
    .glow-guide {
        background-color: #FEFCF8;
        background-image: none;
        border: 1px solid #E2D7BF;
    }
    .glow-guide-dark {
        background-color: #2B231C;
        background-image: none;
        border: 1px solid #514840;
    }
    .glow-guide label.sol-ink { color: #1A1A1A; }
    .glow-guide-dark label.sol-ink { color: #FCF3E4; }
    button.glow-accept,
    button.glow-accept:hover,
    button.glow-accept:active {
        background-color: #E8913A;
        background-image: none;
        border: none;
        box-shadow: none;
        color: #1A1A1A;
        border-radius: 22px;
        padding: 10px 24px;
        font-weight: 700;
    }
    button.glow-accept:focus { outline: none; box-shadow: none; }
    .glow-guide button.glow-accept:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }
    .glow-guide-dark button.glow-accept:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }

    .glow-header-notice {
        background-color: #FEFCF8;
        background-image: none;
        border: 1px solid #E2D7BF;
        border-radius: 12px;
        padding: 5px 10px;
    }
    window.sol-dark .glow-header-notice {
        background-color: #2B231C;
        border-color: #514840;
    }

    .glow-heading {
        font-size: 14px;
        font-weight: 700;
        margin-top: 4px;
    }
    .glow-readout {
        font-feature-settings: \"tnum\";
        font-weight: 600;
        min-width: 36px;
    }

    button.glow-scene,
    button.glow-scene:hover,
    button.glow-scene:active,
    button.glow-scene:checked,
    button.glow-scene:checked:hover,
    button.glow-scene:checked:active {
        background-color: #FEFCF8;
        background-image: none;
        box-shadow: none;
        border: 1px solid #E2D7BF;
        border-radius: 12px;
        padding: 8px;
        color: #1A1A1A;
    }
    button.glow-scene:checked,
    button.glow-scene:checked:hover,
    button.glow-scene:checked:active {
        border: 2px solid #B06A1A;
        padding: 7px;
    }
    window.sol-dark button.glow-scene,
    window.sol-dark button.glow-scene:hover,
    window.sol-dark button.glow-scene:active,
    window.sol-dark button.glow-scene:checked,
    window.sol-dark button.glow-scene:checked:hover,
    window.sol-dark button.glow-scene:checked:active {
        background-color: #2B231C;
        background-image: none;
        box-shadow: none;
        border-color: #514840;
        color: #FCF3E4;
    }
    window.sol-dark button.glow-scene:checked,
    window.sol-dark button.glow-scene:checked:hover,
    window.sol-dark button.glow-scene:checked:active {
        border: 2px solid #F2A451;
        padding: 7px;
    }
    button.glow-scene:focus { outline: none; box-shadow: none; }
    button.glow-scene:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }
    window.sol-dark button.glow-scene:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }
    button.glow-scene label.glow-scene-label { color: #1A1A1A; font-weight: 500; }
    window.sol-dark button.glow-scene label.glow-scene-label { color: #FCF3E4; }
    button.glow-scene image.glow-check { color: #B06A1A; }
    window.sol-dark button.glow-scene image.glow-check { color: #F2A451; }

    scale.glow-slider { padding: 8px 0; }
    scale.glow-slider:focus,
    scale.glow-slider:focus trough,
    scale.glow-slider:focus slider {
        outline: none;
        box-shadow: none;
    }
    scale.glow-slider trough,
    scale.glow-slider:backdrop trough {
        background-color: #E2D7BF;
        background-image: none;
        border: none;
        border-radius: 999px;
        box-shadow: none;
        min-height: 4px;
    }
    window.sol-dark scale.glow-slider trough,
    window.sol-dark scale.glow-slider:backdrop trough {
        background-color: #514840;
    }
    scale.glow-slider highlight,
    scale.glow-slider:backdrop highlight {
        background-color: #B06A1A;
        background-image: none;
        border: none;
        border-radius: 999px;
        box-shadow: none;
        min-height: 4px;
    }
    window.sol-dark scale.glow-slider highlight,
    window.sol-dark scale.glow-slider:backdrop highlight {
        background-color: #F2A451;
    }
    scale.glow-slider slider,
    scale.glow-slider slider:hover,
    scale.glow-slider slider:active,
    scale.glow-slider:backdrop slider {
        background-color: #FEFCF8;
        background-image: none;
        border: 2px solid #B06A1A;
        border-radius: 50%;
        box-shadow: none;
        min-width: 18px;
        min-height: 18px;
        margin: -7px 0;
    }
    window.sol-dark scale.glow-slider slider,
    window.sol-dark scale.glow-slider slider:hover,
    window.sol-dark scale.glow-slider slider:active,
    window.sol-dark scale.glow-slider:backdrop slider {
        background-color: #2B231C;
        border-color: #F2A451;
    }
    scale.glow-slider:focus-visible slider {
        outline: 2px solid #B06A1A;
        outline-offset: 2px;
    }
    window.sol-dark scale.glow-slider:focus-visible slider {
        outline-color: #F2A451;
    }
";

pub(super) struct Panel {
    open: gtk::Button,
    page: gtk::ScrolledWindow,
    notice_pill: gtk::Box,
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

fn faint_label(content: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(content));
    label.set_wrap(true);
    label.set_xalign(0.);
    label.add_css_class("sol-faint");
    label
}

fn error_label(content: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(content));
    label.set_wrap(true);
    label.set_xalign(0.);
    label.add_css_class("sol-attn");
    label
}

fn heading(content: &str) -> gtk::Label {
    let label = label(content);
    label.add_css_class("glow-heading");
    label
}

fn action_button(content: &str) -> gtk::Button {
    let button = gtk::Button::with_label(content);
    button.add_css_class("sol-action");
    button.set_halign(gtk::Align::Start);
    button
}

fn set_notice(pill: &gtk::Box, label: &gtk::Label, message: Option<&str>) {
    if let Some(content) = message {
        label.set_label(content);
        pill.set_visible(true);
    } else {
        pill.set_visible(false);
    }
}

fn sensitivity_tenths(value: f64) -> i32 {
    (value.clamp(0.5, 8.0) * 10.0).round() as i32
}

fn is_default_sensitivity(value: f64) -> bool {
    sensitivity_tenths(value) == 30
}

fn format_sensitivity(value: f64) -> String {
    let tenths = sensitivity_tenths(value);
    if tenths % 10 == 0 {
        format!("{}×", tenths / 10)
    } else {
        format!("{}.{}×", tenths / 10, tenths % 10)
    }
}

fn rounded_sensitivity(value: f64) -> f32 {
    sensitivity_tenths(value) as f32 / 10.0
}

fn sensitivity_control(title_text: &str) -> (gtk::Label, gtk::Scale, gtk::Label) {
    let interface = r#"<interface>
      <object class="GtkLabel" id="title"/>
      <object class="GtkLabel" id="readout"/>
      <object class="GtkScale" id="slider">
        <accessibility>
          <relation name="labelled-by">title</relation>
          <relation name="described-by">readout</relation>
        </accessibility>
      </object>
    </interface>"#;
    let builder = gtk::Builder::from_string(interface);
    let title: gtk::Label = builder
        .object("title")
        .expect("sensitivity interface names its title");
    let readout: gtk::Label = builder
        .object("readout")
        .expect("sensitivity interface names its readout");
    let slider: gtk::Scale = builder
        .object("slider")
        .expect("sensitivity interface names its slider");
    title.set_label(title_text);
    title.set_wrap(true);
    title.set_xalign(0.);
    title.add_css_class("sol-ink");
    title.add_css_class("glow-heading");
    let adjustment = gtk::Adjustment::new(3.0, 0.5, 8.0, 0.5, 0.5, 0.0);
    slider.set_adjustment(&adjustment);
    slider.set_orientation(gtk::Orientation::Horizontal);
    (title, slider, readout)
}

fn decode_preview(bytes: &[u8]) -> Option<gtk::gdk_pixbuf::Pixbuf> {
    let loader = gtk::gdk_pixbuf::PixbufLoader::with_mime_type("image/png").ok()?;
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    loader.pixbuf()
}

fn rounded_rect(context: &gtk::cairo::Context, width: f64, height: f64, radius: f64) {
    let r = radius.min(width / 2.).min(height / 2.);
    let pi = std::f64::consts::PI;
    context.new_sub_path();
    context.arc(width - r, r, r, -pi / 2., 0.);
    context.arc(width - r, height - r, r, 0., pi / 2.);
    context.arc(r, height - r, r, pi / 2., pi);
    context.arc(r, r, r, pi, 1.5 * pi);
    context.close_path();
}

impl Panel {
    pub fn mount(window: &gtk::ApplicationWindow, chrome: &Chrome) -> Self {
        let css = gtk::CssProvider::new();
        css.load_from_data(GLOW_CSS);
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
        page.add_css_class("sol-page");
        chrome.body.append(&page);
        let open = action_button(text!("linux.glow.menu.item"));
        open.set_tooltip_text(Some(text!("linux.glow.home.action.hint.desktop")));
        let notice_pill = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        notice_pill.add_css_class("glow-header-notice");
        notice_pill.set_visible(false);
        let notice = error_label("");
        notice.set_max_width_chars(32);
        notice_pill.append(&notice);
        chrome.header_extra.append(&notice_pill);
        let enabled = Rc::new(Cell::new(false));
        let error_pill = notice_pill.clone();
        let error_label = notice.clone();
        open.connect_clicked(move |_| {
            let error_pill = error_pill.clone();
            let error_label = error_label.clone();
            glib::MainContext::default().spawn_local(async move {
                let _guard = SETTINGS.lock().await;
                if action("open").await.is_none() {
                    set_notice(
                        &error_pill,
                        &error_label,
                        Some(text!("linux.glow.state.openfailed")),
                    );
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
            notice_pill,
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
            set_notice(&panel.notice_pill, &panel.notice, None);
            return;
        };
        if value["failed"] == true {
            set_notice(
                &panel.notice_pill,
                &panel.notice,
                Some(if value["full"] == true {
                    text!("linux.glow.state.savefailed.storagefull")
                } else if value["storage"] == true {
                    text!("linux.glow.state.savefailed.generic")
                } else {
                    text!("linux.glow.state.openfailed")
                }),
            );
        } else if value["conflict"] == true {
            set_notice(
                &panel.notice_pill,
                &panel.notice,
                Some(text!("linux.glow.state.sendconflict")),
            );
        } else if value["ready"] == true {
            set_notice(&panel.notice_pill, &panel.notice, None);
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
    title.add_css_class("sol-display");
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
    let dark = window.has_css_class("sol-dark");
    dialog.add_css_class(if dark {
        "glow-guide-dark"
    } else {
        "glow-guide"
    });
    let accept = gtk::Button::with_label(text!("linux.glow.guide.desktop.cta"));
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
    let card = gtk::Box::new(gtk::Orientation::Vertical, 7);
    let preview = decode_preview(if garden {
        include_bytes!("../../assets/glow-garden.png")
    } else {
        include_bytes!("../../assets/glow-stars.png")
    });
    let picture = gtk::DrawingArea::new();
    picture.set_content_height(96);
    picture.set_draw_func(move |_, context, width, height| {
        let w = f64::from(width);
        let h = f64::from(height);
        if w <= 0. || h <= 0. {
            return;
        }
        rounded_rect(context, w, h, 8.);
        context.clip();
        if let Some(pixbuf) = &preview {
            let pw = f64::from(pixbuf.width());
            let ph = f64::from(pixbuf.height());
            if pw > 0. && ph > 0. {
                let scale = (w / pw).max(h / ph);
                let dx = (w - pw * scale) / 2.;
                let dy = (h - ph * scale) / 2.;
                context.translate(dx, dy);
                context.scale(scale, scale);
                context.set_source_pixbuf(pixbuf, 0., 0.);
                context.source().set_filter(gtk::cairo::Filter::Bilinear);
                let _ = context.paint();
                return;
            }
        }
        context.set_source_rgb(0.996, 0.988, 0.969);
        context.rectangle(0., 0., w / 2., h);
        let _ = context.fill();
        context.set_source_rgb(0.01, 0.025, 0.055);
        context.rectangle(w / 2., 0., w / 2., h);
        let _ = context.fill();
    });
    card.append(&picture);
    let caption = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let caption_label = gtk::Label::new(Some(name));
    caption_label.add_css_class("glow-scene-label");
    caption_label.set_xalign(0.);
    caption_label.set_hexpand(true);
    caption.append(&caption_label);
    let check = gtk::Image::from_icon_name("object-select-symbolic");
    check.add_css_class("glow-check");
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
    area.add_css_class("sol-pane");
    area.add_css_class("sol-flush");
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.set_valign(gtk::Align::Fill);
    page.set_child(Some(&area));
    let window = state.ui.window.clone();
    glib::MainContext::default().spawn_local(async move {
        let guard = SETTINGS.lock().await;
        let Some(value) = status().await else { return };
        drop(guard);
        if area.parent().is_none() {
            return;
        }
        let title = label(text!("linux.glow.name"));
        title.add_css_class("sol-name");
        title.add_css_class("sol-display");
        area.append(&title);
        let Ok(saved) = serde_json::from_value::<Settings>(value["settings"].clone()) else {
            area.append(&error_label(text!("linux.glow.state.openfailed")));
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
                let error = error_label(text!("linux.glow.settings.savefailed"));
                error.set_visible(visible[field]);
                error
            }),
        };
        if value["ready"] != true {
            area.append(&label(text!("linux.glow.state.notready")));
            if value["online"] == true {
                let retry = action_button(text!("linux.glow.state.notready.retry"));
                retry.connect_clicked(move |_| {
                    glib::MainContext::default().spawn_local(async move {
                        action("retry").await;
                    });
                });
                area.append(&retry);
            }
        }
        area.append(&heading(text!("linux.glow.settings.scene.heading")));
        let pair = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        pair.set_homogeneous(true);
        let stars = scene_option(text!("linux.glow.settings.scene.stars"), false);
        let garden = scene_option(text!("linux.glow.settings.scene.garden"), true);
        garden.set_group(Some(&stars));
        for (option, second) in [(stars, false), (garden, true)] {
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
        let (sensitivity_heading, slider, readout) =
            sensitivity_control(text!("linux.glow.settings.sensitivity.heading"));
        area.append(&sensitivity_heading);
        let initial_value = f64::from(saved.sensitivity);
        let initial_text = format_sensitivity(initial_value);
        let sensitivity_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        slider.add_css_class("glow-slider");
        slider.set_draw_value(false);
        slider.set_round_digits(1);
        slider.set_hexpand(true);
        slider.set_value(initial_value);
        readout.set_label(&initial_text);
        readout.add_css_class("sol-ink");
        readout.add_css_class("glow-readout");
        readout.set_halign(gtk::Align::End);
        sensitivity_row.append(&slider);
        sensitivity_row.append(&readout);
        let reset = action_button(text!("linux.glow.settings.sensitivity.reset"));
        reset.set_visible(!is_default_sensitivity(initial_value));
        let scale = slider.clone();
        reset.connect_clicked(move |_| scale.set_value(3.));
        area.append(&sensitivity_row);
        area.append(&faint_label(text!("linux.glow.settings.sensitivity.help")));
        area.append(&reset);
        area.append(&current.errors[1]);
        let choices = current.clone();
        let weak_reset = reset.downgrade();
        let weak_readout = readout.downgrade();
        slider.connect_value_changed(move |slider| {
            let val = slider.value();
            let formatted = format_sensitivity(val);
            if let Some(readout) = weak_readout.upgrade() {
                readout.set_label(&formatted);
            }
            if let Some(reset) = weak_reset.upgrade() {
                reset.set_visible(!is_default_sensitivity(val));
            }
            choices.change(1, |s| s.sensitivity = rounded_sensitivity(val));
        });
        area.append(&heading(text!("linux.glow.settings.inputs.heading")));
        let inputs = gtk::Box::new(gtk::Orientation::Vertical, 8);
        inputs.append(&label(text!("linux.glow.settings.mic.label")));
        let devices = gtk::ComboBoxText::new();
        devices.append(Some(""), text!("linux.glow.settings.mic.default"));
        inputs.append(&devices);
        let input_status = gtk::Box::new(gtk::Orientation::Vertical, 6);
        input_status.set_visible(false);
        inputs.append(&input_status);
        inputs.append(&current.errors[2]);
        area.append(&inputs);
        if let Some(old) = open.parent().and_downcast::<gtk::Box>() {
            old.remove(&open);
        }
        area.append(&open);
        let replay = action_button(text!("linux.glow.settings.guide.button"));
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
            input_status.append(&error_label(text!("linux.glow.settings.mic.listfailed")));
            input_status.set_visible(true);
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
            input_status.append(&faint_label(text!("linux.glow.settings.mic.none")));
            input_status.set_visible(true);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sensitivity_rounding_and_default_predicate_stay_in_lockstep() {
        for value in [3.0, 3.04, 2.96] {
            assert_eq!(sensitivity_tenths(value), 30);
            assert!(is_default_sensitivity(value));
            assert_eq!(format_sensitivity(value), "3×");
            assert_eq!(rounded_sensitivity(value), 3.0);
        }
        for (value, tenths, formatted, rounded) in [
            (0.5, 5, "0.5×", 0.5),
            (3.06, 31, "3.1×", 3.1),
            (3.5, 35, "3.5×", 3.5),
            (4.0, 40, "4×", 4.0),
            (8.0, 80, "8×", 8.0),
            (0.0, 5, "0.5×", 0.5),
            (12.0, 80, "8×", 8.0),
        ] {
            assert_eq!(sensitivity_tenths(value), tenths);
            assert!(!is_default_sensitivity(value));
            assert_eq!(format_sensitivity(value), formatted);
            assert_eq!(rounded_sensitivity(value), rounded);
        }
    }
}
