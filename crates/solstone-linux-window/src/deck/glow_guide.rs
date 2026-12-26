// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Interactive four-tile guide for Glow Settings replay (read-only, zero sensors).

use gtk::{cairo, gdk, glib, prelude::*};
use solstone_i18n::text;
use std::{
    cell::{Cell, RefCell},
    f64::consts::PI,
    rc::Rc,
};

pub(super) const TILE_COUNT: usize = 4;
const VIEWBOX_W: f64 = 240.0;
const VIEWBOX_H: f64 = 176.0;
pub(super) const INITIAL_MOUNT_OFFSET: f64 = 0.12;
pub(super) const MAX_FRAME_DT_MS: f64 = 80.0;
const CARD_MAX_W: i32 = 680;
const CARD_MIN_W: i32 = 280;
const CARD_MARGIN: i32 = 48;
const STAGE_HEIGHT: i32 = 118;
const TILE_GAP: i32 = 10;
const FALLBACK_VIEWPORT_W: i32 = 1280;
const FALLBACK_VIEWPORT_H: i32 = 800;
const CHROME_RESERVE_H: i32 = 200;
const MIN_SCROLL_H: i32 = 180;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GuideContext {
    /// Models the first-use context (implemented in the isolated helper).
    #[cfg_attr(not(test), allow(dead_code))]
    FirstUse,
    Replay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GuideScene {
    OpenLinux,
    ModeTypeDesktop,
    ModeVoiceDesktop,
    CloseDesktop,
}

pub(super) const SCENES: [GuideScene; TILE_COUNT] = [
    GuideScene::OpenLinux,
    GuideScene::ModeTypeDesktop,
    GuideScene::ModeVoiceDesktop,
    GuideScene::CloseDesktop,
];

impl GuideScene {
    pub(super) const fn duration_ms(self) -> f64 {
        match self {
            Self::OpenLinux | Self::CloseDesktop => 3500.0,
            Self::ModeTypeDesktop | Self::ModeVoiceDesktop => 3600.0,
        }
    }
}

pub(super) fn card_width_for(viewport_w: i32) -> i32 {
    (viewport_w - CARD_MARGIN).clamp(CARD_MIN_W, CARD_MAX_W)
}

pub(super) fn scroll_max_height_for(viewport_h: i32) -> i32 {
    (viewport_h - CARD_MARGIN - CHROME_RESERVE_H).max(MIN_SCROLL_H)
}

#[derive(Clone, Debug)]
pub(super) struct GuideState {
    active_idx: usize,
    user_paused: bool,
    reduced_motion: bool,
    mapped: bool,
    dismissed: bool,
    elapsed_ms: [f64; TILE_COUNT],
    last_frame_us: Option<i64>,
}

impl GuideState {
    pub(super) fn new(context: GuideContext, reduced_motion: bool) -> Self {
        let raw_idx = match context {
            GuideContext::FirstUse => 1,
            GuideContext::Replay => 0,
        };
        let active_idx = if raw_idx < TILE_COUNT { raw_idx } else { 0 };
        let mut elapsed_ms = [0.0; TILE_COUNT];
        elapsed_ms[active_idx] = INITIAL_MOUNT_OFFSET * SCENES[active_idx].duration_ms();
        Self {
            active_idx,
            user_paused: false,
            reduced_motion,
            mapped: false,
            dismissed: false,
            elapsed_ms,
            last_frame_us: None,
        }
    }

    pub(super) fn should_tick(&self) -> bool {
        !self.dismissed && self.mapped && !self.reduced_motion && !self.user_paused
    }

    pub(super) fn is_tile_active(&self, idx: usize) -> bool {
        !self.reduced_motion && self.active_idx == idx
    }

    pub(super) fn is_paused_visual(&self) -> bool {
        self.reduced_motion || self.user_paused
    }

    pub(super) fn pause_button_visible(&self) -> bool {
        !self.reduced_motion
    }

    pub(super) fn select_tile(&mut self, idx: usize) {
        if idx >= TILE_COUNT {
            return;
        }
        self.active_idx = idx;
        self.elapsed_ms[idx] = 0.0;
        if !self.reduced_motion && self.user_paused {
            self.user_paused = false;
            self.last_frame_us = None;
        }
    }

    pub(super) fn hover_tile(&mut self, idx: usize) {
        if idx >= TILE_COUNT {
            return;
        }
        self.active_idx = idx;
        self.elapsed_ms[idx] = 0.0;
    }

    pub(super) fn toggle_pause(&mut self) {
        if self.reduced_motion {
            return;
        }
        self.user_paused = !self.user_paused;
        self.last_frame_us = None;
    }

    pub(super) fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        self.last_frame_us = None;
    }

    pub(super) fn set_mapped(&mut self, mapped: bool) {
        self.mapped = mapped;
        self.last_frame_us = None;
    }

    pub(super) fn dismiss(&mut self) {
        self.dismissed = true;
        self.mapped = false;
        self.last_frame_us = None;
    }

    /// Returns `(normalized_t, is_static)` for `idx`.
    pub(super) fn tile_frame(&self, idx: usize) -> (f64, bool) {
        if idx >= TILE_COUNT || self.reduced_motion || idx != self.active_idx {
            return (0.0, true);
        }
        let dur = SCENES[idx].duration_ms();
        let t = if dur > 0.0 {
            (self.elapsed_ms[idx] / dur).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (t, false)
    }

    /// Advances the active tile by clamped frame delta and returns its index when ticking.
    pub(super) fn advance_frame(&mut self, frame_us: i64) -> Option<usize> {
        if !self.should_tick() {
            return None;
        }
        let dt_ms = match self.last_frame_us {
            Some(prev) if frame_us > prev => {
                ((frame_us - prev) as f64 / 1000.0).min(MAX_FRAME_DT_MS)
            }
            _ => 0.0,
        };
        self.last_frame_us = Some(frame_us);
        let idx = self.active_idx;
        let dur = SCENES[idx].duration_ms();
        let mut next = self.elapsed_ms[idx] + dt_ms;
        while next >= dur && dur > 0.0 {
            next -= dur;
        }
        self.elapsed_ms[idx] = next;
        Some(idx)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct GuideCopy {
    pub(super) window_title: &'static str,
    pub(super) title: &'static str,
    pub(super) body: &'static str,
    pub(super) cta: &'static str,
    pub(super) pause_a11y: &'static str,
    pub(super) play_a11y: &'static str,
    pub(super) tiles: [(&'static str, &'static str); TILE_COUNT],
    pub(super) footer: &'static str,
}

pub(super) fn replay_copy() -> GuideCopy {
    GuideCopy {
        window_title: text!("linux.glow.name"),
        title: text!("linux.glow.guide.desktop.title"),
        body: text!("linux.glow.guide.desktop.body"),
        cta: text!("linux.glow.guide.desktop.cta"),
        pause_a11y: text!("linux.glow.guide.motion.pause.a11y"),
        play_a11y: text!("linux.glow.guide.motion.play.a11y"),
        tiles: [
            (
                text!("linux.glow.guide.tile.open.title"),
                text!("linux.glow.guide.tile.open.caption.linux"),
            ),
            (
                text!("linux.glow.guide.tile.type.title"),
                text!("linux.glow.guide.tile.type.caption.desktop"),
            ),
            (
                text!("linux.glow.guide.tile.voice.title"),
                text!("linux.glow.guide.tile.voice.caption.winlinux"),
            ),
            (
                text!("linux.glow.guide.tile.finish.title"),
                text!("linux.glow.guide.tile.finish.caption.winlinux"),
            ),
        ],
        footer: text!("linux.glow.guide.footer.desktop"),
    }
}

/* ---- math & easing ---- */

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn inv(t: f64, a: f64, b: f64) -> f64 {
    if (b - a).abs() < f64::EPSILON {
        if t >= b { 1.0 } else { 0.0 }
    } else {
        ((t - a) / (b - a)).clamp(0.0, 1.0)
    }
}

fn ease_out(x: f64) -> f64 {
    let u = 1.0 - x.clamp(0.0, 1.0);
    1.0 - u * u * u
}

fn ease_in_out(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        let u = -2.0 * t + 2.0;
        1.0 - (u * u * u) / 2.0
    }
}

/* ---- palette ---- */

#[derive(Clone, Copy)]
struct Rgba(f64, f64, f64, f64);

const fn hex(rgb: u32, a: f64) -> Rgba {
    Rgba(
        ((rgb >> 16) & 0xFF) as f64 / 255.0,
        ((rgb >> 8) & 0xFF) as f64 / 255.0,
        (rgb & 0xFF) as f64 / 255.0,
        a,
    )
}

fn set_color(cr: &cairo::Context, c: Rgba, alpha_mul: f64) {
    cr.set_source_rgba(c.0, c.1, c.2, c.3 * alpha_mul);
}

#[derive(Clone, Copy)]
struct Palette {
    bezel: Rgba,
    bezel_stroke: Rgba,
    home_tile: Rgba,
    home_tile2: Rgba,
    bar_bg: Rgba,
    day_bg: Rgba,
    day_wash_a: Rgba,
    day_wash_b: Rgba,
    day_star: Rgba,
    day_ripple: Rgba,
    night_bg: Rgba,
    night_star: Rgba,
    night_text: Rgba,
    night_ripple: Rgba,
    edge_glow: Rgba,
    touch_stroke_day: Rgba,
    touch_stroke_night: Rgba,
    touch_trail: Rgba,
    cursor_fill: Rgba,
    cursor_stroke: Rgba,
    key_bg: Rgba,
    key_bevel: Rgba,
    key_stroke: Rgba,
    key_ink: Rgba,
    key_hit_bg: Rgba,
    key_hit_stroke: Rgba,
    key_hit_ink: Rgba,
    pip_bg: Rgba,
    pip_stroke: Rgba,
    pip_on_bg: Rgba,
    pip_on_stroke: Rgba,
    pip_on_ink: Rgba,
    pip_off_ink: Rgba,
    desk_bg: Rgba,
    desk_win: Rgba,
    desk_win_stroke: Rgba,
    ink: Rgba,
    soft: Rgba,
}

fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            bezel: hex(0x17120F, 1.0),
            bezel_stroke: hex(0x6E6453, 1.0),
            home_tile: hex(0x3D3229, 1.0),
            home_tile2: hex(0x352B23, 1.0),
            bar_bg: hex(0x221C19, 1.0),
            day_bg: hex(0xFEFCF7, 1.0),
            day_wash_a: hex(0xFFCC33, 0.34),
            day_wash_b: hex(0xE8913A, 0.14),
            day_star: hex(0xD47616, 1.0),
            day_ripple: hex(0xE8913A, 1.0),
            night_bg: hex(0x02060E, 1.0),
            night_star: hex(0xFCF3E4, 1.0),
            night_text: hex(0xFCF3E4, 1.0),
            night_ripple: hex(0xFCF3E4, 0.32),
            edge_glow: hex(0xE8913A, 0.36),
            touch_stroke_day: hex(0xA15F17, 1.0),
            touch_stroke_night: hex(0xFCF3E4, 1.0),
            touch_trail: hex(0xB06A1A, 1.0),
            cursor_fill: hex(0x1A1A1A, 1.0),
            cursor_stroke: hex(0xFEFCF8, 1.0),
            key_bg: hex(0x332820, 1.0),
            key_bevel: hex(0x15100C, 1.0),
            key_stroke: hex(0x5C5147, 1.0),
            key_ink: hex(0xFCF3E4, 1.0),
            key_hit_bg: hex(0x493524, 1.0),
            key_hit_stroke: hex(0xF2A451, 1.0),
            key_hit_ink: hex(0xFCF3E4, 1.0),
            pip_bg: hex(0x2B231C, 1.0),
            pip_stroke: hex(0x514840, 1.0),
            pip_on_bg: hex(0x493524, 1.0),
            pip_on_stroke: hex(0xF2A451, 1.0),
            pip_on_ink: hex(0xF2A451, 1.0),
            pip_off_ink: hex(0xB0A699, 1.0),
            desk_bg: hex(0x1D1713, 1.0),
            desk_win: hex(0x2E251E, 1.0),
            desk_win_stroke: hex(0x514840, 1.0),
            ink: hex(0xFCF3E4, 1.0),
            soft: hex(0xD0C6B8, 1.0),
        }
    } else {
        Palette {
            bezel: hex(0xFEFCF8, 1.0),
            bezel_stroke: hex(0x4A4239, 1.0),
            home_tile: hex(0xE5D8BF, 1.0),
            home_tile2: hex(0xECDFC8, 1.0),
            bar_bg: hex(0xEFE4CF, 1.0),
            day_bg: hex(0xFEFCF7, 1.0),
            day_wash_a: hex(0xFFCC33, 0.34),
            day_wash_b: hex(0xE8913A, 0.14),
            day_star: hex(0xD47616, 1.0),
            day_ripple: hex(0xE8913A, 1.0),
            night_bg: hex(0x02060E, 1.0),
            night_star: hex(0xFCF3E4, 1.0),
            night_text: hex(0xFCF3E4, 1.0),
            night_ripple: hex(0xFCF3E4, 0.32),
            edge_glow: hex(0xE8913A, 0.36),
            touch_stroke_day: hex(0xA15F17, 1.0),
            touch_stroke_night: hex(0xFCF3E4, 1.0),
            touch_trail: hex(0xA15F17, 1.0),
            cursor_fill: hex(0x1A1A1A, 1.0),
            cursor_stroke: hex(0xFEFCF8, 1.0),
            key_bg: hex(0xFEFCF8, 1.0),
            key_bevel: hex(0xD5C7AC, 1.0),
            key_stroke: hex(0xCFC0A4, 1.0),
            key_ink: hex(0x1A1A1A, 1.0),
            key_hit_bg: hex(0xFBEFDD, 1.0),
            key_hit_stroke: hex(0xB06A1A, 1.0),
            key_hit_ink: hex(0x1A1A1A, 1.0),
            pip_bg: hex(0xFEFCF8, 1.0),
            pip_stroke: hex(0xDFD2B8, 1.0),
            pip_on_bg: hex(0xFBEFDD, 1.0),
            pip_on_stroke: hex(0xB06A1A, 1.0),
            pip_on_ink: hex(0xA15F17, 1.0),
            pip_off_ink: hex(0x6E6453, 1.0),
            desk_bg: hex(0xE6DAC2, 1.0),
            desk_win: hex(0xFEFCF8, 1.0),
            desk_win_stroke: hex(0xC9B99B, 1.0),
            ink: hex(0x1A1A1A, 1.0),
            soft: hex(0x5B5246, 1.0),
        }
    }
}

/* ---- Cairo primitives ---- */

fn round_rect_at(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let _ = cr.save();
    cr.translate(x, y);
    super::glow::rounded_rect(cr, w, h, r.max(0.0));
    let _ = cr.restore();
}

fn quad_to(cr: &cairo::Context, x0: f64, y0: f64, cx: f64, cy: f64, x1: f64, y1: f64) {
    cr.curve_to(
        x0 + (2.0 / 3.0) * (cx - x0),
        y0 + (2.0 / 3.0) * (cy - y0),
        x1 + (2.0 / 3.0) * (cx - x1),
        y1 + (2.0 / 3.0) * (cy - y1),
        x1,
        y1,
    );
}

fn draw_sun_mark(cr: &cairo::Context, cx: f64, cy: f64, size: f64, fill: Rgba, alpha: f64) {
    let _ = cr.save();
    cr.translate(cx, cy);
    let sc = size / 27.0;
    cr.scale(sc, sc);
    set_color(cr, fill, alpha);
    const A_RIGHT: f64 = -1.282_758_425_3;
    const A_LEFT: f64 = -1.858_834_228_3;
    for i in 0..10 {
        let _ = cr.save();
        cr.rotate(f64::from(i) * (2.0 * PI / 10.0));
        cr.move_to(0.0, -13.5);
        quad_to(cr, 0.0, -13.5, 1.058, -10.992, 2.59, -8.743);
        cr.arc_negative(0.0, 0.0, 9.118, A_RIGHT, A_LEFT);
        quad_to(cr, -2.59, -8.743, -1.058, -10.992, 0.0, -13.5);
        cr.close_path();
        let _ = cr.fill();
        let _ = cr.restore();
    }
    cr.new_path();
    cr.arc(0.0, 0.0, 6.5, 0.0, 2.0 * PI);
    cr.set_line_width(2.0);
    let _ = cr.stroke();
    let _ = cr.restore();
}

#[allow(clippy::too_many_arguments)]
fn draw_day_sky(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    p: &Palette,
    ripple_phase: f64,
    max_r: f64,
) {
    let _ = cr.save();
    set_color(cr, p.day_bg, 1.0);
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();

    let _ = cr.save();
    cr.translate(x, y);
    cr.scale(w, h);
    let rg = cairo::RadialGradient::new(0.5, 0.46, 0.0, 0.5, 0.46, 0.62);
    rg.add_color_stop_rgba(
        0.0,
        p.day_wash_a.0,
        p.day_wash_a.1,
        p.day_wash_a.2,
        p.day_wash_a.3,
    );
    rg.add_color_stop_rgba(
        0.56,
        p.day_wash_b.0,
        p.day_wash_b.1,
        p.day_wash_b.2,
        p.day_wash_b.3,
    );
    rg.add_color_stop_rgba(1.0, p.day_bg.0, p.day_bg.1, p.day_bg.2, 0.0);
    let _ = cr.set_source(&rg);
    cr.rectangle(0.0, 0.0, 1.0, 1.0);
    let _ = cr.fill();
    let _ = cr.restore();

    const STARS: [(f64, f64, f64); 7] = [
        (0.22, 0.28, 1.6),
        (0.74, 0.24, 1.3),
        (0.32, 0.68, 1.4),
        (0.78, 0.72, 1.7),
        (0.18, 0.56, 1.1),
        (0.62, 0.34, 1.1),
        (0.54, 0.78, 1.2),
    ];
    set_color(cr, p.day_star, 0.42);
    for (fx, fy, r) in STARS {
        cr.new_sub_path();
        cr.arc(x + w * fx, y + h * fy, r, 0.0, 2.0 * PI);
    }
    let _ = cr.fill();

    for (ph, lw) in [(ripple_phase, 1.5), (ripple_phase - 0.34, 1.2)] {
        if ph > 0.0 && ph < 1.0 {
            let r = 6.0 + ease_out(ph) * (max_r - 6.0);
            let a = (ph * PI).sin() * 0.62;
            set_color(cr, p.day_ripple, a);
            cr.set_line_width(lw);
            cr.new_path();
            cr.arc(x + w * 0.5, y + h * 0.5, r, 0.0, 2.0 * PI);
            let _ = cr.stroke();
        }
    }
    let _ = cr.restore();
}

fn draw_night_sky(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, p: &Palette) {
    set_color(cr, p.night_bg, 1.0);
    cr.rectangle(x, y, w, h);
    let _ = cr.fill();

    const STARS: [(f64, f64, f64, f64); 8] = [
        (0.16, 0.20, 1.1, 0.55),
        (0.34, 0.14, 0.9, 0.40),
        (0.68, 0.18, 1.2, 0.60),
        (0.84, 0.28, 0.95, 0.45),
        (0.20, 0.44, 1.0, 0.38),
        (0.82, 0.52, 1.1, 0.50),
        (0.28, 0.72, 0.9, 0.40),
        (0.72, 0.76, 1.0, 0.45),
    ];
    for (fx, fy, r, op) in STARS {
        set_color(cr, p.night_star, op);
        cr.new_path();
        cr.arc(x + w * fx, y + h * fy, r, 0.0, 2.0 * PI);
        let _ = cr.fill();
    }
}

#[derive(Clone, Copy)]
struct ShellRect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

fn begin_desktop_shell(
    cr: &cairo::Context,
    cx: f64,
    cy: f64,
    w: f64,
    h: f64,
    p: &Palette,
) -> ShellRect {
    let sh = ShellRect {
        x: cx - w * 0.5,
        y: cy - h * 0.5,
        w,
        h,
    };
    let r = 8.0;

    set_color(cr, p.bezel_stroke, 0.35);
    round_rect_at(cr, cx - 12.0, sh.y + h + 2.5, 24.0, 6.0, 1.0);
    let _ = cr.fill();
    set_color(cr, p.bezel_stroke, 0.50);
    round_rect_at(cr, cx - 26.0, sh.y + h + 8.0, 52.0, 2.6, 1.3);
    let _ = cr.fill();

    round_rect_at(cr, sh.x - 2.5, sh.y - 2.5, w + 5.0, h + 5.0, r + 2.0);
    set_color(cr, p.bezel, 1.0);
    let _ = cr.fill_preserve();
    set_color(cr, p.bezel_stroke, 1.0);
    cr.set_line_width(2.0);
    let _ = cr.stroke();

    let _ = cr.save();
    round_rect_at(cr, sh.x, sh.y, w, h, r);
    cr.clip();
    sh
}

#[allow(clippy::too_many_arguments)]
fn draw_cursor(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    op: f64,
    scale: f64,
    rip_phase: f64,
    on_night: bool,
    p: &Palette,
) {
    if op <= 0.001 {
        return;
    }
    let _ = cr.save();
    let grouped = op < 0.999;
    if grouped {
        cr.push_group();
    }
    cr.translate(x, y);

    if rip_phase > 0.0 && rip_phase < 1.0 {
        let r = 2.0 + ease_out(rip_phase) * 12.0;
        let a = (1.0 - rip_phase) * 0.72;
        set_color(
            cr,
            if on_night {
                p.touch_stroke_night
            } else {
                p.touch_stroke_day
            },
            a,
        );
        cr.set_line_width(1.5);
        cr.new_path();
        cr.arc(0.0, 0.0, r, 0.0, 2.0 * PI);
        let _ = cr.stroke();
    }

    cr.scale(scale, scale);
    cr.new_path();
    cr.move_to(0.0, 0.0);
    cr.line_to(0.0, 12.2);
    cr.line_to(3.1, 9.5);
    cr.line_to(5.3, 14.1);
    cr.line_to(7.1, 13.2);
    cr.line_to(4.9, 8.7);
    cr.line_to(8.8, 8.6);
    cr.close_path();
    set_color(cr, p.cursor_fill, 1.0);
    let _ = cr.fill_preserve();
    set_color(cr, p.cursor_stroke, 1.0);
    cr.set_line_width(1.25);
    cr.set_line_join(cairo::LineJoin::Round);
    let _ = cr.stroke();

    if grouped {
        let _ = cr.pop_group_to_source();
        let _ = cr.paint_with_alpha(op.clamp(0.0, 1.0));
    }
    let _ = cr.restore();
}

fn keycap_font_size(label: &str) -> f64 {
    if label.len() > 2 { 8.5 } else { 10.5 }
}

fn keycap_measure_width(cr: &cairo::Context, label: &str) -> f64 {
    let min_w = match label.len() {
        6.. => 46.0,
        4..=5 => 34.0,
        3 => 28.0,
        _ => 22.0,
    };
    if label.is_empty() {
        return min_w;
    }
    cr.select_font_face(
        "sans-serif",
        cairo::FontSlant::Normal,
        cairo::FontWeight::Bold,
    );
    cr.set_font_size(keycap_font_size(label));
    if let Ok(ext) = cr.text_extents(label) {
        (ext.x_advance() + 10.0).max(min_w)
    } else {
        min_w
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_keycap(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    label: &str,
    pressed: f64,
    p: &Palette,
) {
    let pr = pressed.clamp(0.0, 1.0);
    let dy = pr * 2.0;
    let hit = pr > 0.35;

    set_color(cr, p.key_bevel, 1.0 - pr * 0.55);
    round_rect_at(cr, x, y + 2.5, w, h, 4.5);
    let _ = cr.fill();

    round_rect_at(cr, x, y + dy, w, h, 4.5);
    set_color(cr, if hit { p.key_hit_bg } else { p.key_bg }, 1.0);
    let _ = cr.fill_preserve();
    set_color(cr, if hit { p.key_hit_stroke } else { p.key_stroke }, 1.0);
    cr.set_line_width(1.1);
    let _ = cr.stroke();

    if !label.is_empty() {
        cr.select_font_face(
            "sans-serif",
            cairo::FontSlant::Normal,
            cairo::FontWeight::Bold,
        );
        cr.set_font_size(keycap_font_size(label));
        if let Ok(ext) = cr.text_extents(label) {
            let tx = x + (w - ext.width()) * 0.5 - ext.x_bearing();
            let ty = y + dy + h * 0.5 - (ext.height() * 0.5 + ext.y_bearing()) + 0.5;
            set_color(cr, if hit { p.key_hit_ink } else { p.key_ink }, 1.0);
            cr.move_to(tx, ty);
            let _ = cr.show_text(label);
        }
    }
}

fn draw_keycap_row(
    cr: &cairo::Context,
    cx: f64,
    y: f64,
    labels: &[&str],
    pressed: f64,
    p: &Palette,
) {
    let gap = 5.0;
    let widths: Vec<f64> = labels.iter().map(|l| keycap_measure_width(cr, l)).collect();
    let total: f64 = widths.iter().sum::<f64>()
        + if labels.len() > 1 {
            gap * (labels.len() - 1) as f64
        } else {
            0.0
        };
    let mut cur = cx - total * 0.5;
    for (label, w) in labels.iter().zip(widths) {
        draw_keycap(cr, cur, y, w, 20.0, label, pressed, p);
        cur += w + gap;
    }
}

fn draw_mic_pip(cr: &cairo::Context, cx: f64, cy: f64, muted: bool, p: &Palette) {
    round_rect_at(cr, cx - 14.0, cy - 10.0, 28.0, 20.0, 10.0);
    set_color(cr, if muted { p.pip_bg } else { p.pip_on_bg }, 1.0);
    let _ = cr.fill_preserve();
    set_color(cr, if muted { p.pip_stroke } else { p.pip_on_stroke }, 1.0);
    cr.set_line_width(1.2);
    let _ = cr.stroke();

    let col = if muted { p.pip_off_ink } else { p.pip_on_ink };
    set_color(cr, col, 1.0);
    round_rect_at(cr, cx - 2.3, cy - 5.2, 4.6, 7.4, 2.3);
    let _ = cr.fill();

    cr.set_line_width(1.3);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.new_path();
    cr.arc(cx, cy - 0.5, 4.4, 0.0, PI);
    let _ = cr.stroke();

    cr.new_path();
    cr.move_to(cx, cy + 3.9);
    cr.line_to(cx, cy + 6.0);
    let _ = cr.stroke();

    if muted {
        set_color(cr, p.pip_off_ink, 1.0);
        cr.set_line_width(1.6);
        cr.new_path();
        cr.move_to(cx - 5.8, cy + 5.6);
        cr.line_to(cx + 5.8, cy - 5.6);
        let _ = cr.stroke();
    }
}

fn draw_arrow_head(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    angle_deg: f64,
    color: Rgba,
    alpha: f64,
    size: f64,
) {
    let _ = cr.save();
    cr.translate(x, y);
    cr.rotate(angle_deg.to_radians());
    set_color(cr, color, alpha);
    cr.set_line_width(1.8);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.new_path();
    cr.move_to(-size, -size * 0.72);
    cr.line_to(0.0, 0.0);
    cr.line_to(-size, size * 0.72);
    let _ = cr.stroke();
    let _ = cr.restore();
}

/* ---- 4 Linux desktop scenes ---- */

fn draw_open_linux(cr: &cairo::Context, t: f64, is_static: bool, p: &Palette) {
    let sh = begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    set_color(cr, p.desk_bg, 1.0);
    cr.rectangle(sh.x, sh.y, sh.w, sh.h);
    let _ = cr.fill();

    set_color(cr, p.bar_bg, 1.0);
    cr.rectangle(sh.x, sh.y, sh.w, 12.0);
    let _ = cr.fill();
    draw_sun_mark(cr, sh.x + sh.w - 14.0, sh.y + 6.0, 7.5, p.ink, 0.55);

    let (wx, wy, ww, wh) = (sh.x + 34.0, sh.y + 24.0, 106.0, 66.0);
    round_rect_at(cr, wx, wy, ww, wh, 5.0);
    set_color(cr, p.desk_win, 1.0);
    let _ = cr.fill_preserve();
    set_color(cr, p.desk_win_stroke, 1.0);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    set_color(cr, p.home_tile, 1.0);
    round_rect_at(cr, wx + 10.0, wy + 12.0, 34.0, 4.5, 2.0);
    let _ = cr.fill();
    set_color(cr, p.home_tile2, 1.0);
    round_rect_at(cr, wx + 10.0, wy + 24.0, 40.0, 28.0, 4.0);
    let _ = cr.fill();
    set_color(cr, p.home_tile, 1.0);
    round_rect_at(cr, wx + 56.0, wy + 24.0, 40.0, 28.0, 4.0);
    let _ = cr.fill();

    let (gx, gy, gw, gh, gr, glow_op, rip, hit) = if is_static {
        (wx, wy, ww, wh, 5.0, 0.55, 0.0, 0.95)
    } else {
        let hit = ease_out(inv(t, 0.16, 0.22)) * (1.0 - ease_out(inv(t, 0.30, 0.38)));
        let exp_t = ease_out(inv(t, 0.26, 0.46));
        let reset = ease_in_out(inv(t, 0.82, 0.90));
        (
            lerp(wx, sh.x, exp_t),
            lerp(wy, sh.y, exp_t),
            lerp(ww, sh.w, exp_t),
            lerp(wh, sh.h, exp_t),
            lerp(5.0, 8.0, exp_t),
            ease_out(inv(t, 0.24, 0.30)) * (1.0 - reset),
            inv(t, 0.46, 0.82),
            hit,
        )
    };

    if glow_op > 0.001 {
        let _ = cr.save();
        round_rect_at(cr, gx, gy, gw, gh, gr);
        cr.clip();
        if glow_op < 0.999 {
            cr.push_group();
            draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, rip, 54.0);
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(glow_op);
        } else {
            draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, rip, 54.0);
        }
        let _ = cr.restore();
    }
    let _ = cr.restore();

    if is_static {
        let corners = [
            (wx - 4.0, wy - 4.0, wx - 16.0, wy - 10.0, -148.0),
            (wx + ww + 4.0, wy - 4.0, wx + ww + 16.0, wy - 10.0, -32.0),
            (wx - 4.0, wy + wh + 4.0, wx - 16.0, wy + wh + 10.0, 148.0),
            (
                wx + ww + 4.0,
                wy + wh + 4.0,
                wx + ww + 16.0,
                wy + wh + 10.0,
                32.0,
            ),
        ];
        for (x1, y1, x2, y2, angle) in corners {
            let _ = cr.save();
            set_color(cr, p.touch_trail, 0.9);
            cr.set_line_width(1.6);
            cr.set_dash(&[2.5, 2.5], 0.0);
            cr.new_path();
            cr.move_to(x1, y1);
            cr.line_to(x2, y2);
            let _ = cr.stroke();
            let _ = cr.restore();
            draw_arrow_head(cr, x2, y2, angle, p.touch_trail, 0.9, 3.6);
        }
    }

    draw_keycap_row(cr, 120.0, 148.0, &["Ctrl", "G"], hit, p);
}

fn draw_mode_type(cr: &cairo::Context, t: f64, is_static: bool, p: &Palette) {
    let sh = begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    let (is_night, night_op);
    let mut day_rip = 0.0;
    let (mut l1_x, mut l1_w) = (120.0, 0.0);
    let (mut l2_x, mut l2_w) = (120.0, 0.0);
    let (mut caret_x, mut caret_y, mut caret_op) = (120.0, 64.0, 1.0);
    let (mut n_rip_r, mut n_rip_op) = (4.0, 0.0);
    let (mut k1_p, mut k2_p, mut k3_p) = (0.0, 0.0, 0.0);
    let (mut cur_x, mut cur_y, mut cur_op, mut cur_sc, mut cur_rip) = (120.0, 74.0, 0.0, 1.0, 0.0);

    if is_static {
        is_night = true;
        night_op = 1.0;
        l1_x = 92.0;
        l1_w = 56.0;
        l2_x = 104.0;
        l2_w = 32.0;
        caret_x = 139.0;
        caret_y = 74.0;
        caret_op = 1.0;
        k2_p = 0.95;
    } else {
        let reset = ease_in_out(inv(t, 0.80, 0.92));
        is_night = t >= 0.28 && reset < 0.5;
        night_op = if is_night {
            1.0 - inv(t, 0.80, 0.86)
        } else {
            0.0
        };
        if !is_night {
            day_rip = inv(t, 0.0, 0.28);
        } else {
            l1_w = ease_out(inv(t, 0.30, 0.48)) * 68.0;
            l1_x = 120.0 - l1_w * 0.5;
            l2_w = ease_out(inv(t, 0.50, 0.64)) * 44.0;
            l2_x = 120.0 - l2_w * 0.5;
            let on2 = l2_w > 0.5;
            caret_x = if on2 {
                120.0 + l2_w * 0.5 + 2.0
            } else {
                120.0 + l1_w * 0.5 + 2.0
            };
            caret_y = if on2 { 74.0 } else { 64.0 };
            caret_op = if (t * 40.0).sin() > -0.25 { 0.95 } else { 0.2 };
            let rph = inv(t, 0.34, 0.58);
            n_rip_r = 4.0 + ease_out(rph) * 34.0;
            n_rip_op = (rph * PI).sin() * 0.42;
            k1_p = (inv(t, 0.30, 0.40) * PI).sin();
            k2_p = (inv(t, 0.40, 0.50) * PI).sin();
            k3_p = (inv(t, 0.50, 0.60) * PI).sin();
        }
        let m = ease_in_out(inv(t, 0.14, 0.25));
        let click = inv(t, 0.25, 0.33);
        cur_op = ease_out(inv(t, 0.10, 0.16)) * (1.0 - ease_out(inv(t, 0.32, 0.40)));
        cur_x = lerp(154.0, 120.0, m);
        cur_y = lerp(96.0, 72.0, m);
        cur_sc = if click > 0.0 && click < 0.45 {
            0.88
        } else {
            1.0
        };
        cur_rip = click;
    }

    draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, day_rip, 52.0);
    if night_op > 0.001 {
        let grouped = night_op < 0.999;
        if grouped {
            cr.push_group();
        }
        draw_night_sky(cr, sh.x, sh.y, sh.w, sh.h, p);
        if n_rip_op > 0.001 {
            set_color(cr, p.night_ripple, n_rip_op);
            cr.set_line_width(1.2);
            cr.new_path();
            cr.arc(caret_x, caret_y + 4.0, n_rip_r, 0.0, 2.0 * PI);
            let _ = cr.stroke();
        }
        if l1_w > 0.0 {
            set_color(cr, p.night_text, 0.9);
            round_rect_at(cr, l1_x, 66.0, l1_w, 4.0, 2.0);
            let _ = cr.fill();
        }
        if l2_w > 0.0 {
            set_color(cr, p.night_text, 0.72);
            round_rect_at(cr, l2_x, 76.0, l2_w, 4.0, 2.0);
            let _ = cr.fill();
        }
        set_color(cr, p.night_text, caret_op);
        round_rect_at(cr, caret_x, caret_y, 1.5, 9.0, 0.75);
        let _ = cr.fill();
        if grouped {
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(night_op);
        }
    }
    let _ = cr.restore();

    draw_keycap(cr, 86.0, 148.0, 20.0, 18.0, "", k1_p, p);
    draw_keycap(cr, 110.0, 148.0, 20.0, 18.0, "", k2_p, p);
    draw_keycap(cr, 134.0, 148.0, 20.0, 18.0, "", k3_p, p);
    draw_mic_pip(cr, 194.0, 157.0, is_night, p);
    draw_cursor(cr, cur_x, cur_y, cur_op, cur_sc, cur_rip, is_night, p);
}

fn draw_mode_voice(cr: &cairo::Context, t: f64, is_static: bool, p: &Palette) {
    let sh = begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    let (show_night, mic_muted, edge_op, day_rip, cur_x, cur_y, cur_op, cur_sc, cur_rip) =
        if is_static {
            (
                true,
                false,
                0.78,
                0.0,
                sh.x + 11.0,
                sh.y + sh.h * 0.48,
                1.0,
                0.94,
                0.35,
            )
        } else {
            let reset = ease_in_out(inv(t, 0.80, 0.92));
            let is_day = t >= 0.34 && reset < 0.5;
            let show_night = !is_day;
            let edge_op = if show_night {
                ease_out(inv(t, 0.14, 0.24)) * 0.82
            } else {
                0.0
            };
            let day_rip = if is_day { inv(t, 0.35, 0.78) } else { 0.0 };
            let m = ease_in_out(inv(t, 0.16, 0.30));
            let click = inv(t, 0.30, 0.38);
            let cur_op = ease_out(inv(t, 0.10, 0.18)) * (1.0 - ease_out(inv(t, 0.42, 0.52)));
            (
                show_night,
                !is_day,
                edge_op,
                day_rip,
                lerp(sh.x + 56.0, sh.x + 10.0, m),
                lerp(sh.y + 66.0, sh.y + 54.0, m),
                cur_op,
                if click > 0.0 && click < 0.45 {
                    0.88
                } else {
                    1.0
                },
                click,
            )
        };

    draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, day_rip, 54.0);
    if show_night {
        draw_night_sky(cr, sh.x, sh.y, sh.w, sh.h, p);
        set_color(cr, p.night_text, 0.85);
        round_rect_at(cr, 90.0, 66.0, 60.0, 4.0, 2.0);
        let _ = cr.fill();
        set_color(cr, p.night_text, 0.68);
        round_rect_at(cr, 102.0, 76.0, 36.0, 4.0, 2.0);
        let _ = cr.fill();
        if edge_op > 0.001 {
            set_color(cr, p.edge_glow, edge_op);
            cr.set_line_width(16.0);
            round_rect_at(cr, sh.x + 8.0, sh.y + 8.0, sh.w - 16.0, sh.h - 16.0, 4.0);
            let _ = cr.stroke();
        }
    }
    let _ = cr.restore();

    draw_keycap_row(cr, 108.0, 148.0, &["Ctrl", "Shift", "M"], 0.0, p);
    draw_mic_pip(cr, 194.0, 157.0, mic_muted, p);
    draw_cursor(cr, cur_x, cur_y, cur_op, cur_sc, cur_rip, show_night, p);
}

fn draw_close_desktop(cr: &cairo::Context, t: f64, is_static: bool, p: &Palette) {
    let sh = begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    set_color(cr, p.desk_bg, 1.0);
    cr.rectangle(sh.x, sh.y, sh.w, sh.h);
    let _ = cr.fill();
    round_rect_at(cr, sh.x + 28.0, sh.y + 22.0, 102.0, 64.0, 5.0);
    set_color(cr, p.desk_win, 1.0);
    let _ = cr.fill_preserve();
    set_color(cr, p.desk_win_stroke, 1.0);
    cr.set_line_width(1.0);
    let _ = cr.stroke();
    set_color(cr, p.home_tile, 1.0);
    round_rect_at(cr, sh.x + 36.0, sh.y + 34.0, 34.0, 4.0, 2.0);
    let _ = cr.fill();

    let (bx, by) = (sh.x + sh.w - 13.0, sh.y + 13.0);
    let (glow_op, btn_op, day_rip, cur_x, cur_y, cur_op, cur_sc, cur_rip) = if is_static {
        (1.0, 1.0, 0.0, bx, by, 1.0, 0.94, 0.3)
    } else {
        let m = ease_in_out(inv(t, 0.14, 0.32));
        let reveal = ease_out(inv(t, 0.24, 0.34));
        let click = inv(t, 0.36, 0.44);
        let dismiss = ease_out(inv(t, 0.40, 0.50));
        let reset = ease_in_out(inv(t, 0.80, 0.92));
        let glow_op = ((1.0 - dismiss) + reset * dismiss).clamp(0.0, 1.0);
        let btn_op = reveal * (1.0 - dismiss);
        let cur_op = ease_out(inv(t, 0.10, 0.16)) * (1.0 - ease_out(inv(t, 0.46, 0.56)));
        (
            glow_op,
            btn_op,
            inv(t, 0.0, 0.30),
            lerp(sh.x + 116.0, bx, m),
            lerp(sh.y + 62.0, by, m),
            cur_op,
            if click > 0.0 && click < 0.45 {
                0.86
            } else {
                1.0
            },
            click,
        )
    };

    if glow_op > 0.001 {
        let grouped = glow_op < 0.999;
        if grouped {
            cr.push_group();
        }
        draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, day_rip, 48.0);
        if btn_op > 0.001 {
            cr.new_path();
            cr.arc(bx, by, 7.5, 0.0, 2.0 * PI);
            set_color(cr, hex(0xFEFCF7, 1.0), btn_op);
            let _ = cr.fill_preserve();
            set_color(cr, hex(0xD5C6AA, 1.0), btn_op);
            cr.set_line_width(1.0);
            let _ = cr.stroke();

            set_color(cr, hex(0x1A1A1A, 1.0), btn_op);
            cr.set_line_width(1.4);
            cr.set_line_cap(cairo::LineCap::Round);
            cr.new_path();
            cr.move_to(bx - 2.8, by - 2.8);
            cr.line_to(bx + 2.8, by + 2.8);
            cr.move_to(bx + 2.8, by - 2.8);
            cr.line_to(bx - 2.8, by + 2.8);
            let _ = cr.stroke();
        }
        if grouped {
            let _ = cr.pop_group_to_source();
            let _ = cr.paint_with_alpha(glow_op);
        }
    }
    let _ = cr.restore();

    draw_cursor(cr, cur_x, cur_y, cur_op, cur_sc, cur_rip, false, p);
    draw_keycap_row(cr, 120.0, 148.0, &["esc", "Ctrl+W"], 0.0, p);
}

pub(super) fn draw_scene(
    cr: &cairo::Context,
    width: f64,
    height: f64,
    scene: GuideScene,
    t: f64,
    is_static: bool,
    dark: bool,
) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let p = palette(dark);
    let scale = (width / VIEWBOX_W).min(height / VIEWBOX_H);
    let dx = (width - VIEWBOX_W * scale) * 0.5;
    let dy = (height - VIEWBOX_H * scale) * 0.5;
    let nt = t.clamp(0.0, 1.0);

    let _ = cr.save();
    cr.translate(dx, dy);
    cr.scale(scale, scale);
    match scene {
        GuideScene::OpenLinux => draw_open_linux(cr, nt, is_static, &p),
        GuideScene::ModeTypeDesktop => draw_mode_type(cr, nt, is_static, &p),
        GuideScene::ModeVoiceDesktop => draw_mode_voice(cr, nt, is_static, &p),
        GuideScene::CloseDesktop => draw_close_desktop(cr, nt, is_static, &p),
    }
    let _ = cr.restore();
}

fn draw_motion_glyph(cr: &cairo::Context, width: f64, height: f64, paused: bool, dark: bool) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let p = palette(dark);
    let (cx, cy) = (width * 0.5, height * 0.5);
    let _ = cr.save();
    set_color(cr, p.soft, 1.0);
    if paused {
        cr.new_path();
        cr.move_to(cx - 2.6, cy - 4.8);
        cr.line_to(cx + 4.4, cy);
        cr.line_to(cx - 2.6, cy + 4.8);
        cr.close_path();
        cr.set_line_join(cairo::LineJoin::Round);
        let _ = cr.fill();
    } else {
        round_rect_at(cr, cx - 3.6, cy - 4.8, 2.4, 9.6, 0.8);
        let _ = cr.fill();
        round_rect_at(cr, cx + 1.2, cy - 4.8, 2.4, 9.6, 0.8);
        let _ = cr.fill();
    }
    let _ = cr.restore();
}

/* ---- GTK4 Settings replay dialog ---- */

fn make_tile_button(title: &str, caption: &str) -> gtk::ToggleButton {
    let label = glib::markup_escape_text(title);
    let desc = glib::markup_escape_text(caption);
    let interface = format!(
        r#"<interface><object class="GtkToggleButton" id="tile">
          <accessibility>
            <property name="label">{label}</property>
            <property name="description">{desc}</property>
          </accessibility>
        </object></interface>"#
    );
    gtk::Builder::from_string(&interface)
        .object("tile")
        .expect("tile button interface names its tile")
}

fn make_decorative_area() -> gtk::DrawingArea {
    const INTERFACE: &str = r#"<interface><object class="GtkDrawingArea" id="area">
      <property name="accessible-role">presentation</property>
      <property name="focusable">false</property>
      <accessibility><state name="hidden">true</state></accessibility>
    </object></interface>"#;
    gtk::Builder::from_string(INTERFACE)
        .object("area")
        .expect("decorative area interface names its area")
}

fn make_label(
    content: &str,
    css_class: &str,
    xalign: f32,
    justify: gtk::Justification,
) -> gtk::Label {
    let lbl = gtk::Label::new(Some(content));
    crate::format::wrap_label(&lbl);
    lbl.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    lbl.set_xalign(xalign);
    lbl.set_justify(justify);
    lbl.add_css_class(css_class);
    lbl
}

fn is_real_pointer(ctrl: &gtk::EventControllerMotion) -> bool {
    if ctrl
        .current_event()
        .is_some_and(|ev| ev.is_pointer_emulated())
    {
        return false;
    }
    if ctrl
        .current_event_device()
        .is_some_and(|dev| dev.source() == gdk::InputSource::Touchscreen)
    {
        return false;
    }
    true
}

fn seed_viewport_size(window: &gtk::ApplicationWindow) -> (i32, i32) {
    let display = gtk::prelude::WidgetExt::display(window);
    if let Some(surface) = window.surface()
        && let Some(monitor) = display.monitor_at_surface(&surface)
    {
        let geo = monitor.geometry();
        if geo.width() > 0 && geo.height() > 0 {
            return (geo.width(), geo.height());
        }
    }
    let monitors = display.monitors();
    if monitors.n_items() > 0
        && let Some(obj) = monitors.item(0)
        && let Ok(monitor) = obj.downcast::<gdk::Monitor>()
    {
        let geo = monitor.geometry();
        if geo.width() > 0 && geo.height() > 0 {
            return (geo.width(), geo.height());
        }
    }
    let ww = window.width();
    let wh = window.height();
    (
        if ww > 0 { ww } else { FALLBACK_VIEWPORT_W },
        if wh > 0 { wh } else { FALLBACK_VIEWPORT_H },
    )
}

struct ReplayController {
    state: RefCell<GuideState>,
    copy: GuideCopy,
    syncing: Cell<bool>,
    pointer_moved: Cell<bool>,
    pointer_origin: Cell<Option<(f64, f64)>>,
    tick_id: RefCell<Option<gtk::TickCallbackId>>,
    settings_sig: RefCell<Option<(gtk::Settings, glib::SignalHandlerId)>>,
    surface_sig: RefCell<Option<(gdk::Surface, glib::SignalHandlerId)>>,
    card: glib::WeakRef<gtk::Box>,
    scroller: glib::WeakRef<gtk::ScrolledWindow>,
    pause_btn: glib::WeakRef<gtk::Button>,
    pause_sr: glib::WeakRef<gtk::Label>,
    pause_glyph: glib::WeakRef<gtk::DrawingArea>,
    tiles: [glib::WeakRef<gtk::ToggleButton>; TILE_COUNT],
    stages: [glib::WeakRef<gtk::DrawingArea>; TILE_COUNT],
}

impl ReplayController {
    fn stop_tick(&self) {
        if let Some(id) = self.tick_id.borrow_mut().take() {
            id.remove();
        }
        self.state.borrow_mut().last_frame_us = None;
    }

    fn disconnect_surface(&self) {
        if let Some((surface, id)) = self.surface_sig.borrow_mut().take() {
            surface.disconnect(id);
        }
    }

    fn disconnect_settings(&self) {
        if let Some((settings, id)) = self.settings_sig.borrow_mut().take() {
            settings.disconnect(id);
        }
    }

    fn cleanup(&self) {
        self.state.borrow_mut().dismiss();
        self.stop_tick();
        self.disconnect_surface();
        self.disconnect_settings();
    }

    fn sync_ui(self: &Rc<Self>) {
        let (paused, show_pause, should_tick, active_flags) = {
            let st = self.state.borrow();
            (
                st.is_paused_visual(),
                st.pause_button_visible(),
                st.should_tick(),
                std::array::from_fn::<bool, TILE_COUNT, _>(|i| st.is_tile_active(i)),
            )
        };
        let lbl = if paused {
            self.copy.play_a11y
        } else {
            self.copy.pause_a11y
        };
        if let Some(sr) = self.pause_sr.upgrade() {
            sr.set_text(lbl);
        }
        if let Some(btn) = self.pause_btn.upgrade() {
            btn.set_visible(show_pause);
            btn.set_tooltip_text(Some(lbl));
        }
        if let Some(glyph) = self.pause_glyph.upgrade() {
            glyph.queue_draw();
        }
        self.syncing.set(true);
        for (i, &active) in active_flags.iter().enumerate() {
            if let Some(tile) = self.tiles[i].upgrade() {
                if active {
                    tile.add_css_class("active");
                } else {
                    tile.remove_css_class("active");
                }
                if tile.is_active() != active {
                    tile.set_active(active);
                }
            }
            if let Some(stage) = self.stages[i].upgrade() {
                stage.queue_draw();
            }
        }
        self.syncing.set(false);
        if should_tick {
            if self.tick_id.borrow().is_none()
                && let Some(card) = self.card.upgrade()
            {
                self.state.borrow_mut().last_frame_us = None;
                let weak = Rc::downgrade(self);
                let id = card.add_tick_callback(move |_widget, clock| {
                    let Some(ctrl) = weak.upgrade() else {
                        return glib::ControlFlow::Break;
                    };
                    let next = ctrl.state.borrow_mut().advance_frame(clock.frame_time());
                    if let Some(idx) = next {
                        if let Some(stage) = ctrl.stages[idx].upgrade() {
                            stage.queue_draw();
                        }
                        glib::ControlFlow::Continue
                    } else {
                        let _ = ctrl.tick_id.borrow_mut().take();
                        glib::ControlFlow::Break
                    }
                });
                *self.tick_id.borrow_mut() = Some(id);
            }
        } else {
            self.stop_tick();
        }
    }
}

pub(super) fn present_replay(window: &gtk::ApplicationWindow) {
    let copy = replay_copy();
    let dark = window.has_css_class("sol-dark");
    let (seed_w, seed_h) = seed_viewport_size(window);
    let reduced_motion = gtk::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations());

    let dialog = gtk::Dialog::builder()
        .transient_for(window)
        .modal(true)
        .title(copy.window_title)
        .default_width(card_width_for(seed_w))
        .resizable(true)
        .build();
    dialog.add_css_class(if dark {
        "glow-guide-dark"
    } else {
        "glow-guide"
    });

    let card = dialog.content_area();
    card.set_spacing(0);
    card.set_margin_top(22);
    card.set_margin_bottom(20);
    card.set_margin_start(24);
    card.set_margin_end(24);
    card.set_hexpand(true);

    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.add_css_class("glow-guide-header");
    let title = make_label(
        copy.title,
        "glow-guide-title",
        0.0,
        gtk::Justification::Left,
    );
    title.set_hexpand(true);
    title.set_valign(gtk::Align::Center);
    header.append(&title);

    let (pause_btn, pause_sr) = super::labelled_button_dynamic();
    pause_btn.add_css_class("glow-guide-pause");
    pause_btn.set_size_request(44, 44);
    pause_btn.set_halign(gtk::Align::End);
    pause_btn.set_valign(gtk::Align::Center);
    pause_btn.set_cursor_from_name(Some("pointer"));
    header.append(&pause_sr);

    let disc = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    disc.add_css_class("glow-guide-pause-disc");
    disc.set_size_request(28, 28);
    disc.set_halign(gtk::Align::Center);
    disc.set_valign(gtk::Align::Center);

    let pause_glyph = make_decorative_area();
    pause_glyph.set_content_width(26);
    pause_glyph.set_content_height(26);
    pause_glyph.set_halign(gtk::Align::Center);
    pause_glyph.set_valign(gtk::Align::Center);
    disc.append(&pause_glyph);
    pause_btn.set_child(Some(&disc));
    header.append(&pause_btn);
    card.append(&header);

    let scroller = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vscrollbar_policy(gtk::PolicyType::Automatic)
        .propagate_natural_height(true)
        .propagate_natural_width(false)
        .max_content_height(scroll_max_height_for(seed_h))
        .vexpand(true)
        .build();
    scroller.add_css_class("glow-guide-scroll");

    let body_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let lead = make_label(copy.body, "glow-guide-lead", 0.0, gtk::Justification::Left);
    body_box.append(&lead);

    let grid = gtk::Grid::new();
    grid.set_row_spacing(TILE_GAP as u32);
    grid.set_column_spacing(TILE_GAP as u32);
    grid.set_row_homogeneous(true);
    grid.set_column_homogeneous(true);
    grid.set_hexpand(true);

    let mut tile_widgets: Vec<gtk::ToggleButton> = Vec::with_capacity(TILE_COUNT);
    let mut stage_widgets: Vec<gtk::DrawingArea> = Vec::with_capacity(TILE_COUNT);
    for (i, (tile_title, tile_caption)) in copy.tiles.iter().enumerate() {
        let btn = make_tile_button(tile_title, tile_caption);
        btn.add_css_class("glow-guide-tile");
        btn.set_hexpand(true);
        btn.set_vexpand(true);
        btn.set_cursor_from_name(Some("pointer"));

        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_hexpand(true);
        col.set_valign(gtk::Align::Start);

        let stage = make_decorative_area();
        stage.set_content_height(STAGE_HEIGHT);
        stage.set_hexpand(true);
        col.append(&stage);

        let t_lbl = make_label(
            tile_title,
            "glow-guide-tile-title",
            0.5,
            gtk::Justification::Center,
        );
        t_lbl.set_halign(gtk::Align::Center);
        col.append(&t_lbl);

        let c_lbl = make_label(
            tile_caption,
            "glow-guide-tile-caption",
            0.5,
            gtk::Justification::Center,
        );
        c_lbl.set_halign(gtk::Align::Center);
        col.append(&c_lbl);

        btn.set_child(Some(&col));
        grid.attach(&btn, (i % 2) as i32, (i / 2) as i32, 1, 1);
        tile_widgets.push(btn);
        stage_widgets.push(stage);
    }
    body_box.append(&grid);

    let footer = make_label(
        copy.footer,
        "glow-guide-footer",
        0.0,
        gtk::Justification::Left,
    );
    body_box.append(&footer);

    scroller.set_child(Some(&body_box));
    card.append(&scroller);

    let accept = gtk::Button::with_label(copy.cta);
    accept.add_css_class("glow-accept");
    accept.set_halign(gtk::Align::End);
    accept.set_size_request(120, 44);
    accept.set_margin_top(16);
    accept.set_cursor_from_name(Some("pointer"));
    card.append(&accept);
    dialog.set_default_widget(Some(&accept));

    let tiles_weak: [glib::WeakRef<gtk::ToggleButton>; TILE_COUNT] =
        std::array::from_fn(|i| tile_widgets[i].downgrade());
    let stages_weak: [glib::WeakRef<gtk::DrawingArea>; TILE_COUNT] =
        std::array::from_fn(|i| stage_widgets[i].downgrade());

    let ctrl = Rc::new(ReplayController {
        state: RefCell::new(GuideState::new(GuideContext::Replay, reduced_motion)),
        copy,
        syncing: Cell::new(false),
        pointer_moved: Cell::new(false),
        pointer_origin: Cell::new(None),
        tick_id: RefCell::new(None),
        settings_sig: RefCell::new(None),
        surface_sig: RefCell::new(None),
        card: card.downgrade(),
        scroller: scroller.downgrade(),
        pause_btn: pause_btn.downgrade(),
        pause_sr: pause_sr.downgrade(),
        pause_glyph: pause_glyph.downgrade(),
        tiles: tiles_weak,
        stages: stages_weak,
    });

    {
        let c = Rc::downgrade(&ctrl);
        pause_glyph.set_draw_func(move |_area, cr, width, height| {
            let paused = c
                .upgrade()
                .is_none_or(|ctrl| ctrl.state.borrow().is_paused_visual());
            draw_motion_glyph(cr, f64::from(width), f64::from(height), paused, dark);
        });
    }

    {
        let c = Rc::downgrade(&ctrl);
        pause_btn.connect_clicked(move |_| {
            if let Some(ctrl) = c.upgrade() {
                if ctrl.state.borrow().dismissed {
                    return;
                }
                ctrl.state.borrow_mut().toggle_pause();
                ctrl.sync_ui();
            }
        });
    }

    {
        let c = Rc::downgrade(&ctrl);
        let motion = gtk::EventControllerMotion::new();
        motion.set_propagation_phase(gtk::PropagationPhase::Capture);
        motion.connect_motion(move |m, x, y| {
            let Some(ctrl) = c.upgrade() else { return };
            if ctrl.state.borrow().dismissed || !is_real_pointer(m) {
                return;
            }
            match ctrl.pointer_origin.get() {
                None => ctrl.pointer_origin.set(Some((x, y))),
                Some((ox, oy)) if (x - ox).abs() >= 2.0 || (y - oy).abs() >= 2.0 => {
                    ctrl.pointer_moved.set(true);
                }
                _ => {}
            }
        });
        card.add_controller(motion);
    }

    for (i, (btn, stage)) in tile_widgets.iter().zip(stage_widgets.iter()).enumerate() {
        let c_draw = Rc::downgrade(&ctrl);
        let scene = SCENES[i];
        stage.set_draw_func(move |_area, cr, width, height| {
            let (t, is_static) = c_draw
                .upgrade()
                .map_or((0.0, true), |ctrl| ctrl.state.borrow().tile_frame(i));
            draw_scene(
                cr,
                f64::from(width),
                f64::from(height),
                scene,
                t,
                is_static,
                dark,
            );
        });

        let c_click = Rc::downgrade(&ctrl);
        btn.connect_toggled(move |_| {
            if let Some(ctrl) = c_click.upgrade() {
                if ctrl.syncing.get() || ctrl.state.borrow().dismissed {
                    return;
                }
                ctrl.state.borrow_mut().select_tile(i);
                ctrl.sync_ui();
            }
        });

        let c_enter = Rc::downgrade(&ctrl);
        let enter = gtk::EventControllerMotion::new();
        enter.connect_enter(move |m, _x, _y| {
            let Some(ctrl) = c_enter.upgrade() else {
                return;
            };
            if ctrl.state.borrow().dismissed || !ctrl.pointer_moved.get() || !is_real_pointer(m) {
                return;
            }
            ctrl.state.borrow_mut().hover_tile(i);
            ctrl.sync_ui();
        });
        btn.add_controller(enter);
    }

    if let Some(settings) = gtk::Settings::default() {
        let c = Rc::downgrade(&ctrl);
        let sig = settings.connect_gtk_enable_animations_notify(move |s| {
            if let Some(ctrl) = c.upgrade() {
                if ctrl.state.borrow().dismissed {
                    return;
                }
                ctrl.state
                    .borrow_mut()
                    .set_reduced_motion(!s.is_gtk_enable_animations());
                ctrl.sync_ui();
            }
        });
        *ctrl.settings_sig.borrow_mut() = Some((settings, sig));
    }

    {
        let c = Rc::downgrade(&ctrl);
        let parent_weak = window.downgrade();
        dialog.connect_map(move |dlg| {
            let Some(ctrl) = c.upgrade() else { return };
            if ctrl.state.borrow().dismissed {
                return;
            }
            ctrl.pointer_moved.set(false);
            ctrl.pointer_origin.set(None);
            ctrl.disconnect_surface();
            if let Some(surface) = dlg.surface() {
                let scroller_weak = ctrl.scroller.clone();
                let parent_ref = parent_weak.clone();
                let sig = surface.connect_layout(move |surf, _w, _h| {
                    if let Some(scroller) = scroller_weak.upgrade() {
                        let bound_h = surf
                            .display()
                            .monitor_at_surface(surf)
                            .map(|m| m.geometry().height())
                            .filter(|&v| v > 0)
                            .or_else(|| parent_ref.upgrade().map(|w| w.height()).filter(|&v| v > 0))
                            .unwrap_or(seed_h);
                        scroller.set_max_content_height(scroll_max_height_for(bound_h));
                    }
                });
                if let Some(scroller) = ctrl.scroller.upgrade() {
                    let bound_h = surface
                        .display()
                        .monitor_at_surface(&surface)
                        .map(|m| m.geometry().height())
                        .filter(|&v| v > 0)
                        .unwrap_or(seed_h);
                    scroller.set_max_content_height(scroll_max_height_for(bound_h));
                }
                *ctrl.surface_sig.borrow_mut() = Some((surface, sig));
            }
            ctrl.state.borrow_mut().set_mapped(true);
            ctrl.sync_ui();
        });
    }

    {
        let c = Rc::downgrade(&ctrl);
        dialog.connect_unmap(move |_| {
            if let Some(ctrl) = c.upgrade() {
                ctrl.disconnect_surface();
                ctrl.state.borrow_mut().set_mapped(false);
                ctrl.stop_tick();
            }
        });
    }

    {
        let c = Rc::downgrade(&ctrl);
        dialog.connect_hide(move |_| {
            if let Some(ctrl) = c.upgrade() {
                ctrl.state.borrow_mut().set_mapped(false);
                ctrl.stop_tick();
            }
        });
    }

    ctrl.sync_ui();

    let weak_dialog = dialog.downgrade();
    accept.connect_clicked(move |_| {
        if let Some(d) = weak_dialog.upgrade() {
            d.close();
        }
    });
    dialog.connect_response(|d, _| d.destroy());
    // Hold the sole strong reference until the dialog is destroyed.
    dialog.connect_destroy(move |_| {
        ctrl.cleanup();
    });
    dialog.present();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn scenes_and_initial_active_index_match_context() {
        assert_eq!(
            SCENES,
            [
                GuideScene::OpenLinux,
                GuideScene::ModeTypeDesktop,
                GuideScene::ModeVoiceDesktop,
                GuideScene::CloseDesktop,
            ]
        );
        let first = GuideState::new(GuideContext::FirstUse, false);
        assert_eq!(first.active_idx, 1);
        assert!(first.is_tile_active(1));
        assert!(!first.is_tile_active(0));
        let (t1, s1) = first.tile_frame(1);
        assert!(!s1);
        assert!((t1 - INITIAL_MOUNT_OFFSET).abs() < 1e-6);
        assert!(first.tile_frame(0).1);
        assert!(first.tile_frame(2).1);
        assert!(first.tile_frame(3).1);

        let replay = GuideState::new(GuideContext::Replay, false);
        assert_eq!(replay.active_idx, 0);
        assert!(replay.is_tile_active(0));
        let (t0, s0) = replay.tile_frame(0);
        assert!(!s0);
        assert!((t0 - INITIAL_MOUNT_OFFSET).abs() < 1e-6);
    }

    #[test]
    fn select_hover_pause_and_frame_clamping_behave_as_specified() {
        let mut st = GuideState::new(GuideContext::Replay, false);
        assert!(!st.should_tick());
        st.set_mapped(true);
        assert!(st.should_tick());

        // First frame after attach seeds timestamp without jumping.
        let before = st.elapsed_ms[0];
        assert_eq!(st.advance_frame(1_000_000), Some(0));
        assert_eq!(st.elapsed_ms[0], before);

        // Large gap is clamped to MAX_FRAME_DT_MS (80 ms).
        assert_eq!(st.advance_frame(2_000_000), Some(0));
        assert!((st.elapsed_ms[0] - (before + MAX_FRAME_DT_MS)).abs() < 1e-6);

        // Pause freezes elapsed and stops ticking.
        st.toggle_pause();
        assert!(!st.should_tick());
        let frozen = st.elapsed_ms[0];
        assert_eq!(st.advance_frame(2_050_000), None);
        assert_eq!(st.elapsed_ms[0], frozen);

        // Hover switches active tile and resets elapsed while preserving user pause.
        st.hover_tile(2);
        assert_eq!(st.active_idx, 2);
        assert_eq!(st.elapsed_ms[2], 0.0);
        assert!(st.user_paused);
        assert!(!st.should_tick());

        // Click/select unpauses, resets elapsed, and resumes ticking cleanly without a jump.
        st.select_tile(3);
        assert_eq!(st.active_idx, 3);
        assert_eq!(st.elapsed_ms[3], 0.0);
        assert!(!st.user_paused);
        assert!(st.should_tick());
        assert_eq!(st.advance_frame(5_000_000), Some(3));
        assert_eq!(st.elapsed_ms[3], 0.0);

        // Wrap around duration_ms cleanly.
        st.elapsed_ms[3] = SCENES[3].duration_ms() - 10.0;
        assert_eq!(st.advance_frame(5_050_000), Some(3));
        assert!((st.elapsed_ms[3] - 40.0).abs() < 1e-6);

        // Out-of-range index is ignored.
        st.select_tile(99);
        st.hover_tile(99);
        assert_eq!(st.active_idx, 3);
    }

    #[test]
    fn reduced_motion_unmap_and_dismiss_suppress_ticks() {
        let mut st = GuideState::new(GuideContext::FirstUse, false);
        st.set_mapped(true);
        assert!(st.should_tick());
        assert!(st.pause_button_visible());

        st.set_reduced_motion(true);
        assert!(!st.should_tick());
        assert!(!st.pause_button_visible());
        assert_eq!(st.advance_frame(1_000_000), None);
        for i in 0..TILE_COUNT {
            assert!(!st.is_tile_active(i));
            assert!(st.tile_frame(i).1);
        }
        // Selecting or toggling pause under reduced motion stays static.
        st.select_tile(0);
        st.toggle_pause();
        assert!(!st.should_tick());
        assert!(!st.user_paused);

        // Unmapped suppresses ticks even across reduced-motion transitions.
        st.set_mapped(false);
        st.set_reduced_motion(false);
        assert!(!st.should_tick());

        // Dismissed suppresses ticks even if reduced motion toggles or map flips.
        st.set_mapped(true);
        st.dismiss();
        assert!(!st.should_tick());
        st.set_reduced_motion(true);
        st.set_reduced_motion(false);
        assert!(!st.should_tick());
        assert_eq!(st.advance_frame(2_000_000), None);
    }

    #[test]
    fn card_width_respects_margin_and_bounds() {
        assert_eq!(card_width_for(1920), 680);
        assert_eq!(card_width_for(728), 680);
        assert_eq!(card_width_for(700), 652);
        assert_eq!(card_width_for(400), 352);
        assert_eq!(card_width_for(0), 280);
        assert_eq!(scroll_max_height_for(200), 180);
        assert!(scroll_max_height_for(1080) > 600);
    }

    #[test]
    fn replay_copy_entries_are_populated_and_distinct() {
        let copy = replay_copy();
        assert!(!copy.window_title.is_empty());
        assert!(!copy.title.is_empty());
        assert!(!copy.body.is_empty());
        assert!(!copy.cta.is_empty());
        assert!(!copy.footer.is_empty());
        assert!(!copy.pause_a11y.is_empty());
        assert!(!copy.play_a11y.is_empty());
        assert_ne!(copy.pause_a11y, copy.play_a11y);
        let titles: BTreeSet<&str> = copy.tiles.iter().map(|(t, _)| *t).collect();
        let captions: BTreeSet<&str> = copy.tiles.iter().map(|(_, c)| *c).collect();
        assert_eq!(titles.len(), TILE_COUNT);
        assert_eq!(captions.len(), TILE_COUNT);
        assert!(titles.iter().all(|s| !s.is_empty()));
        assert!(captions.iter().all(|s| !s.is_empty()));
    }

    fn render_bytes(
        scene: GuideScene,
        w: i32,
        h: i32,
        t: f64,
        is_static: bool,
        dark: bool,
    ) -> Vec<u8> {
        let mut surface =
            cairo::ImageSurface::create(cairo::Format::ARgb32, w, h).expect("surface");
        {
            let cr = cairo::Context::new(&surface).expect("context");
            draw_scene(&cr, f64::from(w), f64::from(h), scene, t, is_static, dark);
            assert_eq!(cr.status(), Ok(()));
        }
        surface.flush();
        surface.data().expect("surface data").to_vec()
    }

    #[test]
    fn offscreen_cairo_renders_all_scenes_without_error() {
        // Zero-size call stays clean.
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 16, 16).expect("surface");
        let cr = cairo::Context::new(&surface).expect("context");
        draw_scene(&cr, 0.0, 0.0, GuideScene::OpenLinux, 0.2, false, false);
        draw_motion_glyph(&cr, 0.0, 0.0, false, false);
        assert_eq!(cr.status(), Ok(()));

        for scene in SCENES {
            let light_static = render_bytes(scene, 240, 176, 0.0, true, false);
            let dark_static = render_bytes(scene, 240, 176, 0.0, true, true);
            assert_ne!(light_static, dark_static, "light vs dark for {scene:?}");
            let distinct: BTreeSet<&[u8]> = light_static.chunks_exact(4).collect();
            assert!(distinct.len() > 1, "non-constant pixels for {scene:?}");

            let early = render_bytes(scene, 240, 176, 0.05, false, false);
            let mid = render_bytes(scene, 240, 176, 0.55, false, false);
            assert_ne!(early, mid, "animated phases differ for {scene:?}");
        }
    }
}
