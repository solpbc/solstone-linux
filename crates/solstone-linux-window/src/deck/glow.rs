// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::{Chrome, DeckState, ServiceReading, ServiceSnap, ShelfRow, ShelfWidgets, View};
use gtk::{glib, prelude::*};
use serde_json::Value;
use solstone_i18n::{message, text};
use solstone_linux::{glow::Settings, shell_model};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

const GLOW_CSS: &str = "
    .glow-guide {
        background-color: #FEFCF8;
        background-image: none;
        border: 1px solid #DFD2B8;
        border-radius: 18px;
        color: #1A1A1A;
    }
    .glow-guide-dark {
        background-color: #2B231C;
        background-image: none;
        border: 1px solid #514840;
        border-radius: 18px;
        color: #FCF3E4;
    }
    .glow-guide scrolledwindow.glow-guide-scroll,
    .glow-guide scrolledwindow.glow-guide-scroll viewport,
    .glow-guide-dark scrolledwindow.glow-guide-scroll,
    .glow-guide-dark scrolledwindow.glow-guide-scroll viewport {
        background: transparent;
        border: none;
    }
    .glow-guide-header { margin-bottom: 6px; }
    .glow-guide .glow-guide-title {
        font-size: 20px;
        font-weight: 700;
        line-height: 1.2;
        letter-spacing: -0.2px;
        color: #1A1A1A;
    }
    .glow-guide-dark .glow-guide-title {
        font-size: 20px;
        font-weight: 700;
        line-height: 1.2;
        letter-spacing: -0.2px;
        color: #FCF3E4;
    }
    .glow-guide .glow-guide-lead {
        font-size: 13.5px;
        font-weight: 400;
        line-height: 1.42;
        color: #5B5246;
        margin-bottom: 11px;
    }
    .glow-guide-dark .glow-guide-lead {
        font-size: 13.5px;
        font-weight: 400;
        line-height: 1.42;
        color: #D0C6B8;
        margin-bottom: 11px;
    }
    .glow-guide .glow-guide-footer {
        font-size: 12px;
        font-weight: 400;
        line-height: 1.38;
        color: #6E6453;
        margin-top: 10px;
    }
    .glow-guide-dark .glow-guide-footer {
        font-size: 12px;
        font-weight: 400;
        line-height: 1.38;
        color: #B0A699;
        margin-top: 10px;
    }
    button.glow-guide-pause,
    button.glow-guide-pause:hover,
    button.glow-guide-pause:active {
        background-color: transparent;
        background-image: none;
        border: none;
        border-radius: 999px;
        box-shadow: none;
        padding: 0;
        margin: -8px -8px -8px 0;
        min-width: 44px;
        min-height: 44px;
    }
    button.glow-guide-pause:focus { outline: none; box-shadow: none; }
    .glow-guide button.glow-guide-pause:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }
    .glow-guide-dark button.glow-guide-pause:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }
    .glow-guide .glow-guide-pause-disc {
        background-color: #F4EBD9;
        border: 1px solid #DFD2B8;
        border-radius: 999px;
        min-width: 26px;
        min-height: 26px;
    }
    .glow-guide-dark .glow-guide-pause-disc {
        background-color: #221C19;
        border: 1px solid #514840;
        border-radius: 999px;
        min-width: 26px;
        min-height: 26px;
    }
    .glow-guide button.glow-guide-pause:hover .glow-guide-pause-disc { border-color: #B06A1A; }
    .glow-guide-dark button.glow-guide-pause:hover .glow-guide-pause-disc { border-color: #F2A451; }
    .glow-guide button.glow-guide-tile,
    .glow-guide button.glow-guide-tile:active {
        background-color: #F4EBD9;
        background-image: none;
        border: 1.5px solid #ECE3D0;
        border-radius: 14px;
        box-shadow: none;
        padding: 6px 8px 9px;
        min-height: 44px;
        color: #1A1A1A;
    }
    .glow-guide button.glow-guide-tile:hover,
    .glow-guide button.glow-guide-tile.active,
    .glow-guide button.glow-guide-tile:checked,
    .glow-guide button.glow-guide-tile:checked:hover,
    .glow-guide button.glow-guide-tile:checked:active {
        background-color: #F4EBD9;
        background-image: none;
        border: 1.5px solid #B06A1A;
        border-radius: 14px;
        box-shadow: none;
        padding: 6px 8px 9px;
        min-height: 44px;
        color: #1A1A1A;
    }
    .glow-guide-dark button.glow-guide-tile,
    .glow-guide-dark button.glow-guide-tile:active {
        background-color: #221C19;
        background-image: none;
        border: 1.5px solid #403830;
        border-radius: 14px;
        box-shadow: none;
        padding: 6px 8px 9px;
        min-height: 44px;
        color: #FCF3E4;
    }
    .glow-guide-dark button.glow-guide-tile:hover,
    .glow-guide-dark button.glow-guide-tile.active,
    .glow-guide-dark button.glow-guide-tile:checked,
    .glow-guide-dark button.glow-guide-tile:checked:hover,
    .glow-guide-dark button.glow-guide-tile:checked:active {
        background-color: #221C19;
        background-image: none;
        border: 1.5px solid #F2A451;
        border-radius: 14px;
        box-shadow: none;
        padding: 6px 8px 9px;
        min-height: 44px;
        color: #FCF3E4;
    }
    button.glow-guide-tile:focus { outline: none; box-shadow: none; }
    .glow-guide button.glow-guide-tile:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }
    .glow-guide-dark button.glow-guide-tile:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }
    .glow-guide .glow-guide-tile-title { font-size: 13px; font-weight: 600; line-height: 1.2; color: #1A1A1A; }
    .glow-guide-dark .glow-guide-tile-title { font-size: 13px; font-weight: 600; line-height: 1.2; color: #FCF3E4; }
    .glow-guide .glow-guide-tile-caption { font-size: 12px; font-weight: 400; line-height: 1.28; color: #5B5246; }
    .glow-guide-dark .glow-guide-tile-caption { font-size: 12px; font-weight: 400; line-height: 1.28; color: #D0C6B8; }
    .glow-guide label.sol-ink { color: #1A1A1A; }
    .glow-guide-dark label.sol-ink { color: #FCF3E4; }
    button.glow-accept {
        background-color: #E8913A;
        background-image: none;
        border: none;
        box-shadow: none;
        color: #1A1A1A;
        border-radius: 999px;
        padding: 10px 24px;
        min-width: 120px;
        min-height: 44px;
        font-size: 15.5px;
        font-weight: 600;
    }
    button.glow-accept:hover,
    button.glow-accept:active {
        background-color: #DB8330;
        background-image: none;
        border: none;
        box-shadow: none;
        color: #1A1A1A;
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

const GLOW_OFF_TAB_POLL_INTERVAL: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
struct GlowPollContext {
    bus_owner: Option<String>,
    durable: String,
    mark_key: Option<String>,
}

#[derive(Default)]
struct GlowPollState {
    last_polled: Option<Instant>,
    last_ctx: Option<GlowPollContext>,
    was_offline: bool,
    generation: u64,
}

impl GlowPollState {
    fn reset_not_answering(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.last_polled = None;
        self.last_ctx = None;
        self.was_offline = false;
    }

    /// Updates `was_offline` on every answering tick so short `online -> offline -> online`
    /// transitions (< 30 s) are never missed, and returns whether a Glow status poll is due.
    fn should_poll(
        &mut self,
        answering: bool,
        on_glow_tab: bool,
        force_poll: bool,
        cur_ctx: &GlowPollContext,
        offline: bool,
        now: Instant,
    ) -> bool {
        if !answering {
            self.reset_not_answering();
            return false;
        }
        let became_online = std::mem::replace(&mut self.was_offline, offline) && !offline;
        if on_glow_tab || force_poll || became_online {
            return true;
        }
        let (Some(prev_at), Some(prev_ctx)) = (self.last_polled, self.last_ctx.as_ref()) else {
            return true;
        };
        if prev_ctx != cur_ctx {
            return true;
        }
        now.saturating_duration_since(prev_at) >= GLOW_OFF_TAB_POLL_INTERVAL
    }

    fn finish_poll(&mut self, generation: u64, ctx: GlowPollContext, now: Instant) -> bool {
        if self.generation != generation {
            return false;
        }
        self.last_polled = Some(now);
        self.last_ctx = Some(ctx);
        true
    }
}

pub(super) struct Panel {
    open: gtk::Button,
    page: gtk::ScrolledWindow,
    notice_pill: gtk::Box,
    /// Stands in the pill when the glow page knows what is wrong.
    pub(super) fix: gtk::Button,
    obstacle: RefCell<Option<String>>,
    notice: gtk::Label,
    enabled: Rc<Cell<bool>>,
    ready: Cell<bool>,
    loading: Cell<bool>,
    force_poll: Rc<Cell<bool>>,
    poll: RefCell<GlowPollState>,
    failures: Failures,
}

async fn action(request: &str) -> Option<String> {
    let client = crate::dbus_session::session_client().await.ok()?;
    let reply = crate::dbus_session::note_result(&client, client.glow(request).await).ok()?;
    (!reply.is_empty()).then_some(reply)
}
async fn status() -> Option<Value> {
    serde_json::from_str(&action("status").await?).ok()
}

/// What keeps glow from opening on this computer, and the command that fixes it.
fn obstacle(value: &Value) -> Option<&str> {
    value["obstacle"].as_str()
}

/// The header button's words when glow can't open on this computer.
fn fix_label(value: &Value) -> &'static str {
    if value["lock"] == true {
        text!("linux.glow.state.nolock")
    } else {
        text!("linux.glow.state.cantopenhere")
    }
}

fn label(content: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(content));
    crate::format::wrap_label(&label);
    label.set_xalign(0.);
    label.add_css_class("sol-ink");
    label
}

fn faint_label(content: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(content));
    crate::format::wrap_label(&label);
    label.set_xalign(0.);
    label.add_css_class("sol-faint");
    label
}

fn error_label(content: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(content));
    crate::format::wrap_label(&label);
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
        format!("{}×", shell_model::decimal(f64::from(tenths) / 10.0, 1))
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
    crate::format::wrap_label(&title);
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

pub(super) fn rounded_rect(context: &gtk::cairo::Context, width: f64, height: f64, radius: f64) {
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
        let fix = action_button(text!("linux.glow.state.cantopenhere"));
        if let Some(label) = fix.child().and_downcast::<gtk::Label>() {
            crate::format::wrap_label(&label);
            label.set_max_width_chars(32);
        }
        fix.set_visible(false);
        notice_pill.append(&fix);
        chrome.header_extra.append(&notice_pill);
        let enabled = Rc::new(Cell::new(false));
        let force_poll = Rc::new(Cell::new(false));
        let error_pill = notice_pill.clone();
        let error_label = notice.clone();
        let error_fix = fix.clone();
        let open_force_poll = Rc::clone(&force_poll);
        open.connect_clicked(move |_| {
            let error_pill = error_pill.clone();
            let error_label = error_label.clone();
            let error_fix = error_fix.clone();
            let open_force_poll = Rc::clone(&open_force_poll);
            glib::MainContext::default().spawn_local(async move {
                let _guard = SETTINGS.lock().await;
                if action("open").await.is_none() {
                    error_fix.set_visible(false);
                    error_label.set_visible(true);
                    set_notice(
                        &error_pill,
                        &error_label,
                        Some(text!("linux.glow.state.openfailed")),
                    );
                }
                open_force_poll.set(true);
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
            fix,
            obstacle: RefCell::default(),
            page,
            enabled,
            ready: false.into(),
            loading: false.into(),
            force_poll,
            poll: RefCell::new(GlowPollState::default()),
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

pub(super) fn refresh(state: &Rc<DeckState>, view: &View, snap: &ServiceSnap) {
    let answering = snap.reading == ServiceReading::Answering;
    let panel = &state.ui.glow;
    if !answering {
        panel.poll.borrow_mut().reset_not_answering();
        let had_enabled = panel.enabled.replace(false);
        let had_ready = panel.ready.replace(false);
        if had_enabled || had_ready {
            if state.row.get() == ShelfRow::Glow {
                super::show_shelf_row(state, ShelfRow::Home);
            }
            panel.layout(state.row.get(), &state.ui.shelf_rows);
        }
        set_notice(&panel.notice_pill, &panel.notice, None);
        return;
    }

    let cur_ctx = GlowPollContext {
        bus_owner: snap.bus_owner.clone(),
        durable: snap.durable.clone(),
        mark_key: snap.mark.as_ref().map(|m| format!("{m:?}")),
    };
    let now = Instant::now();
    let on_glow_tab = state.row.get() == ShelfRow::Glow;
    let (should_poll, generation) = {
        let mut poll = panel.poll.borrow_mut();
        let should = poll.should_poll(
            answering,
            on_glow_tab,
            panel.force_poll.get(),
            &cur_ctx,
            view.offline,
            now,
        );
        (should, poll.generation)
    };
    if !should_poll {
        return;
    }
    if panel.loading.replace(true) {
        return;
    }
    panel.force_poll.set(false);
    let state = state.clone();
    glib::MainContext::default().spawn_local(async move {
        let value = status().await;
        let panel = &state.ui.glow;
        panel.loading.set(false);
        if !panel
            .poll
            .borrow_mut()
            .finish_poll(generation, cur_ctx, Instant::now())
        {
            return;
        }
        panel.enabled.set(value.is_some());
        let ready = value.as_ref().is_some_and(|v| v["ready"] == true);
        let obstacle = value.as_ref().and_then(obstacle).map(str::to_owned);
        if let Some(value) = &value {
            panel.fix.set_label(fix_label(value));
        }
        panel.fix.set_visible(obstacle.is_some());
        panel.notice.set_visible(obstacle.is_none());
        let changed = panel.ready.replace(ready) != ready
            || panel.obstacle.replace(obstacle.clone()) != obstacle;
        if changed && state.row.get() == ShelfRow::Glow {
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
        if value["busy"] == true {
            // Nothing to say yet. Ask again until it has settled.
            panel.force_poll.set(true);
            set_notice(&panel.notice_pill, &panel.notice, None);
        } else if value["failed"] == true {
            if obstacle.is_some() && value["full"] != true && value["storage"] != true {
                panel.notice_pill.set_visible(true);
            } else {
                panel.fix.set_visible(false);
                panel.notice.set_visible(true);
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
            }
        } else if value["ready"] == true {
            set_notice(&panel.notice_pill, &panel.notice, None);
        }
    });
}

fn guide(window: &gtk::ApplicationWindow) {
    super::glow_guide::present_replay(window);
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
        if let Some(obstacle) = obstacle(&value) {
            let obstacle = label(obstacle);
            obstacle.set_selectable(true);
            area.append(&obstacle);
        }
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
    fn the_header_button_says_when_the_screen_lock_is_the_reason() {
        let said = |value| fix_label(&value);
        assert_eq!(
            said(serde_json::json!({"lock": true})),
            text!("linux.glow.state.nolock")
        );
        for other in [serde_json::json!({"lock": false}), serde_json::json!({})] {
            assert_eq!(said(other), text!("linux.glow.state.cantopenhere"));
        }
    }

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

    #[test]
    fn should_poll_glow_throttles_off_tab_and_wakes_on_transitions() {
        let t0 = Instant::now();
        let base = GlowPollContext {
            bus_owner: Some(":1.10".into()),
            durable: "confirmed".into(),
            mark_key: Some("mark-a".into()),
        };
        let mut poll = GlowPollState::default();

        // Never poll while daemon is not answering.
        assert!(!poll.should_poll(false, true, true, &base, false, t0));

        // First answering poll runs immediately even off the Glow tab.
        assert!(poll.should_poll(true, false, false, &base, false, t0));
        let gen0 = poll.generation;
        assert!(poll.finish_poll(gen0, base.clone(), t0));

        // Off-tab unchanged within 30 s is skipped.
        assert!(!poll.should_poll(
            true,
            false,
            false,
            &base,
            false,
            t0 + Duration::from_secs(29),
        ));

        // At 30 s elapsed off-tab, poll resumes.
        assert!(poll.should_poll(
            true,
            false,
            false,
            &base,
            false,
            t0 + Duration::from_secs(30),
        ));
        assert!(poll.finish_poll(gen0, base.clone(), t0 + Duration::from_secs(30)));

        // On Glow tab or after open action, poll immediately.
        assert!(poll.should_poll(
            true,
            true,
            false,
            &base,
            false,
            t0 + Duration::from_secs(32),
        ));
        assert!(poll.should_poll(
            true,
            false,
            true,
            &base,
            false,
            t0 + Duration::from_secs(32),
        ));

        // Bus owner, durable, or mark change wakes immediately.
        let mut new_owner = base.clone();
        new_owner.bus_owner = Some(":1.11".into());
        assert!(poll.should_poll(
            true,
            false,
            false,
            &new_owner,
            false,
            t0 + Duration::from_secs(32),
        ));
        let mut new_durable = base.clone();
        new_durable.durable = "unpaired".into();
        assert!(poll.should_poll(
            true,
            false,
            false,
            &new_durable,
            false,
            t0 + Duration::from_secs(32),
        ));
        let mut new_mark = base.clone();
        new_mark.mark_key = Some("mark-b".into());
        assert!(poll.should_poll(
            true,
            false,
            false,
            &new_mark,
            false,
            t0 + Duration::from_secs(32),
        ));

        // Stateful short online -> offline -> online transition (< 30 s) wakes on reconnect
        // even though the intermediate offline tick was throttled and did not run finish_poll.
        assert!(!poll.should_poll(
            true,
            false,
            false,
            &base,
            true,
            t0 + Duration::from_secs(32),
        ));
        assert!(poll.should_poll(
            true,
            false,
            false,
            &base,
            false,
            t0 + Duration::from_secs(34),
        ));

        // In-flight completion after !answering reset is rejected by generation check.
        let in_flight_gen = poll.generation;
        poll.reset_not_answering();
        assert!(!poll.finish_poll(in_flight_gen, base.clone(), t0 + Duration::from_secs(35)));
        assert!(poll.last_polled.is_none());
        assert!(poll.last_ctx.is_none());
    }
}
