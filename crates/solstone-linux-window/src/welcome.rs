// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! First open in the existing deck. No source or application service starts here.

use std::path::Path;

use gtk::prelude::*;
use solstone_i18n::text;
use solstone_linux::source_intake::IntakeFile;

const DISMISSED: &str = "welcome-dismissed";

fn has_choices(bytes: &[u8]) -> bool {
    // A new service records both inputs off before the first window opens.
    // Older versions with no desktop key already have active inputs.
    let Ok(map) = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(bytes)
    else {
        return true;
    };
    map.get("desktop_capture") != Some(&serde_json::Value::Bool(false))
        || map
            .keys()
            .any(|k| !matches!(k.as_str(), "config_version" | "stream" | "desktop_capture"))
}

fn has_history(intake: &IntakeFile) -> bool {
    match intake {
        IntakeFile::Missing => false,
        IntakeFile::Refused => true,
        IntakeFile::Rows(rows) => [
            &rows.audio,
            &rows.screen,
            &rows.browsers,
            &rows.terminal,
            &rows.obsidian,
            &rows.folders,
            &rows.imports,
            &rows.screenshots,
        ]
        .iter()
        .any(|r| r.total > 0 || r.last.is_some()),
    }
}

pub fn eligible(config: &solstone_linux::config::Config, intake: &IntakeFile) -> bool {
    let dir = config.state_dir();
    if dir.join(DISMISSED).try_exists().unwrap_or(true)
        || solstone_linux::pending_link::default_path().exists()
        || !solstone_linux::local_journal::app_pairing_is_absent()
        || has_history(intake)
        || solstone_linux::screenshots::configured_on_disk(&dir)
        || solstone_linux::folders::configured_on_disk(&dir)
        || solstone_linux::obsidian::configured_on_disk(&config.base_dir)
        || solstone_linux::obsidian::discovery_dismissed(&dir)
    {
        return false;
    }
    match std::fs::read(config.config_path()) {
        Ok(bytes) => !has_choices(&bytes),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn dismiss(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    match std::fs::File::create_new(dir.join(DISMISSED)) {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        other => other.map(drop),
    }
}

#[derive(Clone, Copy)]
pub enum Destination {
    Home,
    Create,
    Connect,
}

fn wire_destination(button: &gtk::Button, destination: Destination) {
    button.connect_clicked(move |_| match destination {
        Destination::Home => crate::deck::begin_from_welcome_home(),
        Destination::Create | Destination::Connect => crate::ui::open_setup(destination),
    });
}

pub fn action(caption: &str, destination: Destination) -> gtk::Button {
    let button = gtk::Button::with_label(caption);
    button.set_height_request(44);
    button.add_css_class("sol-action");
    match destination {
        Destination::Home => button.add_css_class("sol-primary"),
        Destination::Create => {}
        Destination::Connect => {
            button.remove_css_class("sol-action");
            button.add_css_class("flat");
            button.add_css_class("sol-welcome-link");
        }
    }
    wire_destination(&button, destination);
    button
}

/// Action button with explicit primary (Sol Orange) vs secondary outlined styling.
pub fn action_styled(caption: &str, destination: Destination, primary: bool) -> gtk::Button {
    let button = gtk::Button::with_label(caption);
    button.set_height_request(44);
    button.add_css_class("sol-action");
    if primary {
        button.add_css_class("sol-primary");
    }
    wire_destination(&button, destination);
    button
}

/// Secondary `create your journal` + warm-amber `i already have a journal` link.
/// Used on Welcome (where `let's start remembering` is the sole primary orange button).
pub fn journal_actions() -> gtk::Box {
    let actions = gtk::Box::new(gtk::Orientation::Vertical, 2);
    actions.set_halign(gtk::Align::Center);
    actions.append(&action(text!("linux.welcome.create"), Destination::Create));
    actions.append(&action(
        text!("linux.welcome.existing"),
        Destination::Connect,
    ));
    actions
}

/// Primary Sol Orange `create your journal` + warm-amber `i already have a journal` link.
/// Used on compact unpaired Home footer and unpaired setup cards without a competing primary CTA.
pub fn primary_journal_actions() -> gtk::Box {
    let actions = gtk::Box::new(gtk::Orientation::Vertical, 4);
    actions.set_halign(gtk::Align::Center);
    actions.append(&action_styled(
        text!("linux.welcome.create"),
        Destination::Create,
        true,
    ));
    actions.append(&action(
        text!("linux.welcome.existing"),
        Destination::Connect,
    ));
    actions
}

/// Home's buttons before there's a journal, and the one that takes their place while
/// this computer has a journal that isn't connected.
pub struct HomeActions {
    pub root: gtk::Box,
    pub start: gtk::Box,
    found: gtk::Button,
}

impl HomeActions {
    pub fn new(start: gtk::Box) -> Self {
        let found = action_styled(
            solstone_linux::copy::CopyKey::LocalJournalConnect.as_str(),
            Destination::Connect,
            true,
        );
        found.set_halign(start.halign());
        found.set_visible(false);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.append(&start);
        root.append(&found);
        Self { root, start, found }
    }

    pub fn show_found(&self, found: bool) {
        self.start.set_visible(!found);
        self.found.set_visible(found);
    }
}

/// Sol Orange `create your journal` + secondary `connect your journal` buttons
/// for journal-gated sources (screenshots, folders, Google Takeout photos).
pub fn journal_gate_buttons() -> gtk::Box {
    let actions = gtk::Box::new(gtk::Orientation::Vertical, 8);
    actions.set_halign(gtk::Align::Start);
    let create = action_styled(text!("linux.welcome.create"), Destination::Create, true);
    create.set_halign(gtk::Align::Start);
    let connect = action_styled(text!("linux.welcome.connect"), Destination::Connect, false);
    connect.set_halign(gtk::Align::Start);
    actions.append(&create);
    actions.append(&connect);
    actions
}

/// Shown on a source's page while a choice made there isn't saved yet and retries automatically.
pub(crate) fn unsaved_choice_note() -> gtk::Label {
    let label = crate::deck::note_label(Some(text!("linux.welcome.saveretrying")));
    label.add_css_class("sol-attn");
    label.set_visible(false);
    label
}

pub fn history_notice() -> gtk::Box {
    let notice = gtk::Box::new(gtk::Orientation::Vertical, 8);
    notice.append(&crate::deck::note_label(Some(text!("linux.welcome.range"))));
    notice.append(&journal_gate_buttons());
    notice
}

pub fn journal_button() -> gtk::Button {
    let button = gtk::Button::with_label(text!("linux.window.yourjournal.vc43fd4d5"));
    button.add_css_class("sol-action");
    button.set_halign(gtk::Align::Start);
    button.connect_clicked(|_| crate::deck::show_journal());
    button
}

/// The `solstone` sun-icon + wordmark lockup shown on Welcome and Dedicated Connect.
pub(crate) fn wordmark() -> gtk::Box {
    let lockup = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    lockup.set_valign(gtk::Align::Center);
    let icon = gtk::DrawingArea::builder()
        .content_width(24)
        .content_height(24)
        .valign(gtk::Align::Center)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    let scale = icon.scale_factor().max(1);
    let mark = crate::sun_bg::render_mark(24 * scale);
    icon.set_draw_func(move |_, cr, w, h| {
        if let Some(sun) = &mark {
            let side = f64::from(w.min(h));
            let s = side / f64::from(24 * scale);
            let _ = cr.save();
            cr.translate((f64::from(w) - side) / 2.0, (f64::from(h) - side) / 2.0);
            cr.scale(s, s);
            let _ = cr.set_source_surface(sun, 0.0, 0.0);
            let _ = cr.paint();
            let _ = cr.restore();
        }
    });
    let name = gtk::Label::new(Some(solstone_linux::copy::window_title()));
    name.add_css_class("sol-display");
    name.add_css_class("sol-ink");
    name.add_css_class("sol-wordmark");
    lockup.append(&icon);
    lockup.append(&name);
    lockup
}

#[derive(Debug, PartialEq)]
pub enum Waiting {
    Count(i64),
    Uncounted,
    ImportsOnly(i64),
    Unknown,
}

impl Waiting {
    pub fn from_snapshot(count: Option<i64>, sources: &[String]) -> Self {
        match count {
            Some(n) if n > 0 || (n == 0 && sources.is_empty()) => Self::Count(n),
            _ if !sources.is_empty() => Self::Uncounted,
            _ => Self::Unknown,
        }
    }

    pub fn with_imports(self, imports: Option<u64>) -> Self {
        match (self, imports.and_then(|n| i64::try_from(n).ok())) {
            (Self::Uncounted, Some(n)) if n > 0 => Self::ImportsOnly(n),
            (sample, _) => sample,
        }
    }

    pub fn label(&self) -> String {
        match *self {
            Self::Count(n) => solstone_i18n::cardinal(
                "linux.welcome.waiting",
                n,
                &[(
                    "formatted",
                    solstone_i18n::Value::String(&crate::format::format_integer(n)),
                )],
            ),
            Self::ImportsOnly(n) => format!(
                "{} · {}\n{}",
                text!("linux.window.import"),
                Self::Count(n).label(),
                text!("linux.welcome.unknown")
            ),
            Self::Uncounted => text!("linux.welcome.some").into(),
            Self::Unknown => text!("linux.welcome.unknown").into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WelcomeMetrics {
    horizontal: bool,
    compact: bool,
    art_width: i32,
    art_height: i32,
    outer_spacing: i32,
    content_spacing: i32,
    right_spacing: i32,
    choices_spacing: i32,
    button_height: i32,
    margin_bottom: i32,
}

fn welcome_metrics(width: i32, height: i32) -> WelcomeMetrics {
    let horizontal = width >= 760;
    let compact = height < 540;
    if compact {
        // Fit wordmark, illustration, title, subtitle, and all 3 actions inside 400x480
        // (426 px available below the transparent window-controls bar) with no clipping.
        let art_height = if horizontal {
            (height - 320).clamp(104, 150)
        } else {
            (height - 396).clamp(76, 112)
        };
        let art_width = (art_height * 294) / 184;
        WelcomeMetrics {
            horizontal,
            compact: true,
            art_width,
            art_height,
            outer_spacing: 6,
            content_spacing: 10,
            right_spacing: 8,
            choices_spacing: 6,
            button_height: 40,
            margin_bottom: 8,
        }
    } else {
        WelcomeMetrics {
            horizontal,
            compact: false,
            art_width: 294,
            art_height: 184,
            outer_spacing: 16,
            content_spacing: 24,
            right_spacing: 16,
            choices_spacing: 8,
            button_height: 44,
            margin_bottom: 24,
        }
    }
}

pub struct Welcome {
    pub scroll: gtk::ScrolledWindow,
    outer: gtk::Box,
    wordmark_bar: gtk::Box,
    content: gtk::Box,
    art: gtk::DrawingArea,
    right: gtk::Box,
    choices: gtk::Box,
    dir: std::path::PathBuf,
    dismissed: std::cell::Cell<bool>,
}

impl Welcome {
    pub fn new(dir: std::path::PathBuf) -> Self {
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        scroll.set_vexpand(true);
        scroll.set_hexpand(true);

        let outer = gtk::Box::new(gtk::Orientation::Vertical, 16);
        outer.add_css_class("sol-welcome");
        outer.set_hexpand(true);
        outer.set_vexpand(true);
        outer.set_margin_start(12);
        outer.set_margin_end(12);
        outer.set_margin_bottom(24);

        let wordmark_bar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        wordmark_bar.set_hexpand(true);
        wordmark_bar.set_halign(gtk::Align::Center);
        wordmark_bar.append(&wordmark());
        outer.append(&wordmark_bar);

        let content = gtk::Box::new(gtk::Orientation::Vertical, 24);
        content.set_valign(gtk::Align::Center);
        content.set_halign(gtk::Align::Center);
        content.set_vexpand(true);
        let (panel, art) = illustration();
        content.append(&panel);

        let right = gtk::Box::new(gtk::Orientation::Vertical, 16);
        right.set_valign(gtk::Align::Center);
        let title = gtk::Label::new(Some(text!("linux.welcome.title")));
        crate::format::wrap_label(&title);
        title.set_justify(gtk::Justification::Center);
        for class in ["sol-ink", "sol-display", "sol-greet"] {
            title.add_css_class(class);
        }
        right.append(&title);
        let intro = gtk::Label::new(Some(text!("linux.welcome.intro")));
        crate::format::wrap_label(&intro);
        intro.set_justify(gtk::Justification::Center);
        intro.set_max_width_chars(38);
        intro.add_css_class("sol-ink");
        right.append(&intro);
        let choices = journal_actions();
        choices.prepend(&action(text!("linux.welcome.begin"), Destination::Home));
        choices.set_spacing(8);
        right.append(&choices);
        content.append(&right);
        outer.append(&content);
        scroll.set_child(Some(&outer));
        Self {
            scroll,
            outer,
            wordmark_bar,
            content,
            art,
            right,
            choices,
            dir,
            dismissed: std::cell::Cell::new(false),
        }
    }

    pub fn layout(&self, width: i32, height: i32) {
        let m = welcome_metrics(width, height);
        self.wordmark_bar.set_halign(if m.horizontal {
            gtk::Align::Start
        } else {
            gtk::Align::Center
        });
        self.content.set_orientation(if m.horizontal {
            gtk::Orientation::Horizontal
        } else {
            gtk::Orientation::Vertical
        });
        self.outer.set_spacing(m.outer_spacing);
        self.outer.set_margin_bottom(m.margin_bottom);
        self.content.set_spacing(m.content_spacing);
        self.right.set_spacing(m.right_spacing);
        self.choices.set_spacing(m.choices_spacing);
        self.art.set_content_width(m.art_width);
        self.art.set_content_height(m.art_height);
        let mut child = self.choices.first_child();
        while let Some(widget) = child {
            widget.set_size_request(-1, m.button_height);
            child = widget.next_sibling();
        }
        if m.compact {
            self.outer.add_css_class("sol-welcome-compact");
        } else {
            self.outer.remove_css_class("sol-welcome-compact");
        }
    }

    /// Hide Welcome while visiting Welcome-origin Connect without writing `welcome-dismissed`,
    /// so `‹ back` restores Welcome cleanly.
    pub fn hide_temporarily(&self) {
        self.scroll.set_visible(false);
    }

    /// Restore Welcome after returning via `‹ back` from Welcome-origin Connect.
    pub fn restore(&self) {
        if !self.dismissed.get() {
            self.scroll.set_visible(true);
        }
    }

    pub fn leave(&self) {
        if !self.dismissed.replace(true) {
            if let Err(e) = dismiss(&self.dir) {
                eprintln!("Could not remember welcome dismissal: {e}");
                if let Some(window) = self.scroll.root().and_downcast::<gtk::Window>() {
                    let notice = gtk::MessageDialog::builder()
                        .transient_for(&window)
                        .text(text!("linux.welcome.save"))
                        .buttons(gtk::ButtonsType::Close)
                        .build();
                    notice.connect_response(|dialog, _| dialog.close());
                    notice.present();
                }
            }
            self.scroll.set_visible(false);
        }
    }
}

fn illustration() -> (gtk::Box, gtk::DrawingArea) {
    let art = gtk::DrawingArea::builder()
        .content_width(294)
        .content_height(184)
        .valign(gtk::Align::Center)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    let scale = art.scale_factor().max(1);
    let mark = crate::sun_bg::render_mark(104 * scale);
    let paper = crate::sun_bg::render_svg(
        include_str!("../assets/welcome.svg"),
        325 * scale,
        187 * scale,
    );
    let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
    panel.set_valign(gtk::Align::Center);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&art));
    panel.append(&overlay);
    let captions = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    captions.set_homogeneous(true);
    for title in [
        text!("linux.welcome.legenddevice"),
        text!("linux.welcome.legendbook"),
    ] {
        let label = gtk::Label::new(Some(title));
        crate::format::wrap_label(&label);
        label.add_css_class("sol-ink");
        captions.append(&label);
    }
    panel.append(&captions);
    let start = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
    let reduce = !art.settings().is_gtk_enable_animations();
    if !reduce {
        let replay = gtk::Button::from_icon_name("view-refresh-symbolic");
        replay.set_tooltip_text(Some(text!("linux.welcome.legendplay")));
        replay.add_css_class("flat");
        replay.set_size_request(44, 44);
        replay.set_halign(gtk::Align::End);
        replay.set_valign(gtk::Align::Start);
        let clock = start.clone();
        let weak = art.downgrade();
        replay.connect_clicked(move |_| {
            if let Some(area) = weak.upgrade() {
                let running = clock.get().elapsed().as_secs_f64() < 1.6;
                clock.set(std::time::Instant::now());
                if !running {
                    animate(&area, clock.clone(), 1.6);
                }
            }
        });
        overlay.add_overlay(&replay);
        animate(&art, start.clone(), 1.6);
    }
    art.set_draw_func(move |_, cr, w, h| {
        let ratio = (f64::from(w) / 325.).min(f64::from(h) / 187.);
        cr.translate(
            (f64::from(w) - 325. * ratio) / 2.,
            (f64::from(h) - 187. * ratio) / 2.,
        );
        cr.scale(ratio, ratio);
        let t = if reduce {
            1.6
        } else {
            start.get().elapsed().as_secs_f64()
        };
        let rise = 12. * (1. - (t / 0.75).min(1.)).powi(2);
        let _ = cr.save();
        cr.scale(1. / f64::from(scale), 1. / f64::from(scale));
        if let Some(sun) = &mark {
            let _ = cr.set_source_surface(
                sun,
                187. * f64::from(scale),
                (19. + rise) * f64::from(scale),
            );
            let _ = cr.paint();
        }
        if let Some(paper) = &paper {
            let _ = cr.set_source_surface(paper, 0., 0.);
            let _ = cr.paint();
        }
        let _ = cr.restore();
        for delay in [0., 0.24, 0.48] {
            let progress = (t - delay) / 1.1;
            if (0.0..1.0).contains(&progress) {
                cr.new_sub_path();
                cr.set_source_rgb(0.87, 0.48, 0.15);
                cr.arc(
                    88. + 100. * progress,
                    100. - 12. * (progress * std::f64::consts::PI).sin(),
                    4.,
                    0.,
                    std::f64::consts::TAU,
                );
                let _ = cr.fill();
            }
        }
    });
    (panel, art)
}

fn animate(
    area: &gtk::DrawingArea,
    start: std::rc::Rc<std::cell::Cell<std::time::Instant>>,
    seconds: f64,
) {
    area.add_tick_callback(move |area, _| {
        area.queue_draw();
        (start.get().elapsed().as_secs_f64() < seconds).into()
    });
}

fn demo_font(px: f64) -> gtk::pango::FontDescription {
    let mut desc = gtk::pango::FontDescription::new();
    desc.set_family("Sans");
    desc.set_weight(gtk::pango::Weight::Bold);
    desc.set_absolute_size((px * f64::from(gtk::pango::SCALE)).round());
    desc
}

fn demo_text_size(widget: &gtk::DrawingArea, text: &str, px: f64) -> (f64, f64) {
    let layout = widget.create_pango_layout(Some(text));
    let desc = demo_font(px);
    layout.set_font_description(Some(&desc));
    let (w, h) = layout.pixel_size();
    (f64::from(w), f64::from(h))
}

fn style_demo_label(label: &gtk::Label, px: f64, color: (f64, f64, f64)) {
    let attrs = gtk::pango::AttrList::new();
    attrs.insert(gtk::pango::AttrFontDesc::new(&demo_font(px)));
    let to_u16 = |v: f64| (v.clamp(0., 1.) * 65535.).round() as u16;
    attrs.insert(gtk::pango::AttrColor::new_foreground(
        to_u16(color.0),
        to_u16(color.1),
        to_u16(color.2),
    ));
    label.set_attributes(Some(&attrs));
}

/// An example only. The adjacent instructions expose the same steps to assistive technology.
pub(crate) fn dashboard() -> gtk::Overlay {
    let overlay = gtk::Overlay::builder()
        .accessible_role(gtk::AccessibleRole::Presentation)
        .overflow(gtk::Overflow::Hidden)
        .build();

    let area = gtk::DrawingArea::builder()
        .content_height(156)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    overlay.set_child(Some(&area));

    let fixed = gtk::Fixed::builder()
        .accessible_role(gtk::AccessibleRole::Presentation)
        .overflow(gtk::Overflow::Hidden)
        .can_target(false)
        .build();

    let make_label = |text: &str| {
        gtk::Label::builder()
            .label(text)
            .accessible_role(gtk::AccessibleRole::Presentation)
            .halign(gtk::Align::Start)
            .valign(gtk::Align::Start)
            .can_target(false)
            .build()
    };
    let net_label = make_label(text!("linux.welcome.demonetwork"));
    let dev_label = make_label(text!("linux.welcome.demodevices"));
    let pair_label = make_label(text!("linux.welcome.demopair"));
    fixed.put(&net_label, 0., 0.);
    fixed.put(&dev_label, 0., 0.);
    fixed.put(&pair_label, 0., 0.);
    overlay.add_overlay(&fixed);
    overlay.set_clip_overlay(&fixed, true);

    let state = std::rc::Rc::new(std::cell::RefCell::new((
        std::time::Instant::now(),
        false,
        0_i32,
        false,
        103.0_f64,
        55.0_f64,
    )));

    let sync_labels = {
        let state = std::rc::Rc::clone(&state);
        let fixed = fixed.clone();
        let net_label = net_label.clone();
        let dev_label = dev_label.clone();
        let pair_label = pair_label.clone();
        move |area: &gtk::DrawingArea, width: i32| {
            let (start, reduce, prev_w, prev_dark, _, _) = *state.borrow();
            let width = width.max(1);
            let dark = crate::deck::widget_dark(area.upcast_ref());
            let unit = (f64::from(width) / 352.).min(1.);
            let ox = (f64::from(width) - 352. * unit) / 2.;
            let t = if reduce {
                4.
            } else {
                start.elapsed().as_secs_f64()
            };
            let dy = -86. * ((t - 1.25) / 0.75).clamp(0., 1.);

            let (ink, pair_ink) = if dark {
                ((0.96, 0.94, 0.90), (0.14, 0.09, 0.06))
            } else {
                ((0.16, 0.12, 0.08), (1., 1., 1.))
            };

            let base_px = 14. * unit;
            let net_text = text!("linux.welcome.demonetwork");
            let pair_text = text!("linux.welcome.demopair");
            let (raw_net_w, _) = demo_text_size(area, net_text, base_px);
            let net_max_w = 88. * unit;
            let net_px = if raw_net_w > net_max_w && raw_net_w > 1. {
                (base_px * (net_max_w / raw_net_w)).max(9. * unit)
            } else {
                base_px
            };
            let (net_w, net_h) = demo_text_size(area, net_text, net_px);
            let nav_len = (net_w / unit - 14.).clamp(55., 68.);

            let (raw_pair_w, _) = demo_text_size(area, pair_text, base_px);
            let pair_max_w = 204. * unit;
            let pair_px = if raw_pair_w > pair_max_w && raw_pair_w > 1. {
                (base_px * (pair_max_w / raw_pair_w)).max(9. * unit)
            } else {
                base_px
            };
            let (pair_w, pair_h) = demo_text_size(area, pair_text, pair_px);
            let pair_length = (pair_w / unit - 10.).clamp(103., 198.);

            if prev_w != width || prev_dark != dark {
                style_demo_label(&net_label, net_px, ink);
                style_demo_label(&dev_label, base_px, ink);
                style_demo_label(&pair_label, pair_px, pair_ink);
            }
            {
                let mut st = state.borrow_mut();
                st.2 = width;
                st.3 = dark;
                st.4 = pair_length;
                st.5 = nav_len;
            }

            fixed.move_(
                &net_label,
                ox + 52.5 * unit - net_w / 2.,
                111. * unit - net_h / 2.,
            );
            let dev_y = (167. + dy) * unit;
            dev_label.set_visible(dev_y < 156. * unit);
            fixed.move_(&dev_label, ox + 117. * unit, dev_y);

            let pair_y = (207. + dy) * unit - pair_h / 2.;
            pair_label.set_visible(pair_y < 156. * unit);
            let pair_x = ox + 117. * unit + ((pair_length + 32.) * unit - pair_w) / 2.;
            fixed.move_(&pair_label, pair_x, pair_y);
        }
    };

    {
        let sync_resize = sync_labels.clone();
        area.connect_resize(move |area, width, _| {
            sync_resize(area, width);
        });
    }

    let state_map = std::rc::Rc::clone(&state);
    area.connect_map(move |area| {
        let start = std::time::Instant::now();
        let reduce = !area.settings().is_gtk_enable_animations();
        {
            let mut st = state_map.borrow_mut();
            st.0 = start;
            st.1 = reduce;
            st.2 = 0;
        }
        sync_labels(area, area.width());
        if !reduce {
            let sync_tick = sync_labels.clone();
            let state_tick = std::rc::Rc::clone(&state_map);
            area.add_tick_callback(move |area, _| {
                let elapsed = state_tick.borrow().0.elapsed().as_secs_f64();
                sync_tick(area, area.width());
                area.queue_draw();
                (elapsed < 3.5).into()
            });
        }
        let state_draw = std::rc::Rc::clone(&state_map);
        area.set_draw_func(move |area, cr, width, _| {
            let dark = crate::deck::widget_dark(area.upcast_ref());
            let (
                ground,
                sidebar,
                muted_bar,
                nav_hi,
                card_bg,
                card_head,
                card_body,
                tap_fill,
                tap_stroke,
            ) = if dark {
                (
                    (0.14, 0.12, 0.11),
                    (0.18, 0.16, 0.14),
                    (0.30, 0.26, 0.23),
                    (0.34, 0.24, 0.16),
                    (0.18, 0.16, 0.14),
                    (0.36, 0.31, 0.27),
                    (0.26, 0.23, 0.20),
                    (0.95, 0.65, 0.33),
                    (0.14, 0.12, 0.11),
                )
            } else {
                (
                    (0.99, 0.95, 0.89),
                    (1., 0.99, 0.97),
                    (0.89, 0.85, 0.78),
                    (0.99, 0.89, 0.76),
                    (1., 1., 1.),
                    (0.85, 0.78, 0.69),
                    (0.93, 0.89, 0.83),
                    (0.54, 0.31, 0.1),
                    (1., 1., 1.),
                )
            };
            let (start, reduce, _, _, pair_length, nav_len) = *state_draw.borrow();
            let t = if reduce {
                4.
            } else {
                start.elapsed().as_secs_f64()
            };
            let unit = (f64::from(width) / 352.).min(1.);
            cr.translate((f64::from(width) - 352. * unit) / 2., 0.);
            cr.scale(unit, unit);
            cr.set_source_rgb(ground.0, ground.1, ground.2);
            cr.rectangle(0., 0., 352., 156.);
            let _ = cr.fill();
            cr.set_source_rgb(sidebar.0, sidebar.1, sidebar.2);
            cr.rectangle(0., 0., 105., 156.);
            let _ = cr.fill();
            cr.set_line_cap(gtk::cairo::LineCap::Round);
            let bar = |x: f64, y: f64, length: f64, thick: f64| {
                cr.set_line_width(thick);
                cr.move_to(x, y);
                cr.line_to(x + length, y);
                let _ = cr.stroke();
            };
            cr.set_source_rgb(muted_bar.0, muted_bar.1, muted_bar.2);
            for y in [25., 43., 61., 79.] {
                bar(18., y, 62., 6.);
            }
            cr.set_source_rgb(nav_hi.0, nav_hi.1, nav_hi.2);
            bar(52.5 - nav_len / 2., 111., nav_len, 30.);
            let tap = |x, y| {
                cr.new_sub_path();
                cr.set_source_rgb(tap_fill.0, tap_fill.1, tap_fill.2);
                cr.arc(x, y, 9., 0., std::f64::consts::TAU);
                let _ = cr.fill_preserve();
                cr.set_source_rgb(tap_stroke.0, tap_stroke.1, tap_stroke.2);
                cr.set_line_width(2.);
                let _ = cr.stroke();
            };
            if t < 1.15 {
                tap(91., 123.);
            }
            cr.translate(0., -86. * ((t - 1.25) / 0.75).clamp(0., 1.));
            for y in [30., 82., 134.] {
                cr.set_source_rgb(card_bg.0, card_bg.1, card_bg.2);
                bar(136., y, 184., 42.);
                cr.set_source_rgb(card_head.0, card_head.1, card_head.2);
                bar(136., y - 6., 75., 6.);
                cr.set_source_rgb(card_body.0, card_body.1, card_body.2);
                bar(136., y + 7., 153., 5.);
            }
            cr.set_source_rgb(0.91, 0.57, 0.23);
            bar(133., 207., pair_length, 32.);
            if (2.35..3.5).contains(&t) {
                tap(141. + pair_length, 217.);
            }
        });
    });
    overlay
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaving_is_local_and_idempotent() {
        let dir = std::env::temp_dir().join(format!("solstone-welcome-{}", std::process::id()));
        dismiss(&dir).unwrap();
        dismiss(&dir).unwrap();
        assert!(dir.join(DISMISSED).exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_file(dir.join(DISMISSED)).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn a_startup_file_is_not_an_owner_choice() {
        assert!(!has_choices(
            br#"{"config_version":2,"desktop_capture":false}"#
        ));
        assert!(!has_choices(
            br#"{"config_version":2,"desktop_capture":false,"stream":"laptop"}"#
        ));
        assert!(has_choices(br#"{"config_version":2}"#));
        assert!(has_choices(
            br#"{"config_version":2,"desktop_capture":true}"#
        ));
        assert!(has_choices(
            br#"{"desktop_capture":false,"audio_capture":false}"#
        ));
        assert!(has_choices(
            br#"{"desktop_capture":false,"start_paused":false}"#
        ));
        assert!(has_choices(b"invalid"));
        assert!(has_history(&IntakeFile::Refused));
        assert!(!has_history(&IntakeFile::Missing));
    }

    #[test]
    fn waiting_labels_use_the_catalog_plural() {
        use solstone_i18n::Value;
        for (n, expected) in [
            (0, "0 memories waiting"),
            (1, "1 memory waiting"),
            (3, "3 memories waiting"),
        ] {
            let label = solstone_i18n::render(
                "en-US",
                "linux.welcome.waiting",
                &[
                    ("count", Value::Cardinal(n)),
                    ("formatted", Value::String(&n.to_string())),
                ],
            );
            assert_eq!(label, expected);
        }
        for count in [0, 1, 3] {
            let label = Waiting::Count(count).label();
            assert!(label.contains(&crate::format::format_integer(count)));
            assert!(!label.contains("linux.welcome."));
        }
    }

    #[test]
    fn a_partial_sample_keeps_source_evidence_without_counting_it() {
        let sources = ["import".to_owned()];
        assert_eq!(
            Waiting::from_snapshot(None, &sources).with_imports(Some(3)),
            Waiting::ImportsOnly(3)
        );
        assert_eq!(
            Waiting::from_snapshot(None, &sources).with_imports(Some(0)),
            Waiting::Uncounted
        );
        assert_eq!(
            Waiting::from_snapshot(Some(5), &sources).with_imports(Some(3)),
            Waiting::Count(5)
        );
        assert_eq!(Waiting::from_snapshot(None, &[]), Waiting::Unknown);
        assert_eq!(Waiting::from_snapshot(Some(0), &[]), Waiting::Count(0));
        for n in [None, Some(-1), Some(0)] {
            assert_eq!(Waiting::from_snapshot(n, &sources), Waiting::Uncounted);
        }
        for n in [1, 3] {
            assert_eq!(Waiting::from_snapshot(Some(n), &sources), Waiting::Count(n));
        }
    }

    #[test]
    fn welcome_layout_adapts_for_horizontal_and_minimum_400x480_windows() {
        let wide = welcome_metrics(1180, 760);
        assert!(wide.horizontal);
        assert!(!wide.compact);
        assert_eq!((wide.art_width, wide.art_height), (294, 184));

        let threshold = welcome_metrics(760, 600);
        assert!(threshold.horizontal);
        assert!(!threshold.compact);

        let narrow_tall = welcome_metrics(759, 600);
        assert!(!narrow_tall.horizontal);
        assert!(!narrow_tall.compact);

        let min_win = welcome_metrics(400, 480);
        assert!(!min_win.horizontal);
        assert!(min_win.compact);
        assert!(min_win.art_height <= 112);
        assert!(min_win.art_width < 200);
        assert!(min_win.margin_bottom <= 8);
    }
}
