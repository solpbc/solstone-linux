// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The window's ground: one sun-arc paint to the top edge, the desktop's own
//! buttons over that paint, and an inset shelf. There is no header band and no
//! backdrop blur.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::Duration;

thread_local! {
    static FRAME_HOLD: Cell<bool> = const { Cell::new(false) };
}

/// While this is set, a requested frame file waits. The deck releases it once
/// the service has answered, so a shot is not the unread `checking…` paint.
pub(crate) fn set_frame_hold(hold: bool) {
    FRAME_HOLD.with(|cell| cell.set(hold));
}

fn frame_held() -> bool {
    FRAME_HOLD.with(|cell| cell.get())
}

use crate::night::{Night, Sky};
use gtk::cairo::{self, ImageSurface};
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use solstone_linux::sun_arc::{self, Appearance, ClockSample, Date, Glow, Rgb, SunTimes};

const MARK_SVG: &str = include_str!("../assets/mark.svg");
pub const SHELF_WIDTH: i32 = 186;
pub const INSET: i32 = 8;
pub const HEADER_HEIGHT: i32 = 46;

const PLAIN_LIGHT: Rgb = Rgb {
    r: 0xFC,
    g: 0xF3,
    b: 0xE4,
};
const PLAIN_DARK: Rgb = Rgb {
    r: 0x1A,
    g: 0x17,
    b: 0x14,
};

fn plain_ground_rgb(appearance: Appearance) -> Rgb {
    match appearance {
        Appearance::Light => PLAIN_LIGHT,
        Appearance::Dark => PLAIN_DARK,
    }
}

/// Toggle between the calm plain paper ground (Welcome / Welcome-origin Connect)
/// and the live sun-arc backdrop (Home and app surfaces).
#[derive(Clone)]
pub struct GroundControl {
    paint: Rc<Paint>,
}

impl GroundControl {
    pub fn set_plain(&self, plain: bool) {
        if self.paint.plain_ground.replace(plain) != plain {
            refresh(&self.paint);
        }
    }
}

/// The shelf, the deck body, and the slot beside the window buttons.
pub struct Chrome {
    pub root: gtk::Widget,
    pub shelf: gtk::Box,
    pub body: gtk::Box,
    pub header_extra: gtk::Box,
    pub ground: GroundControl,
}

const PORTAL_APPEARANCE_NS: &str = "org.freedesktop.appearance";
const PORTAL_COLOR_SCHEME_KEY: &str = "color-scheme";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PortalInit {
    Idle,
    Connecting,
    Ready,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GtkDarkAction {
    Set(bool),
    Reset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ThemeState {
    portal_raw: Option<u32>,
    read_gen: u64,
}

impl ThemeState {
    fn apply_portal_value(&mut self, raw: Option<u32>) -> GtkDarkAction {
        self.portal_raw = raw;
        match raw {
            Some(1) => GtkDarkAction::Set(true),
            Some(2) => GtkDarkAction::Set(false),
            _ => GtkDarkAction::Reset,
        }
    }

    fn apply_setting_changed(&mut self, params: &glib::Variant) -> Option<GtkDarkAction> {
        let raw = parse_setting_changed(params)?;
        self.read_gen = self.read_gen.wrapping_add(1);
        Some(self.apply_portal_value(raw))
    }

    fn begin_read(&mut self) -> u64 {
        self.read_gen = self.read_gen.wrapping_add(1);
        self.read_gen
    }

    fn finish_read(
        &mut self,
        read_gen: u64,
        reply: Result<Option<u32>, ()>,
    ) -> Option<GtkDarkAction> {
        if read_gen != self.read_gen {
            return None;
        }
        Some(self.apply_portal_value(reply.ok().flatten()))
    }

    fn on_owner_lost(&mut self) -> GtkDarkAction {
        self.read_gen = self.read_gen.wrapping_add(1);
        self.apply_portal_value(None)
    }

    fn resolve_appearance(&self, gtk_dark: bool) -> Appearance {
        match self.portal_raw {
            Some(1) => Appearance::Dark,
            Some(2) => Appearance::Light,
            _ if gtk_dark => Appearance::Dark,
            _ => Appearance::Light,
        }
    }

    fn should_redraw_on_gtk_dark_notify(&self) -> bool {
        !matches!(self.portal_raw, Some(1 | 2))
    }
}

#[derive(Default)]
struct TimesCache {
    entry: Option<(String, Date, i32, SunTimes)>,
}

impl TimesCache {
    fn get_or_compute(
        &mut self,
        sample: &ClockSample,
        compute: impl FnOnce() -> SunTimes,
    ) -> SunTimes {
        if let Some((zone_id, date, offset_seconds, times)) = &self.entry
            && zone_id == &sample.zone_id
            && *date == sample.date
            && *offset_seconds == sample.offset_seconds
        {
            return *times;
        }
        let times = compute();
        self.entry = Some((
            sample.zone_id.clone(),
            sample.date,
            sample.offset_seconds,
            times,
        ));
        times
    }
}

struct PortalBinding {
    proxy: gio::DBusProxy,
    signal_id: glib::SignalHandlerId,
    owner_id: glib::SignalHandlerId,
}

/// What one picture of the ground is made from. [`refresh`] sets it, the draw reads it.
#[derive(Clone, Copy)]
struct Now {
    minutes: f64,
    times: SunTimes,
    appearance: Appearance,
}

struct Paint {
    window: glib::WeakRef<gtk::ApplicationWindow>,
    shelf: glib::WeakRef<gtk::Box>,
    canvas: glib::WeakRef<gtk::DrawingArea>,
    now: Cell<Option<Now>>,
    css: gtk::CssProvider,
    css_on_display: Cell<bool>,
    last_css: RefCell<String>,
    mark: RefCell<Option<(i32, Rc<ImageSurface>)>>,
    night: Rc<Night>,
    times: RefCell<TimesCache>,
    theme: Cell<ThemeState>,
    cancellable: gio::Cancellable,
    portal_state: Cell<PortalInit>,
    portal: RefCell<Option<PortalBinding>>,
    settings_handler: RefCell<Option<(gtk::Settings, glib::SignalHandlerId)>>,
    minute_tick: RefCell<Option<glib::SourceId>>,
    frame_shot: RefCell<Option<glib::SourceId>>,
    toplevel_hooked: Cell<bool>,
    plain_ground: Cell<bool>,
}

/// Sun-arc content, a transparent header, and the inset shelf. No title text.
/// The window title stays `solstone`, which is the accessible name.
/// The title slot is zero-height so the client-side frame stays and paints no band.
pub fn attach(window: &gtk::ApplicationWindow) -> Chrome {
    if frame_wanted() {
        eprintln!("frame-file attach");
    }
    window.set_title(Some(solstone_linux::copy::CopyKey::WindowTitle.as_str()));

    let slot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    slot.add_css_class("sol-title-slot");
    slot.set_size_request(0, 0);
    window.set_titlebar(Some(&slot));

    let header = gtk::WindowHandle::new();
    header.add_css_class("sol-chrome-header");
    header.set_valign(gtk::Align::Start);
    header.set_halign(gtk::Align::Fill);
    header.set_hexpand(true);
    header.set_size_request(-1, HEADER_HEIGHT);
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    bar.set_hexpand(true);
    bar.set_margin_start(INSET);
    bar.set_margin_end(INSET);
    let controls_start = gtk::WindowControls::new(gtk::PackType::Start);
    let controls_end = gtk::WindowControls::new(gtk::PackType::End);
    let header_extra = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    header_extra.set_halign(gtk::Align::End);
    header_extra.set_valign(gtk::Align::Center);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    bar.append(&controls_start);
    bar.append(&spacer);
    bar.append(&header_extra);
    bar.append(&controls_end);
    header.set_child(Some(&bar));

    let root = gtk::Overlay::new();
    root.set_hexpand(true);
    root.set_vexpand(true);

    let canvas = gtk::DrawingArea::new();
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    canvas.set_can_focus(false);
    root.set_child(Some(&canvas));

    let shelf = gtk::Box::new(gtk::Orientation::Vertical, 4);
    shelf.add_css_class("sol-shelf");
    shelf.set_size_request(SHELF_WIDTH, -1);
    shelf.set_halign(gtk::Align::Start);
    shelf.set_valign(gtk::Align::Fill);
    shelf.set_vexpand(true);
    shelf.set_margin_start(INSET);
    shelf.set_margin_top(INSET);
    shelf.set_margin_bottom(INSET);
    shelf.set_can_focus(false);

    let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
    body.set_halign(gtk::Align::Fill);
    body.set_valign(gtk::Align::Fill);
    body.set_hexpand(true);
    body.set_vexpand(true);
    body.set_margin_start(INSET + SHELF_WIDTH + INSET);
    body.set_margin_end(INSET);
    body.set_margin_top(HEADER_HEIGHT);
    body.set_margin_bottom(INSET);

    root.add_overlay(&body);
    root.add_overlay(&header);
    root.add_overlay(&shelf);

    let paint = Rc::new(Paint {
        window: window.downgrade(),
        shelf: shelf.downgrade(),
        canvas: canvas.downgrade(),
        now: Cell::new(None),
        css: gtk::CssProvider::new(),
        css_on_display: Cell::new(false),
        last_css: RefCell::new(String::new()),
        mark: RefCell::new(None),
        night: Rc::default(),
        times: RefCell::new(TimesCache::default()),
        theme: Cell::new(ThemeState::default()),
        cancellable: gio::Cancellable::new(),
        portal_state: Cell::new(PortalInit::Idle),
        portal: RefCell::new(None),
        settings_handler: RefCell::new(None),
        minute_tick: RefCell::new(None),
        frame_shot: RefCell::new(None),
        toplevel_hooked: Cell::new(false),
        plain_ground: Cell::new(false),
    });
    refresh(&paint);

    let paint_draw = Rc::clone(&paint);
    canvas.set_draw_func(move |area, cr, width, height| {
        paint_frame(&paint_draw, area, cr, width, height);
    });

    let paint_map = Rc::clone(&paint);
    window.connect_map(move |win| {
        hook_toplevel(win, &paint_map);
        connect_portal(&paint_map);
        sync_ticks(win, &paint_map);
        refresh(&paint_map);
    });

    let paint_unmap = Rc::clone(&paint);
    window.connect_unmap(move |win| {
        sync_ticks(win, &paint_unmap);
    });

    if let Some(settings) = gtk::Settings::default() {
        let paint_weak = Rc::downgrade(&paint);
        let handler_id = settings.connect_gtk_application_prefer_dark_theme_notify(move |_| {
            let Some(paint) = paint_weak.upgrade() else {
                return;
            };
            if !paint.cancellable.is_cancelled()
                && paint.theme.get().should_redraw_on_gtk_dark_notify()
            {
                refresh(&paint);
            }
        });
        *paint.settings_handler.borrow_mut() = Some((settings, handler_id));
    }

    let paint_destroy = Rc::clone(&paint);
    window.connect_destroy(move |_| {
        paint_destroy.cancellable.cancel();
        if let Some((settings, handler_id)) = paint_destroy.settings_handler.borrow_mut().take() {
            settings.disconnect(handler_id);
        }
        if let Some(binding) = paint_destroy.portal.borrow_mut().take() {
            binding.proxy.disconnect(binding.signal_id);
            binding.proxy.disconnect(binding.owner_id);
        }
        stop_tick(&paint_destroy.minute_tick);
        stop_tick(&paint_destroy.frame_shot);
    });

    queue_frame_file(window, &paint);
    #[cfg(feature = "pseudo-locale")]
    crate::pseudo_dump::schedule_dump(window);

    let ground = GroundControl {
        paint: Rc::clone(&paint),
    };

    Chrome {
        root: root.upcast(),
        shelf,
        body,
        header_extra,
        ground,
    }
}

/// Writes one PNG of this window when `SOLSTONE_FRAME_PNG` is set.
/// The timer stops once the file is written, or after a few tries.
fn frame_wanted() -> bool {
    std::env::var("SOLSTONE_FRAME_PNG").is_ok_and(|path| !path.is_empty())
}

fn queue_frame_file(window: &gtk::ApplicationWindow, paint: &Rc<Paint>) {
    let Ok(path) = std::env::var("SOLSTONE_FRAME_PNG") else {
        return;
    };
    if path.is_empty() {
        return;
    }
    eprintln!("frame-file scheduled");
    let window = window.clone();
    let paint_tick = Rc::clone(paint);
    let tries = Cell::new(0u8);
    let id = glib::timeout_add_local(Duration::from_millis(400), move || {
        let attempt = tries.get().saturating_add(1);
        tries.set(attempt);
        let written = write_frame_file(&window, &path);
        if written || attempt >= 30 {
            // Break stops the source. Take the id so destroy does not call remove()
            // on a source that is already gone: that call panics. SourceId's Drop
            // does not remove it.
            let _gone = paint_tick.frame_shot.borrow_mut().take();
            glib::ControlFlow::Break
        } else {
            glib::ControlFlow::Continue
        }
    });
    *paint.frame_shot.borrow_mut() = Some(id);
}

pub(crate) fn try_frame_file(window: &gtk::ApplicationWindow) -> bool {
    let Ok(path) = std::env::var("SOLSTONE_FRAME_PNG") else {
        return false;
    };
    if path.is_empty() {
        return false;
    }
    write_frame_file(window, &path)
}

fn write_frame_file(window: &gtk::ApplicationWindow, path: &str) -> bool {
    if frame_held() {
        frame_note(path, "hold\n");
        return false;
    }
    let width = window.width();
    let height = window.height();
    if !window.is_mapped() || width < 400 || height < 400 {
        frame_note(
            path,
            &format!("wait mapped={} {width}x{height}\n", window.is_mapped()),
        );
        return false;
    }
    let Some(renderer) = window.native().and_then(|native| native.renderer()) else {
        frame_note(path, "no-renderer\n");
        return false;
    };
    let save = |widget: &gtk::Widget, shot_width: i32, shot_height: i32, dest: &str| -> bool {
        if shot_width < 2 || shot_height < 2 {
            return false;
        }
        let paintable = gtk::WidgetPaintable::new(Some(widget));
        let snapshot = gtk::Snapshot::new();
        paintable.snapshot(&snapshot, f64::from(shot_width), f64::from(shot_height));
        let Some(node) = snapshot.to_node() else {
            return false;
        };
        let texture = renderer.render_texture(&node, None);
        texture.save_to_png(dest).is_ok()
    };
    if save(window.upcast_ref(), width, height, path) {
        frame_note(path, &format!("ok {width}x{height}\n"));
        return true;
    }
    // A window's own snapshot can be empty. The bar and the child still draw.
    let header_saved = window.titlebar().is_some_and(|bar| {
        let bar_height = bar.height();
        save(
            bar.upcast_ref(),
            width,
            bar_height,
            &format!("{path}.header.png"),
        )
    });
    let child_saved = window.child().is_some_and(|child| {
        let child_height = child.height();
        save(
            child.upcast_ref(),
            width,
            child_height,
            &format!("{path}.child.png"),
        )
    });
    frame_note(
        path,
        &format!("parts header={header_saved} child={child_saved}\n"),
    );
    header_saved && child_saved
}

fn frame_note(path: &str, line: &str) {
    eprint!("{line}");
    let _ = std::fs::write(format!("{path}.txt"), line);
}

/// Takes the hour and the owner's light or dark, dresses the window for them, then
/// asks for a new picture.
///
/// Styles change here and never in a draw. GTK keeps hold of a widget's style while
/// it draws what is inside that widget, so a change in the middle leaves it reading
/// a style that is gone, and the app crashes.
fn refresh(paint: &Paint) {
    let (Some(window), Some(shelf), Some(canvas)) = (
        paint.window.upgrade(),
        paint.shelf.upgrade(),
        paint.canvas.upgrade(),
    ) else {
        return;
    };
    let sample = sun_arc::local_clock_sample();
    let times = paint.times.borrow_mut().get_or_compute(&sample, || {
        sun_arc::sun_times_for(&sample.zone_id, sample.date, sample.offset_seconds)
    });
    let appearance = current_appearance(paint);
    let before = paint.now.replace(Some(Now {
        minutes: sample.minutes,
        times,
        appearance,
    }));
    let plain = paint.plain_ground.get();
    let sun = sun_arc::frame(1.0, 1.0, sample.minutes, times.rise, times.set, appearance);
    let ground = if plain {
        plain_ground_rgb(appearance)
    } else {
        sun.ground
    };
    // Here and not in the draw, so a window that isn't drawn lets go of it too.
    if plain || sun.night <= 0.0 {
        paint.night.clear();
    }
    ensure_css_provider(&window, paint);
    apply_css(paint, &ground.css());
    if before.map(|now| now.appearance) != Some(appearance) {
        for (widget, class) in [
            (shelf.upcast_ref::<gtk::Widget>(), "sol-shelf-dark"),
            (window.upcast_ref(), "sol-dark"),
        ] {
            if appearance == Appearance::Dark {
                widget.add_css_class(class);
            } else {
                widget.remove_css_class(class);
            }
        }
        redraw_tree(window.upcast_ref());
    }
    canvas.queue_draw();
}

/// The icons and marks are drawn, so GTK doesn't know that they follow light and dark.
fn redraw_tree(widget: &gtk::Widget) {
    widget.queue_draw();
    let mut child = widget.first_child();
    while let Some(next) = child {
        redraw_tree(&next);
        child = next.next_sibling();
    }
}

fn paint_frame(
    paint: &Paint,
    area: &gtk::DrawingArea,
    cr: &cairo::Context,
    width: i32,
    height: i32,
) {
    if width < 2 || height < 2 {
        return;
    }
    let Some(now) = paint.now.get() else {
        return;
    };
    if paint.plain_ground.get() {
        cr.rectangle(0.0, 0.0, f64::from(width), f64::from(height));
        cr.clip();
        paint_rgb(cr, plain_ground_rgb(now.appearance));
        return;
    }
    let frame = sun_arc::frame(
        f64::from(width),
        f64::from(height),
        now.minutes,
        now.times.rise,
        now.times.set,
        now.appearance,
    );

    cr.rectangle(0.0, 0.0, f64::from(width), f64::from(height));
    cr.clip();
    paint_rgb(cr, frame.ground);
    if let Some(glow) = frame.glow {
        paint_glow(cr, glow);
    }
    if let Some(halo) = frame.halo {
        paint_glow(cr, halo);
    }
    if frame.night > 0.0 {
        let sky = Sky {
            width,
            height,
            scale: area.scale_factor(),
            minutes: now.minutes,
            times: now.times,
            appearance: now.appearance,
            still: !area.settings().is_gtk_enable_animations(),
        };
        paint.night.draw(area, cr, sky);
    }
    if frame.on && frame.opacity > 0.001 {
        paint_mark(paint, cr, &frame);
    }
}

fn paint_rgb(cr: &cairo::Context, color: Rgb) {
    cr.set_source_rgb(
        f64::from(color.r) / 255.0,
        f64::from(color.g) / 255.0,
        f64::from(color.b) / 255.0,
    );
    let _ = cr.paint();
}

fn paint_glow(cr: &cairo::Context, glow: Glow) {
    if glow.a <= 0.002 || glow.r < 1.0 {
        return;
    }
    let (red, green, blue) = (
        f64::from(glow.color.r) / 255.0,
        f64::from(glow.color.g) / 255.0,
        f64::from(glow.color.b) / 255.0,
    );
    let pattern = cairo::RadialGradient::new(glow.x, glow.y, 0.0, glow.x, glow.y, glow.r);
    pattern.add_color_stop_rgba(0.0, red, green, blue, glow.a);
    pattern.add_color_stop_rgba(Glow::MID_STOP, red, green, blue, glow.a * Glow::MID_RATIO);
    pattern.add_color_stop_rgba(1.0, red, green, blue, 0.0);
    let _ = cr.set_source(&pattern);
    let _ = cr.paint();
}

fn paint_mark(paint: &Paint, cr: &cairo::Context, frame: &sun_arc::SunFrame) {
    let Some(diameter) = round_diameter(frame.geom.r) else {
        return;
    };
    let Some(surface) = mark_surface(paint, diameter) else {
        return;
    };
    let left = frame.geom.pos.x - f64::from(diameter) / 2.0;
    let top = frame.geom.pos.y - f64::from(diameter) / 2.0;
    if cr.set_source_surface(surface.as_ref(), left, top).is_err() {
        return;
    }
    let _ = cr.paint_with_alpha(frame.opacity);
}

fn round_diameter(radius: f64) -> Option<i32> {
    let diameter = (2.0 * radius).round();
    if !diameter.is_finite() || diameter < 2.0 || diameter > f64::from(i32::MAX) {
        return None;
    }
    #[allow(clippy::cast_possible_truncation)]
    Some(diameter as i32)
}

fn mark_surface(paint: &Paint, diameter: i32) -> Option<Rc<ImageSurface>> {
    if diameter < 2 {
        return None;
    }
    if let Some((cached, surface)) = paint.mark.borrow().as_ref()
        && *cached == diameter
    {
        return Some(Rc::clone(surface));
    }
    let surface = Rc::new(render_mark(diameter)?);
    *paint.mark.borrow_mut() = Some((diameter, Rc::clone(&surface)));
    Some(surface)
}

pub(crate) fn render_mark(diameter: i32) -> Option<ImageSurface> {
    render_svg(MARK_SVG, diameter, diameter)
}

pub(crate) fn render_svg(svg: &str, width: i32, height: i32) -> Option<ImageSurface> {
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(svg, &options).ok()?;
    let size = tree.size().width();
    if size <= 0.0 {
        return None;
    }
    let px = u32::try_from(width).ok()?;
    let scale = px as f32 / size;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(px, u32::try_from(height).ok()?)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia is already premultiplied RGBA. Cairo ARgb32 is premultiplied,
    // little-endian B,G,R,A. Swap the channels and leave the alpha alone.
    let mut data = pixmap.data().to_vec();
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let stride = width * 4;
    ImageSurface::create_for_data(data, cairo::Format::ARgb32, width, height, stride).ok()
}

fn apply_css(paint: &Paint, ground: &str) {
    let css = format!(
        "\
.sol-title-slot, .titlebar, headerbar, headerbar:backdrop {{
  background: none;
  background-color: transparent;
  background-image: none;
  box-shadow: none;
  border: none;
  min-height: 0;
  padding: 0;
  margin: 0;
}}
window, window.background {{
  background-color: {ground};
  background-image: none;
}}
.sol-chrome-header {{
  background: none;
  background-color: transparent;
  box-shadow: none;
  border: none;
}}
.sol-shelf {{
  background-color: rgba(255, 252, 246, 0.55);
  border-radius: 16px;
  border: 1px solid rgba(255, 255, 255, 0.70);
  box-shadow: 0 6px 22px rgba(80, 50, 10, 0.14);
  padding: 8px;
}}
.sol-shelf-dark {{
  background-color: rgba(42, 34, 28, 0.62);
  border-color: rgba(255, 244, 230, 0.18);
  box-shadow: 0 6px 22px rgba(0, 0, 0, 0.28);
}}
.sol-ink {{ color: #3A2E24; }}
.sol-faint {{ color: rgba(58, 46, 36, 0.72); }}
.sol-attn {{ color: #9F2D2D; }}
/* Straight on the sky, which is deep enough late in light mode that only full ink reads.
   These stay beside the rules they refine: another style sheet's rules win over dark's. */
.sol-sky .sol-ink, .sol-sky .sol-faint, .sol-ink.sol-sky, .sol-dash .sol-ink {{ color: #1A1A1A; }}
.sol-dash .sol-faint {{ color: rgba(26, 26, 26, 0.72); }}
window.sol-dark .sol-ink {{ color: #F6EDE3; }}
window.sol-dark .sol-faint {{ color: rgba(246, 237, 227, 0.72); }}
window.sol-dark .sol-attn {{ color: #F0B4A8; }}
.sol-greet {{ font-weight: 700; font-size: 22px; }}
.sol-name {{ font-weight: 700; font-size: 16px; }}
.sol-tile {{
  background-color: rgba(255, 252, 246, 0.48);
  border-radius: 16px;
  border: 1px solid rgba(255, 255, 255, 0.62);
  padding: 14px;
  min-height: 108px;
}}
window.sol-dark .sol-tile {{
  background-color: rgba(42, 34, 28, 0.50);
  border-color: rgba(255, 244, 230, 0.16);
}}
.sol-tile.sol-selected {{
  border-color: #E8913A;
  border-width: 2px;
}}
.sol-pane, .sol-page {{
  background-color: rgba(255, 252, 246, 0.78);
  border-radius: 16px;
  border: 1px solid rgba(255, 255, 255, 0.70);
  padding: 16px;
}}
window.sol-dark .sol-pane, window.sol-dark .sol-page {{
  background-color: rgba(42, 34, 28, 0.72);
  border-color: rgba(255, 244, 230, 0.16);
}}
.sol-shelf-row {{
  background: none;
  border: none;
  box-shadow: none;
  padding: 8px 12px;
  border-radius: 12px;
}}
.sol-shelf-row.sol-selected {{
  background-color: rgba(232, 145, 58, 0.22);
}}
"
    );
    if paint.last_css.borrow().as_str() == css {
        return;
    }
    paint.css.load_from_data(&css);
    *paint.last_css.borrow_mut() = css;
}

fn ensure_css_provider(window: &gtk::ApplicationWindow, paint: &Paint) {
    if paint.css_on_display.get() {
        return;
    }
    let display = gtk::prelude::WidgetExt::display(window);
    gtk::style_context_add_provider_for_display(
        &display,
        &paint.css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    paint.css_on_display.set(true);
}

fn current_appearance(paint: &Paint) -> Appearance {
    let gtk_dark =
        gtk::Settings::default().is_some_and(|s| s.is_gtk_application_prefer_dark_theme());
    paint.theme.get().resolve_appearance(gtk_dark)
}

/// Applies the GTK override action for an updated portal state, then follows it.
fn apply_portal_action(paint: &Paint, action: GtkDarkAction) {
    if let Some(settings) = gtk::Settings::default() {
        match action {
            GtkDarkAction::Set(dark) => {
                if settings.is_gtk_application_prefer_dark_theme() != dark {
                    settings.set_gtk_application_prefer_dark_theme(dark);
                }
            }
            GtkDarkAction::Reset => {
                settings.reset_property("gtk-application-prefer-dark-theme");
            }
        }
    }
    refresh(paint);
}

/// Portal `color-scheme`: 1 dark, 2 light, 0 or no portal follows the GTK dark setting.
/// Connects once asynchronously on map and listens for `SettingChanged` and owner changes.
fn connect_portal(paint: &Rc<Paint>) {
    if paint.cancellable.is_cancelled() || paint.portal_state.get() != PortalInit::Idle {
        return;
    }
    paint.portal_state.set(PortalInit::Connecting);
    let paint_weak: Weak<Paint> = Rc::downgrade(paint);
    gio::DBusProxy::for_bus(
        gio::BusType::Session,
        gio::DBusProxyFlags::DO_NOT_LOAD_PROPERTIES,
        None,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
        Some(&paint.cancellable),
        move |result| {
            let Some(paint) = paint_weak.upgrade() else {
                return;
            };
            if paint.cancellable.is_cancelled() {
                return;
            }
            let Ok(proxy) = result else {
                paint.portal_state.set(PortalInit::Idle);
                return;
            };

            let paint_sig = Rc::downgrade(&paint);
            let signal_id = proxy.connect_local("g-signal", false, move |values| {
                let paint = paint_sig.upgrade()?;
                if paint.cancellable.is_cancelled() {
                    return None;
                }
                let signal_name = values.get(2).and_then(|v| v.get::<&str>().ok());
                if signal_name != Some("SettingChanged") {
                    return None;
                }
                let params = values.get(3).and_then(|v| v.get::<glib::Variant>().ok())?;
                let mut theme = paint.theme.get();
                let action = theme.apply_setting_changed(&params);
                paint.theme.set(theme);
                if let Some(action) = action {
                    apply_portal_action(&paint, action);
                }
                None
            });

            let paint_owner = Rc::downgrade(&paint);
            let owner_id = proxy.connect_notify_local(Some("g-name-owner"), move |proxy, _| {
                let Some(paint) = paint_owner.upgrade() else {
                    return;
                };
                if paint.cancellable.is_cancelled() {
                    return;
                }
                if proxy.name_owner().is_some() {
                    request_portal_read(&paint, proxy);
                } else {
                    let mut theme = paint.theme.get();
                    let action = theme.on_owner_lost();
                    paint.theme.set(theme);
                    apply_portal_action(&paint, action);
                }
            });

            let has_owner = proxy.name_owner().is_some();
            *paint.portal.borrow_mut() = Some(PortalBinding {
                proxy: proxy.clone(),
                signal_id,
                owner_id,
            });
            paint.portal_state.set(PortalInit::Ready);
            if has_owner {
                request_portal_read(&paint, &proxy);
            }
        },
    );
}

fn request_portal_read(paint: &Rc<Paint>, proxy: &gio::DBusProxy) {
    let mut theme = paint.theme.get();
    let read_gen = theme.begin_read();
    paint.theme.set(theme);
    let params = glib::Variant::from((PORTAL_APPEARANCE_NS, PORTAL_COLOR_SCHEME_KEY));
    let paint_weak = Rc::downgrade(paint);
    proxy.call(
        "Read",
        Some(&params),
        gio::DBusCallFlags::NONE,
        -1,
        Some(&paint.cancellable),
        move |result| {
            let Some(paint) = paint_weak.upgrade() else {
                return;
            };
            if paint.cancellable.is_cancelled() {
                return;
            }
            let has_owner = paint
                .portal
                .borrow()
                .as_ref()
                .is_some_and(|b| b.proxy.name_owner().is_some());
            if !has_owner {
                return;
            }
            let parsed = result.map(|reply| parse_read_reply(&reply)).map_err(|_| ());
            let mut theme = paint.theme.get();
            let action = theme.finish_read(read_gen, parsed);
            paint.theme.set(theme);
            if let Some(action) = action {
                apply_portal_action(&paint, action);
            }
        },
    );
}

fn parse_read_reply(reply: &glib::Variant) -> Option<u32> {
    let inner = reply.try_child_value(0)?;
    unpack_u32(&inner)
}

fn parse_setting_changed(params: &glib::Variant) -> Option<Option<u32>> {
    if !params.is_type(glib::VariantTy::TUPLE) || params.n_children() != 3 {
        return None;
    }
    let ns = params.try_child_get::<String>(0).ok().flatten()?;
    let key = params.try_child_get::<String>(1).ok().flatten()?;
    if ns != PORTAL_APPEARANCE_NS || key != PORTAL_COLOR_SCHEME_KEY {
        return None;
    }
    let val = params.try_child_value(2)?;
    Some(unpack_u32(&val))
}

fn unpack_u32(value: &glib::Variant) -> Option<u32> {
    if let Some(number) = value.get::<u32>() {
        return Some(number);
    }
    if value.is_type(glib::VariantTy::VARIANT) {
        return value.as_variant().as_ref().and_then(unpack_u32);
    }
    None
}

fn hook_toplevel(window: &gtk::ApplicationWindow, paint: &Rc<Paint>) {
    if paint.toplevel_hooked.replace(true) {
        return;
    }
    let Some(surface) = window.surface() else {
        paint.toplevel_hooked.set(false);
        return;
    };
    let Ok(top) = surface.downcast::<gtk::gdk::Toplevel>() else {
        paint.toplevel_hooked.set(false);
        return;
    };
    let paint = Rc::clone(paint);
    let window = window.clone();
    top.connect_state_notify(move |_| {
        sync_ticks(&window, &paint);
        if shown(&window) {
            refresh(&paint);
        }
    });
}

fn sync_ticks(window: &gtk::ApplicationWindow, paint: &Rc<Paint>) {
    if shown(window) {
        start_minute_tick(paint);
    } else {
        stop_tick(&paint.minute_tick);
    }
}

fn start_minute_tick(paint: &Rc<Paint>) {
    if paint.minute_tick.borrow().is_some() {
        return;
    }
    let paint_tick = Rc::downgrade(paint);
    let id = glib::timeout_add_local(Duration::from_secs(60), move || {
        let Some(paint) = paint_tick.upgrade() else {
            return glib::ControlFlow::Break;
        };
        refresh(&paint);
        glib::ControlFlow::Continue
    });
    *paint.minute_tick.borrow_mut() = Some(id);
}

fn stop_tick(slot: &RefCell<Option<glib::SourceId>>) {
    if let Some(id) = slot.borrow_mut().take() {
        id.remove();
    }
}

/// The window is on screen: mapped and not minimized. Periodic work stops otherwise.
pub(crate) fn shown(window: &gtk::ApplicationWindow) -> bool {
    window.is_mapped() && !minimized(window)
}

fn minimized(window: &gtk::ApplicationWindow) -> bool {
    let Some(surface) = window.surface() else {
        return false;
    };
    let Ok(top) = surface.downcast::<gtk::gdk::Toplevel>() else {
        return false;
    };
    top.state().contains(gtk::gdk::ToplevelState::MINIMIZED)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glib::variant::ToVariant;

    #[test]
    fn plain_ground_adapts_between_light_and_dark_modes() {
        let light = plain_ground_rgb(Appearance::Light);
        let dark = plain_ground_rgb(Appearance::Dark);
        assert_ne!(light, dark);
        assert!(light.r > dark.r && light.g > dark.g && light.b > dark.b);
    }

    #[test]
    fn theme_state_transitions_and_gtk_fallback() {
        let mut theme = ThemeState::default();
        assert_eq!(theme.resolve_appearance(false), Appearance::Light);
        assert_eq!(theme.resolve_appearance(true), Appearance::Dark);
        assert!(theme.should_redraw_on_gtk_dark_notify());

        // None -> Dark (1)
        assert_eq!(theme.apply_portal_value(Some(1)), GtkDarkAction::Set(true));
        assert_eq!(theme.resolve_appearance(false), Appearance::Dark);
        assert_eq!(theme.resolve_appearance(true), Appearance::Dark);
        assert!(!theme.should_redraw_on_gtk_dark_notify());

        // Dark (1) -> Light (2) and back
        assert_eq!(theme.apply_portal_value(Some(2)), GtkDarkAction::Set(false));
        assert_eq!(theme.resolve_appearance(true), Appearance::Light);
        assert!(!theme.should_redraw_on_gtk_dark_notify());
        assert_eq!(theme.apply_portal_value(Some(1)), GtkDarkAction::Set(true));
        assert_eq!(theme.resolve_appearance(false), Appearance::Dark);

        // Dark (1) -> No preference (0): must Reset, then follow underlying GTK setting.
        assert_eq!(theme.apply_portal_value(Some(0)), GtkDarkAction::Reset);
        assert_eq!(theme.resolve_appearance(false), Appearance::Light);
        assert_eq!(theme.resolve_appearance(true), Appearance::Dark);
        assert!(theme.should_redraw_on_gtk_dark_notify());

        // None -> Light (2) while GTK prefers dark still forces Light.
        let mut dark_gtk = ThemeState::default();
        assert_eq!(
            dark_gtk.apply_portal_value(Some(2)),
            GtkDarkAction::Set(false)
        );
        assert_eq!(dark_gtk.resolve_appearance(true), Appearance::Light);
        assert_eq!(dark_gtk.apply_portal_value(Some(0)), GtkDarkAction::Reset);
        assert_eq!(dark_gtk.resolve_appearance(true), Appearance::Dark);

        // Dark (1) -> None (owner lost) and Dark (1) -> unknown (3): both Reset.
        theme.apply_portal_value(Some(1));
        assert_eq!(theme.apply_portal_value(None), GtkDarkAction::Reset);
        assert!(theme.should_redraw_on_gtk_dark_notify());
        assert_eq!(theme.resolve_appearance(false), Appearance::Light);

        theme.apply_portal_value(Some(1));
        assert_eq!(theme.apply_portal_value(Some(3)), GtkDarkAction::Reset);
        assert!(theme.should_redraw_on_gtk_dark_notify());
        assert_eq!(theme.resolve_appearance(false), Appearance::Light);
        assert_eq!(theme.resolve_appearance(true), Appearance::Dark);
    }

    fn setting_changed_signal(ns: &str, key: &str, value: glib::Variant) -> glib::Variant {
        glib::Variant::tuple_from_iter([
            ns.to_variant(),
            key.to_variant(),
            glib::Variant::from_variant(&value),
        ])
    }

    #[test]
    fn setting_changed_filters_unrelated_keys_and_handles_malformed_variants() {
        let mut theme = ThemeState::default();
        let read_gen = theme.begin_read();

        // Unrelated key in same namespace: ignored, read_gen untouched so pending Read applies.
        let accent =
            setting_changed_signal(PORTAL_APPEARANCE_NS, "accent-color", 1u32.to_variant());
        assert_eq!(parse_setting_changed(&accent), None);
        assert_eq!(theme.apply_setting_changed(&accent), None);
        assert_eq!(theme.read_gen, read_gen);

        // Same key in wrong namespace: ignored, read_gen untouched.
        let wrong_ns = setting_changed_signal(
            "org.gnome.desktop.interface",
            PORTAL_COLOR_SCHEME_KEY,
            1u32.to_variant(),
        );
        assert_eq!(parse_setting_changed(&wrong_ns), None);
        assert_eq!(theme.apply_setting_changed(&wrong_ns), None);
        assert_eq!(theme.read_gen, read_gen);

        // Wrong arity / non-tuple payloads: ignored, read_gen untouched.
        let two_tuple = glib::Variant::from((PORTAL_APPEARANCE_NS, PORTAL_COLOR_SCHEME_KEY));
        assert_eq!(parse_setting_changed(&two_tuple), None);
        assert_eq!(theme.apply_setting_changed(&two_tuple), None);
        assert_eq!(theme.read_gen, read_gen);
        let str_array = [PORTAL_APPEARANCE_NS, PORTAL_COLOR_SCHEME_KEY].to_variant();
        assert_eq!(parse_setting_changed(&str_array), None);
        assert_eq!(theme.apply_setting_changed(&str_array), None);
        assert_eq!(theme.read_gen, read_gen);

        // Pending Read from before unrelated signals still applies.
        assert_eq!(
            theme.finish_read(read_gen, Ok(Some(1))),
            Some(GtkDarkAction::Set(true))
        );
        assert_eq!(theme.portal_raw, Some(1));

        // Double-boxed variant 2u32 -> Light.
        let double_two = setting_changed_signal(
            PORTAL_APPEARANCE_NS,
            PORTAL_COLOR_SCHEME_KEY,
            glib::Variant::from_variant(&2u32.to_variant()),
        );
        assert_eq!(parse_setting_changed(&double_two), Some(Some(2)));
        assert_eq!(
            theme.apply_setting_changed(&double_two),
            Some(GtkDarkAction::Set(false))
        );

        // Explicit 0u32 -> Some(Some(0)) -> Reset.
        let zero = setting_changed_signal(
            PORTAL_APPEARANCE_NS,
            PORTAL_COLOR_SCHEME_KEY,
            0u32.to_variant(),
        );
        assert_eq!(parse_setting_changed(&zero), Some(Some(0)));
        assert_eq!(
            theme.apply_setting_changed(&zero),
            Some(GtkDarkAction::Reset)
        );
        assert_eq!(theme.portal_raw, Some(0));

        // Malformed payloads ("dark", 1i32) -> Some(None) -> Reset without GLib-CRITICAL.
        theme.apply_portal_value(Some(1));
        let bad_str = setting_changed_signal(
            PORTAL_APPEARANCE_NS,
            PORTAL_COLOR_SCHEME_KEY,
            "dark".to_variant(),
        );
        assert_eq!(parse_setting_changed(&bad_str), Some(None));
        assert_eq!(
            theme.apply_setting_changed(&bad_str),
            Some(GtkDarkAction::Reset)
        );
        assert_eq!(theme.portal_raw, None);

        theme.apply_portal_value(Some(1));
        let bad_i32 = setting_changed_signal(
            PORTAL_APPEARANCE_NS,
            PORTAL_COLOR_SCHEME_KEY,
            1i32.to_variant(),
        );
        assert_eq!(parse_setting_changed(&bad_i32), Some(None));
        assert_eq!(
            theme.apply_setting_changed(&bad_i32),
            Some(GtkDarkAction::Reset)
        );
        assert_eq!(theme.portal_raw, None);
    }

    #[test]
    fn read_reply_parsing_and_stale_generation_rejection() {
        // Real GLib Read replies are 1-tuples `(v)` carrying single- or double-boxed u32.
        let single_one =
            glib::Variant::tuple_from_iter([glib::Variant::from_variant(&1u32.to_variant())]);
        assert_eq!(parse_read_reply(&single_one), Some(1));

        let double_two = glib::Variant::tuple_from_iter([glib::Variant::from_variant(
            &glib::Variant::from_variant(&2u32.to_variant()),
        )]);
        assert_eq!(parse_read_reply(&double_two), Some(2));

        let explicit_zero =
            glib::Variant::tuple_from_iter([glib::Variant::from_variant(&0u32.to_variant())]);
        assert_eq!(parse_read_reply(&explicit_zero), Some(0));

        let malformed =
            glib::Variant::tuple_from_iter([glib::Variant::from_variant(&"dark".to_variant())]);
        assert_eq!(parse_read_reply(&malformed), None);

        // Stale Read reply (both Ok and Err) ignored after SettingChanged or owner loss.
        let mut theme = ThemeState::default();
        let stale_gen = theme.begin_read();
        let sig_dark = setting_changed_signal(
            PORTAL_APPEARANCE_NS,
            PORTAL_COLOR_SCHEME_KEY,
            1u32.to_variant(),
        );
        assert_eq!(
            theme.apply_setting_changed(&sig_dark),
            Some(GtkDarkAction::Set(true))
        );
        assert_eq!(theme.finish_read(stale_gen, Ok(Some(2))), None);
        assert_eq!(theme.finish_read(stale_gen, Err(())), None);
        assert_eq!(theme.portal_raw, Some(1));

        // Fresh Read Err resets portal override; owner loss invalidates in-flight Read.
        let fresh_gen = theme.begin_read();
        assert_eq!(
            theme.finish_read(fresh_gen, Err(())),
            Some(GtkDarkAction::Reset)
        );
        assert_eq!(theme.portal_raw, None);

        let lost_gen = theme.begin_read();
        assert_eq!(theme.on_owner_lost(), GtkDarkAction::Reset);
        assert_eq!(theme.finish_read(lost_gen, Ok(Some(1))), None);
        assert_eq!(theme.portal_raw, None);
    }

    #[test]
    fn times_cache_reuses_entry_until_zone_date_or_offset_changes() {
        let mut cache = TimesCache::default();
        let mut calls = 0usize;
        let base = ClockSample {
            zone_id: "America/Denver".to_owned(),
            date: Date::new(2026, 3, 8).unwrap(),
            offset_seconds: -7 * 3600,
            minutes: 600.0,
        };
        let first = cache.get_or_compute(&base, || {
            calls += 1;
            sun_arc::sun_times_for(&base.zone_id, base.date, base.offset_seconds)
        });
        assert_eq!(calls, 1);

        // Same key with a different minute reuses the cached SunTimes.
        let later_same_day = ClockSample {
            minutes: 720.0,
            ..base.clone()
        };
        let second = cache.get_or_compute(&later_same_day, || {
            calls += 1;
            SunTimes {
                rise: 0.0,
                set: 0.0,
            }
        });
        assert_eq!(calls, 1);
        assert_eq!(second, first);

        // DST offset change on the same zone and date misses once, then hits on repeat.
        let dst = ClockSample {
            offset_seconds: -6 * 3600,
            ..base.clone()
        };
        let dst_times = cache.get_or_compute(&dst, || {
            calls += 1;
            sun_arc::sun_times_for(&dst.zone_id, dst.date, dst.offset_seconds)
        });
        assert_eq!(calls, 2);
        assert_ne!(dst_times, first);
        let dst_repeat = cache.get_or_compute(&dst, || {
            calls += 1;
            SunTimes {
                rise: 0.0,
                set: 0.0,
            }
        });
        assert_eq!(calls, 2);
        assert_eq!(dst_repeat, dst_times);

        // Date change misses once, then hits on repeat.
        let next_day = ClockSample {
            date: Date::new(2026, 3, 9).unwrap(),
            ..dst.clone()
        };
        let _ = cache.get_or_compute(&next_day, || {
            calls += 1;
            sun_arc::sun_times_for(&next_day.zone_id, next_day.date, next_day.offset_seconds)
        });
        assert_eq!(calls, 3);
        let _ = cache.get_or_compute(&next_day, || {
            calls += 1;
            SunTimes {
                rise: 0.0,
                set: 0.0,
            }
        });
        assert_eq!(calls, 3);

        // Zone change misses once, then hits on repeat.
        let other_zone = ClockSample {
            zone_id: "Europe/London".to_owned(),
            ..next_day.clone()
        };
        let _ = cache.get_or_compute(&other_zone, || {
            calls += 1;
            sun_arc::sun_times_for(
                &other_zone.zone_id,
                other_zone.date,
                other_zone.offset_seconds,
            )
        });
        assert_eq!(calls, 4);
        let _ = cache.get_or_compute(&other_zone, || {
            calls += 1;
            SunTimes {
                rise: 0.0,
                set: 0.0,
            }
        });
        assert_eq!(calls, 4);
    }
}
