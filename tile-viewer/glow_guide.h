// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#pragma once

#include <cairo.h>
#include <glib.h>
#include <math.h>
#include <string.h>

#ifndef GG_GUIDE_CORE_ONLY
#include <gtk/gtk.h>
#endif

#define GG_PI 3.14159265358979323846
#define GG_TILE_COUNT 4
#define GG_VIEWBOX_W 240.0
#define GG_VIEWBOX_H 176.0
#define GG_INITIAL_MOUNT_OFFSET 0.12
#define GG_MAX_FRAME_DT_MS 80.0
#define GG_CARD_MAX_W 680
#define GG_CARD_MIN_W 280
#define GG_CARD_MARGIN 48
#define GG_STAGE_HEIGHT 118
#define GG_TILE_GAP 10
#define GG_FALLBACK_VIEWPORT_W 1280
#define GG_FALLBACK_VIEWPORT_H 800
#define GG_CHROME_RESERVE_H 200
#define GG_MIN_SCROLL_H 180

/* Canonical `text <key> <b64>` wire keys shared with the daemon payload. */
#define GG_GUIDE_WIRE_KEYS_INIT \
    "guide", \
    "body", \
    "accept", \
    "saveFailed", \
    "pauseA11y", \
    "playA11y", \
    "tileOpenTitle", \
    "tileOpenCaption", \
    "tileTypeTitle", \
    "tileTypeCaption", \
    "tileVoiceTitle", \
    "tileVoiceCaption", \
    "tileFinishTitle", \
    "tileFinishCaption", \
    "footer"

typedef enum {
    GG_KEY_GUIDE = 0,
    GG_KEY_BODY,
    GG_KEY_ACCEPT,
    GG_KEY_SAVE_FAILED,
    GG_KEY_PAUSE_A11Y,
    GG_KEY_PLAY_A11Y,
    GG_KEY_TILE_OPEN_TITLE,
    GG_KEY_TILE_OPEN_CAPTION,
    GG_KEY_TILE_TYPE_TITLE,
    GG_KEY_TILE_TYPE_CAPTION,
    GG_KEY_TILE_VOICE_TITLE,
    GG_KEY_TILE_VOICE_CAPTION,
    GG_KEY_TILE_FINISH_TITLE,
    GG_KEY_TILE_FINISH_CAPTION,
    GG_KEY_FOOTER,
    GG_KEY_COUNT
} GgWireKey;

static const char *const GG_GUIDE_WIRE_KEYS[GG_KEY_COUNT] = {
    GG_GUIDE_WIRE_KEYS_INIT
};

typedef enum {
    GG_SCENE_OPEN_LINUX = 0,
    GG_SCENE_MODE_TYPE = 1,
    GG_SCENE_MODE_VOICE = 2,
    GG_SCENE_CLOSE = 3
} GgScene;

static inline double gg_scene_duration_ms(GgScene scene) {
    switch (scene) {
    case GG_SCENE_OPEN_LINUX:
    case GG_SCENE_CLOSE:
        return 3500.0;
    case GG_SCENE_MODE_TYPE:
    case GG_SCENE_MODE_VOICE:
    default:
        return 3600.0;
    }
}

static inline int gg_card_width_for(int viewport_w) {
    int avail = viewport_w - GG_CARD_MARGIN;
    if (avail > GG_CARD_MAX_W) return GG_CARD_MAX_W;
    if (avail < GG_CARD_MIN_W) return GG_CARD_MIN_W;
    return avail;
}

static inline int gg_scroll_max_height_for(int viewport_h) {
    int avail = viewport_h - GG_CARD_MARGIN - GG_CHROME_RESERVE_H;
    return avail < GG_MIN_SCROLL_H ? GG_MIN_SCROLL_H : avail;
}

/* ---- pure motion state machine ---- */

typedef struct {
    int active_idx;
    gboolean user_paused;
    gboolean reduced_motion;
    gboolean mapped;
    gboolean dismissed;
    double elapsed_ms[GG_TILE_COUNT];
    gboolean has_last_frame;
    gint64 last_frame_us;
} GgState;

static inline void gg_state_init(GgState *s, int initial_idx, gboolean reduced_motion) {
    memset(s, 0, sizeof(*s));
    if (initial_idx < 0 || initial_idx >= GG_TILE_COUNT) initial_idx = 0;
    s->active_idx = initial_idx;
    s->reduced_motion = reduced_motion ? TRUE : FALSE;
    s->elapsed_ms[initial_idx] =
        GG_INITIAL_MOUNT_OFFSET * gg_scene_duration_ms((GgScene)initial_idx);
}

static inline gboolean gg_state_should_tick(const GgState *s) {
    return !s->dismissed && s->mapped && !s->reduced_motion && !s->user_paused;
}

static inline gboolean gg_state_is_tile_active(const GgState *s, int idx) {
    return !s->reduced_motion && idx == s->active_idx;
}

static inline gboolean gg_state_pause_visible(const GgState *s) {
    return !s->reduced_motion;
}

static inline void gg_state_select_tile(GgState *s, int idx) {
    if (idx < 0 || idx >= GG_TILE_COUNT) return;
    s->active_idx = idx;
    s->elapsed_ms[idx] = 0.0;
    if (!s->reduced_motion) {
        if (s->user_paused) {
            s->user_paused = FALSE;
            s->has_last_frame = FALSE;
        }
    }
}

static inline void gg_state_hover_tile(GgState *s, int idx) {
    if (idx < 0 || idx >= GG_TILE_COUNT) return;
    s->active_idx = idx;
    s->elapsed_ms[idx] = 0.0;
}

static inline void gg_state_toggle_pause(GgState *s) {
    if (s->reduced_motion) return;
    s->user_paused = !s->user_paused;
    s->has_last_frame = FALSE;
}

static inline void gg_state_set_reduced_motion(GgState *s, gboolean reduced) {
    s->reduced_motion = reduced ? TRUE : FALSE;
    s->has_last_frame = FALSE;
}

static inline void gg_state_set_mapped(GgState *s, gboolean mapped) {
    s->mapped = mapped ? TRUE : FALSE;
    s->has_last_frame = FALSE;
}

static inline void gg_state_dismiss(GgState *s) {
    s->dismissed = TRUE;
    s->mapped = FALSE;
    s->has_last_frame = FALSE;
}

static inline gboolean gg_state_tile_frame(const GgState *s, int idx, double *out_t) {
    if (idx < 0 || idx >= GG_TILE_COUNT || s->reduced_motion || idx != s->active_idx) {
        if (out_t) *out_t = 0.0;
        return TRUE;
    }
    double dur = gg_scene_duration_ms((GgScene)idx);
    double t = dur > 0.0 ? s->elapsed_ms[idx] / dur : 0.0;
    if (t < 0.0) t = 0.0;
    if (t > 1.0) t = 1.0;
    if (out_t) *out_t = t;
    return FALSE;
}

/* Returns the active tile index to redraw, or -1 if ticking is inactive. */
static inline int gg_state_advance(GgState *s, gint64 frame_us) {
    if (!gg_state_should_tick(s)) return -1;
    double dt_ms = 0.0;
    if (s->has_last_frame && frame_us > s->last_frame_us) {
        dt_ms = (double)(frame_us - s->last_frame_us) / 1000.0;
        if (dt_ms > GG_MAX_FRAME_DT_MS) dt_ms = GG_MAX_FRAME_DT_MS;
    }
    s->last_frame_us = frame_us;
    s->has_last_frame = TRUE;
    int idx = s->active_idx;
    double dur = gg_scene_duration_ms((GgScene)idx);
    double next = s->elapsed_ms[idx] + dt_ms;
    while (next >= dur && dur > 0.0) next -= dur;
    s->elapsed_ms[idx] = next;
    return idx;
}

/* ---- math & easing helpers ---- */

static inline double gg_clamp(double v, double lo, double hi) {
    return v < lo ? lo : (v > hi ? hi : v);
}

static inline double gg_lerp(double a, double b, double t) {
    return a + (b - a) * t;
}

static inline double gg_inv(double t, double a, double b) {
    if (b == a) return t >= b ? 1.0 : 0.0;
    return gg_clamp((t - a) / (b - a), 0.0, 1.0);
}

static inline double gg_ease_out(double x) {
    double u = 1.0 - gg_clamp(x, 0.0, 1.0);
    return 1.0 - u * u * u;
}

static inline double gg_ease_in_out(double x) {
    double t = gg_clamp(x, 0.0, 1.0);
    if (t < 0.5) return 4.0 * t * t * t;
    double u = -2.0 * t + 2.0;
    return 1.0 - (u * u * u) / 2.0;
}

/* ---- palette ---- */

typedef struct {
    double r, g, b, a;
} GgRgba;

static inline GgRgba gg_hex(unsigned int rgb, double a) {
    GgRgba c;
    c.r = (double)((rgb >> 16) & 0xFFu) / 255.0;
    c.g = (double)((rgb >> 8) & 0xFFu) / 255.0;
    c.b = (double)(rgb & 0xFFu) / 255.0;
    c.a = a;
    return c;
}

static inline void gg_set_color(cairo_t *cr, GgRgba c, double alpha_mul) {
    cairo_set_source_rgba(cr, c.r, c.g, c.b, c.a * alpha_mul);
}

typedef struct {
    GgRgba bezel;
    GgRgba bezel_stroke;
    GgRgba home_tile;
    GgRgba home_tile2;
    GgRgba bar_bg;
    GgRgba day_bg;
    GgRgba day_wash_a;
    GgRgba day_wash_b;
    GgRgba day_star;
    GgRgba day_ripple;
    GgRgba night_bg;
    GgRgba night_star;
    GgRgba night_text;
    GgRgba night_ripple;
    GgRgba edge_glow;
    GgRgba touch_stroke_day;
    GgRgba touch_stroke_night;
    GgRgba touch_trail;
    GgRgba cursor_fill;
    GgRgba cursor_stroke;
    GgRgba key_bg;
    GgRgba key_bevel;
    GgRgba key_stroke;
    GgRgba key_ink;
    GgRgba key_hit_bg;
    GgRgba key_hit_stroke;
    GgRgba key_hit_ink;
    GgRgba pip_bg;
    GgRgba pip_stroke;
    GgRgba pip_on_bg;
    GgRgba pip_on_stroke;
    GgRgba pip_on_ink;
    GgRgba pip_off_ink;
    GgRgba desk_bg;
    GgRgba desk_win;
    GgRgba desk_win_stroke;
    GgRgba ink;
    GgRgba soft;
} GgPalette;

static inline GgPalette gg_palette(gboolean dark) {
    GgPalette p;
    /* Locked glow grounds: always light for voice/day, always dark for typing/night. */
    p.day_bg = gg_hex(0xFEFCF7, 1.0);
    p.day_wash_a = gg_hex(0xFFCC33, 0.34);
    p.day_wash_b = gg_hex(0xE8913A, 0.14);
    p.day_star = gg_hex(0xD47616, 1.0);
    p.day_ripple = gg_hex(0xE8913A, 1.0);
    p.night_bg = gg_hex(0x02060E, 1.0);
    p.night_star = gg_hex(0xFCF3E4, 1.0);
    p.night_text = gg_hex(0xFCF3E4, 1.0);
    p.night_ripple = gg_hex(0xFCF3E4, 0.32);
    p.edge_glow = gg_hex(0xE8913A, 0.36);
    p.touch_stroke_day = gg_hex(0xA15F17, 1.0);
    p.touch_stroke_night = gg_hex(0xFCF3E4, 1.0);
    p.cursor_fill = gg_hex(0x1A1A1A, 1.0);
    p.cursor_stroke = gg_hex(0xFEFCF8, 1.0);

    if (dark) {
        p.bezel = gg_hex(0x17120F, 1.0);
        p.bezel_stroke = gg_hex(0x6E6453, 1.0);
        p.home_tile = gg_hex(0x3D3229, 1.0);
        p.home_tile2 = gg_hex(0x352B23, 1.0);
        p.bar_bg = gg_hex(0x221C19, 1.0);
        p.touch_trail = gg_hex(0xB06A1A, 1.0);
        p.key_bg = gg_hex(0x332820, 1.0);
        p.key_bevel = gg_hex(0x15100C, 1.0);
        p.key_stroke = gg_hex(0x5C5147, 1.0);
        p.key_ink = gg_hex(0xFCF3E4, 1.0);
        p.key_hit_bg = gg_hex(0x493524, 1.0);
        p.key_hit_stroke = gg_hex(0xF2A451, 1.0);
        p.key_hit_ink = gg_hex(0xFCF3E4, 1.0);
        p.pip_bg = gg_hex(0x2B231C, 1.0);
        p.pip_stroke = gg_hex(0x514840, 1.0);
        p.pip_on_bg = gg_hex(0x493524, 1.0);
        p.pip_on_stroke = gg_hex(0xF2A451, 1.0);
        p.pip_on_ink = gg_hex(0xF2A451, 1.0);
        p.pip_off_ink = gg_hex(0xB0A699, 1.0);
        p.desk_bg = gg_hex(0x1D1713, 1.0);
        p.desk_win = gg_hex(0x2E251E, 1.0);
        p.desk_win_stroke = gg_hex(0x514840, 1.0);
        p.ink = gg_hex(0xFCF3E4, 1.0);
        p.soft = gg_hex(0xD0C6B8, 1.0);
    } else {
        p.bezel = gg_hex(0xFEFCF8, 1.0);
        p.bezel_stroke = gg_hex(0x4A4239, 1.0);
        p.home_tile = gg_hex(0xE5D8BF, 1.0);
        p.home_tile2 = gg_hex(0xECDFC8, 1.0);
        p.bar_bg = gg_hex(0xEFE4CF, 1.0);
        p.touch_trail = gg_hex(0xA15F17, 1.0);
        p.key_bg = gg_hex(0xFEFCF8, 1.0);
        p.key_bevel = gg_hex(0xD5C7AC, 1.0);
        p.key_stroke = gg_hex(0xCFC0A4, 1.0);
        p.key_ink = gg_hex(0x1A1A1A, 1.0);
        p.key_hit_bg = gg_hex(0xFBEFDD, 1.0);
        p.key_hit_stroke = gg_hex(0xB06A1A, 1.0);
        p.key_hit_ink = gg_hex(0x1A1A1A, 1.0);
        p.pip_bg = gg_hex(0xFEFCF8, 1.0);
        p.pip_stroke = gg_hex(0xDFD2B8, 1.0);
        p.pip_on_bg = gg_hex(0xFBEFDD, 1.0);
        p.pip_on_stroke = gg_hex(0xB06A1A, 1.0);
        p.pip_on_ink = gg_hex(0xA15F17, 1.0);
        p.pip_off_ink = gg_hex(0x6E6453, 1.0);
        p.desk_bg = gg_hex(0xE6DAC2, 1.0);
        p.desk_win = gg_hex(0xFEFCF8, 1.0);
        p.desk_win_stroke = gg_hex(0xC9B99B, 1.0);
        p.ink = gg_hex(0x1A1A1A, 1.0);
        p.soft = gg_hex(0x5B5246, 1.0);
    }
    return p;
}

/* ---- Cairo primitives ---- */

static inline void gg_round_rect(cairo_t *cr, double x, double y, double w, double h, double r) {
    if (w <= 0.0 || h <= 0.0) return;
    if (r > w * 0.5) r = w * 0.5;
    if (r > h * 0.5) r = h * 0.5;
    if (r < 0.0) r = 0.0;
    cairo_new_sub_path(cr);
    cairo_arc(cr, x + w - r, y + r, r, -GG_PI * 0.5, 0.0);
    cairo_arc(cr, x + w - r, y + h - r, r, 0.0, GG_PI * 0.5);
    cairo_arc(cr, x + r, y + h - r, r, GG_PI * 0.5, GG_PI);
    cairo_arc(cr, x + r, y + r, r, GG_PI, GG_PI * 1.5);
    cairo_close_path(cr);
}

static inline void gg_quad_to(cairo_t *cr, double x0, double y0, double cx, double cy,
                              double x1, double y1) {
    cairo_curve_to(
        cr,
        x0 + (2.0 / 3.0) * (cx - x0),
        y0 + (2.0 / 3.0) * (cy - y0),
        x1 + (2.0 / 3.0) * (cx - x1),
        y1 + (2.0 / 3.0) * (cy - y1),
        x1,
        y1);
}

static inline void gg_draw_sun_mark(cairo_t *cr, double cx, double cy, double size,
                                    GgRgba fill, double alpha) {
    cairo_save(cr);
    cairo_translate(cr, cx, cy);
    double sc = size / 27.0;
    cairo_scale(cr, sc, sc);
    gg_set_color(cr, fill, alpha);
    const double a_right = -1.2827584253;
    const double a_left = -1.8588342283;
    for (int i = 0; i < 10; ++i) {
        cairo_save(cr);
        cairo_rotate(cr, (double)i * (2.0 * GG_PI / 10.0));
        cairo_move_to(cr, 0.0, -13.5);
        gg_quad_to(cr, 0.0, -13.5, 1.058, -10.992, 2.59, -8.743);
        cairo_arc_negative(cr, 0.0, 0.0, 9.118, a_right, a_left);
        gg_quad_to(cr, -2.59, -8.743, -1.058, -10.992, 0.0, -13.5);
        cairo_close_path(cr);
        cairo_fill(cr);
        cairo_restore(cr);
    }
    cairo_new_path(cr);
    cairo_arc(cr, 0.0, 0.0, 6.5, 0.0, 2.0 * GG_PI);
    cairo_set_line_width(cr, 2.0);
    cairo_stroke(cr);
    cairo_restore(cr);
}

static inline void gg_draw_day_sky(cairo_t *cr, double x, double y, double w, double h,
                                   const GgPalette *p, double ripple_phase, double max_r) {
    cairo_save(cr);
    gg_set_color(cr, p->day_bg, 1.0);
    cairo_rectangle(cr, x, y, w, h);
    cairo_fill(cr);

    cairo_save(cr);
    cairo_translate(cr, x, y);
    cairo_scale(cr, w, h);
    cairo_pattern_t *rg = cairo_pattern_create_radial(0.5, 0.46, 0.0, 0.5, 0.46, 0.62);
    cairo_pattern_add_color_stop_rgba(rg, 0.0, p->day_wash_a.r, p->day_wash_a.g, p->day_wash_a.b, p->day_wash_a.a);
    cairo_pattern_add_color_stop_rgba(rg, 0.56, p->day_wash_b.r, p->day_wash_b.g, p->day_wash_b.b, p->day_wash_b.a);
    cairo_pattern_add_color_stop_rgba(rg, 1.0, p->day_bg.r, p->day_bg.g, p->day_bg.b, 0.0);
    cairo_set_source(cr, rg);
    cairo_rectangle(cr, 0.0, 0.0, 1.0, 1.0);
    cairo_fill(cr);
    cairo_pattern_destroy(rg);
    cairo_restore(cr);

    static const double stars[7][3] = {
        {0.22, 0.28, 1.6},
        {0.74, 0.24, 1.3},
        {0.32, 0.68, 1.4},
        {0.78, 0.72, 1.7},
        {0.18, 0.56, 1.1},
        {0.62, 0.34, 1.1},
        {0.54, 0.78, 1.2},
    };
    gg_set_color(cr, p->day_star, 0.42);
    for (int i = 0; i < 7; ++i) {
        cairo_new_sub_path(cr);
        cairo_arc(cr, x + w * stars[i][0], y + h * stars[i][1], stars[i][2], 0.0, 2.0 * GG_PI);
    }
    cairo_fill(cr);

    const double phases[2] = {ripple_phase, ripple_phase - 0.34};
    const double widths[2] = {1.5, 1.2};
    for (int i = 0; i < 2; ++i) {
        double ph = phases[i];
        if (ph > 0.0 && ph < 1.0) {
            double r = 6.0 + gg_ease_out(ph) * (max_r - 6.0);
            double a = sin(ph * GG_PI) * 0.62;
            gg_set_color(cr, p->day_ripple, a);
            cairo_set_line_width(cr, widths[i]);
            cairo_new_path(cr);
            cairo_arc(cr, x + w * 0.5, y + h * 0.5, r, 0.0, 2.0 * GG_PI);
            cairo_stroke(cr);
        }
    }
    cairo_restore(cr);
}

static inline void gg_draw_night_sky(cairo_t *cr, double x, double y, double w, double h,
                                     const GgPalette *p) {
    gg_set_color(cr, p->night_bg, 1.0);
    cairo_rectangle(cr, x, y, w, h);
    cairo_fill(cr);

    static const double stars[8][4] = {
        {0.16, 0.20, 1.1, 0.55},
        {0.34, 0.14, 0.9, 0.40},
        {0.68, 0.18, 1.2, 0.60},
        {0.84, 0.28, 0.95, 0.45},
        {0.20, 0.44, 1.0, 0.38},
        {0.82, 0.52, 1.1, 0.50},
        {0.28, 0.72, 0.9, 0.40},
        {0.72, 0.76, 1.0, 0.45},
    };
    for (int i = 0; i < 8; ++i) {
        gg_set_color(cr, p->night_star, stars[i][3]);
        cairo_new_path(cr);
        cairo_arc(cr, x + w * stars[i][0], y + h * stars[i][1], stars[i][2], 0.0, 2.0 * GG_PI);
        cairo_fill(cr);
    }
}

typedef struct {
    double x, y, w, h;
} GgRect;

static inline GgRect gg_begin_desktop_shell(cairo_t *cr, double cx, double cy,
                                            double w, double h, const GgPalette *p) {
    GgRect sh;
    sh.x = cx - w * 0.5;
    sh.y = cy - h * 0.5;
    sh.w = w;
    sh.h = h;
    const double r = 8.0;

    gg_set_color(cr, p->bezel_stroke, 0.35);
    gg_round_rect(cr, cx - 12.0, sh.y + h + 2.5, 24.0, 6.0, 1.0);
    cairo_fill(cr);
    gg_set_color(cr, p->bezel_stroke, 0.50);
    gg_round_rect(cr, cx - 26.0, sh.y + h + 8.0, 52.0, 2.6, 1.3);
    cairo_fill(cr);

    gg_round_rect(cr, sh.x - 2.5, sh.y - 2.5, w + 5.0, h + 5.0, r + 2.0);
    gg_set_color(cr, p->bezel, 1.0);
    cairo_fill_preserve(cr);
    gg_set_color(cr, p->bezel_stroke, 1.0);
    cairo_set_line_width(cr, 2.0);
    cairo_stroke(cr);

    cairo_save(cr);
    gg_round_rect(cr, sh.x, sh.y, w, h, r);
    cairo_clip(cr);
    return sh;
}

static inline void gg_draw_cursor(cairo_t *cr, double x, double y, double op,
                                  double scale, double rip_phase, gboolean on_night,
                                  const GgPalette *p) {
    if (op <= 0.001) return;
    cairo_save(cr);
    gboolean grouped = op < 0.999;
    if (grouped) cairo_push_group(cr);
    cairo_translate(cr, x, y);

    if (rip_phase > 0.0 && rip_phase < 1.0) {
        double r = 2.0 + gg_ease_out(rip_phase) * 12.0;
        double a = (1.0 - rip_phase) * 0.72;
        gg_set_color(cr, on_night ? p->touch_stroke_night : p->touch_stroke_day, a);
        cairo_set_line_width(cr, 1.5);
        cairo_new_path(cr);
        cairo_arc(cr, 0.0, 0.0, r, 0.0, 2.0 * GG_PI);
        cairo_stroke(cr);
    }

    cairo_scale(cr, scale, scale);
    cairo_new_path(cr);
    cairo_move_to(cr, 0.0, 0.0);
    cairo_line_to(cr, 0.0, 12.2);
    cairo_line_to(cr, 3.1, 9.5);
    cairo_line_to(cr, 5.3, 14.1);
    cairo_line_to(cr, 7.1, 13.2);
    cairo_line_to(cr, 4.9, 8.7);
    cairo_line_to(cr, 8.8, 8.6);
    cairo_close_path(cr);
    gg_set_color(cr, p->cursor_fill, 1.0);
    cairo_fill_preserve(cr);
    gg_set_color(cr, p->cursor_stroke, 1.0);
    cairo_set_line_width(cr, 1.25);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    cairo_stroke(cr);

    if (grouped) {
        cairo_pop_group_to_source(cr);
        cairo_paint_with_alpha(cr, gg_clamp(op, 0.0, 1.0));
    }
    cairo_restore(cr);
}

static inline double gg_keycap_font_size(const char *label) {
    return strlen(label) > 2 ? 8.5 : 10.5;
}

static inline double gg_keycap_measure_width(cairo_t *cr, const char *label) {
    size_t len = strlen(label);
    double min_w = len >= 6 ? 46.0 : (len >= 4 ? 34.0 : (len == 3 ? 28.0 : 22.0));
    if (len == 0) return min_w;
    cairo_select_font_face(cr, "sans-serif", CAIRO_FONT_SLANT_NORMAL, CAIRO_FONT_WEIGHT_BOLD);
    cairo_set_font_size(cr, gg_keycap_font_size(label));
    cairo_text_extents_t ext;
    cairo_text_extents(cr, label, &ext);
    double fitted = ext.x_advance + 10.0;
    return fitted > min_w ? fitted : min_w;
}

static inline void gg_draw_keycap(cairo_t *cr, double x, double y, double w, double h,
                                  const char *label, double pressed, const GgPalette *p) {
    double pr = gg_clamp(pressed, 0.0, 1.0);
    double dy = pr * 2.0;
    gboolean hit = pr > 0.35;

    gg_set_color(cr, p->key_bevel, 1.0 - pr * 0.55);
    gg_round_rect(cr, x, y + 2.5, w, h, 4.5);
    cairo_fill(cr);

    gg_round_rect(cr, x, y + dy, w, h, 4.5);
    gg_set_color(cr, hit ? p->key_hit_bg : p->key_bg, 1.0);
    cairo_fill_preserve(cr);
    gg_set_color(cr, hit ? p->key_hit_stroke : p->key_stroke, 1.0);
    cairo_set_line_width(cr, 1.1);
    cairo_stroke(cr);

    if (label && *label) {
        cairo_select_font_face(cr, "sans-serif", CAIRO_FONT_SLANT_NORMAL, CAIRO_FONT_WEIGHT_BOLD);
        cairo_set_font_size(cr, gg_keycap_font_size(label));
        cairo_text_extents_t ext;
        cairo_text_extents(cr, label, &ext);
        double tx = x + (w - ext.width) * 0.5 - ext.x_bearing;
        double ty = y + dy + h * 0.5 - (ext.height * 0.5 + ext.y_bearing) + 0.5;
        gg_set_color(cr, hit ? p->key_hit_ink : p->key_ink, 1.0);
        cairo_move_to(cr, tx, ty);
        cairo_show_text(cr, label);
    }
}

static inline void gg_draw_keycap_row(cairo_t *cr, double cx, double y,
                                      const char *const *labels, int count,
                                      double pressed, const GgPalette *p) {
    double widths[4];
    double total = 0.0;
    const double gap = 5.0;
    for (int i = 0; i < count; ++i) {
        widths[i] = gg_keycap_measure_width(cr, labels[i]);
        total += widths[i];
    }
    if (count > 1) total += gap * (double)(count - 1);
    double cur = cx - total * 0.5;
    for (int i = 0; i < count; ++i) {
        gg_draw_keycap(cr, cur, y, widths[i], 20.0, labels[i], pressed, p);
        cur += widths[i] + gap;
    }
}

static inline void gg_draw_mic_pip(cairo_t *cr, double cx, double cy,
                                   gboolean muted, const GgPalette *p) {
    gg_round_rect(cr, cx - 14.0, cy - 10.0, 28.0, 20.0, 10.0);
    gg_set_color(cr, muted ? p->pip_bg : p->pip_on_bg, 1.0);
    cairo_fill_preserve(cr);
    gg_set_color(cr, muted ? p->pip_stroke : p->pip_on_stroke, 1.0);
    cairo_set_line_width(cr, 1.2);
    cairo_stroke(cr);

    GgRgba col = muted ? p->pip_off_ink : p->pip_on_ink;
    gg_set_color(cr, col, 1.0);
    gg_round_rect(cr, cx - 2.3, cy - 5.2, 4.6, 7.4, 2.3);
    cairo_fill(cr);

    cairo_set_line_width(cr, 1.3);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_new_path(cr);
    cairo_arc(cr, cx, cy - 0.5, 4.4, 0.0, GG_PI);
    cairo_stroke(cr);

    cairo_new_path(cr);
    cairo_move_to(cr, cx, cy + 3.9);
    cairo_line_to(cr, cx, cy + 6.0);
    cairo_stroke(cr);

    if (muted) {
        gg_set_color(cr, p->pip_off_ink, 1.0);
        cairo_set_line_width(cr, 1.6);
        cairo_new_path(cr);
        cairo_move_to(cr, cx - 5.8, cy + 5.6);
        cairo_line_to(cr, cx + 5.8, cy - 5.6);
        cairo_stroke(cr);
    }
}

static inline void gg_draw_arrow_head(cairo_t *cr, double x, double y, double angle_deg,
                                      GgRgba color, double alpha, double size) {
    cairo_save(cr);
    cairo_translate(cr, x, y);
    cairo_rotate(cr, angle_deg * GG_PI / 180.0);
    gg_set_color(cr, color, alpha);
    cairo_set_line_width(cr, 1.8);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    cairo_new_path(cr);
    cairo_move_to(cr, -size, -size * 0.72);
    cairo_line_to(cr, 0.0, 0.0);
    cairo_line_to(cr, -size, size * 0.72);
    cairo_stroke(cr);
    cairo_restore(cr);
}

/* ---- 4 Linux desktop scenes ---- */

static inline void gg_draw_open_linux(cairo_t *cr, double t, gboolean is_static,
                                      const GgPalette *p) {
    GgRect sh = gg_begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    gg_set_color(cr, p->desk_bg, 1.0);
    cairo_rectangle(cr, sh.x, sh.y, sh.w, sh.h);
    cairo_fill(cr);

    gg_set_color(cr, p->bar_bg, 1.0);
    cairo_rectangle(cr, sh.x, sh.y, sh.w, 12.0);
    cairo_fill(cr);
    gg_draw_sun_mark(cr, sh.x + sh.w - 14.0, sh.y + 6.0, 7.5, p->ink, 0.55);

    const double wx = sh.x + 34.0;
    const double wy = sh.y + 24.0;
    const double ww = 106.0;
    const double wh = 66.0;
    gg_round_rect(cr, wx, wy, ww, wh, 5.0);
    gg_set_color(cr, p->desk_win, 1.0);
    cairo_fill_preserve(cr);
    gg_set_color(cr, p->desk_win_stroke, 1.0);
    cairo_set_line_width(cr, 1.0);
    cairo_stroke(cr);
    gg_set_color(cr, p->home_tile, 1.0);
    gg_round_rect(cr, wx + 10.0, wy + 12.0, 34.0, 4.5, 2.0);
    cairo_fill(cr);
    gg_set_color(cr, p->home_tile2, 1.0);
    gg_round_rect(cr, wx + 10.0, wy + 24.0, 40.0, 28.0, 4.0);
    cairo_fill(cr);
    gg_set_color(cr, p->home_tile, 1.0);
    gg_round_rect(cr, wx + 56.0, wy + 24.0, 40.0, 28.0, 4.0);
    cairo_fill(cr);

    double gx = wx, gy = wy, gw = ww, gh = wh, gr = 5.0;
    double glow_op = 0.0;
    double rip = 0.0;
    double hit = 0.0;
    if (is_static) {
        glow_op = 0.55;
        hit = 0.95;
    } else {
        hit = gg_ease_out(gg_inv(t, 0.16, 0.22)) * (1.0 - gg_ease_out(gg_inv(t, 0.30, 0.38)));
        double exp_t = gg_ease_out(gg_inv(t, 0.26, 0.46));
        double reset = gg_ease_in_out(gg_inv(t, 0.82, 0.90));
        gx = gg_lerp(wx, sh.x, exp_t);
        gy = gg_lerp(wy, sh.y, exp_t);
        gw = gg_lerp(ww, sh.w, exp_t);
        gh = gg_lerp(wh, sh.h, exp_t);
        gr = gg_lerp(5.0, 8.0, exp_t);
        glow_op = gg_ease_out(gg_inv(t, 0.24, 0.30)) * (1.0 - reset);
        rip = gg_inv(t, 0.46, 0.82);
    }

    if (glow_op > 0.001) {
        cairo_save(cr);
        gg_round_rect(cr, gx, gy, gw, gh, gr);
        cairo_clip(cr);
        if (glow_op < 0.999) {
            cairo_push_group(cr);
            gg_draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, rip, 54.0);
            cairo_pop_group_to_source(cr);
            cairo_paint_with_alpha(cr, glow_op);
        } else {
            gg_draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, rip, 54.0);
        }
        cairo_restore(cr);
    }
    cairo_restore(cr); /* end screen clip */

    if (is_static) {
        const double corners[4][5] = {
            {wx - 4.0, wy - 4.0, wx - 16.0, wy - 10.0, -148.0},
            {wx + ww + 4.0, wy - 4.0, wx + ww + 16.0, wy - 10.0, -32.0},
            {wx - 4.0, wy + wh + 4.0, wx - 16.0, wy + wh + 10.0, 148.0},
            {wx + ww + 4.0, wy + wh + 4.0, wx + ww + 16.0, wy + wh + 10.0, 32.0},
        };
        const double dash[2] = {2.5, 2.5};
        for (int i = 0; i < 4; ++i) {
            cairo_save(cr);
            gg_set_color(cr, p->touch_trail, 0.9);
            cairo_set_line_width(cr, 1.6);
            cairo_set_dash(cr, dash, 2, 0.0);
            cairo_new_path(cr);
            cairo_move_to(cr, corners[i][0], corners[i][1]);
            cairo_line_to(cr, corners[i][2], corners[i][3]);
            cairo_stroke(cr);
            cairo_restore(cr);
            gg_draw_arrow_head(cr, corners[i][2], corners[i][3], corners[i][4],
                               p->touch_trail, 0.9, 3.6);
        }
    }

    static const char *const keys[2] = {"Ctrl", "G"};
    gg_draw_keycap_row(cr, 120.0, 148.0, keys, 2, hit, p);
}

static inline void gg_draw_mode_type(cairo_t *cr, double t, gboolean is_static,
                                     const GgPalette *p) {
    GgRect sh = gg_begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    gboolean is_night = FALSE;
    double night_op = 0.0;
    double day_rip = 0.0;
    double l1_x = 120.0, l1_w = 0.0, l2_x = 120.0, l2_w = 0.0;
    double caret_x = 120.0, caret_y = 64.0, caret_op = 1.0;
    double n_rip_r = 4.0, n_rip_op = 0.0;
    double k1_p = 0.0, k2_p = 0.0, k3_p = 0.0;
    double cur_x = 120.0, cur_y = 74.0, cur_op = 0.0, cur_sc = 1.0, cur_rip = 0.0;

    if (is_static) {
        is_night = TRUE;
        night_op = 1.0;
        l1_x = 92.0; l1_w = 56.0;
        l2_x = 104.0; l2_w = 32.0;
        caret_x = 139.0; caret_y = 74.0; caret_op = 1.0;
        k2_p = 0.95;
    } else {
        double reset = gg_ease_in_out(gg_inv(t, 0.80, 0.92));
        is_night = (t >= 0.28 && reset < 0.5);
        night_op = is_night ? (1.0 - gg_inv(t, 0.80, 0.86)) : 0.0;
        if (!is_night) {
            day_rip = gg_inv(t, 0.0, 0.28);
        } else {
            l1_w = gg_ease_out(gg_inv(t, 0.30, 0.48)) * 68.0;
            l1_x = 120.0 - l1_w * 0.5;
            l2_w = gg_ease_out(gg_inv(t, 0.50, 0.64)) * 44.0;
            l2_x = 120.0 - l2_w * 0.5;
            gboolean on2 = l2_w > 0.5;
            caret_x = on2 ? (120.0 + l2_w * 0.5 + 2.0) : (120.0 + l1_w * 0.5 + 2.0);
            caret_y = on2 ? 74.0 : 64.0;
            caret_op = sin(t * 40.0) > -0.25 ? 0.95 : 0.2;
            double rph = gg_inv(t, 0.34, 0.58);
            n_rip_r = 4.0 + gg_ease_out(rph) * 34.0;
            n_rip_op = sin(rph * GG_PI) * 0.42;
            k1_p = sin(gg_inv(t, 0.30, 0.40) * GG_PI);
            k2_p = sin(gg_inv(t, 0.40, 0.50) * GG_PI);
            k3_p = sin(gg_inv(t, 0.50, 0.60) * GG_PI);
        }
        double m = gg_ease_in_out(gg_inv(t, 0.14, 0.25));
        double click = gg_inv(t, 0.25, 0.33);
        cur_op = gg_ease_out(gg_inv(t, 0.10, 0.16)) * (1.0 - gg_ease_out(gg_inv(t, 0.32, 0.40)));
        cur_x = gg_lerp(154.0, 120.0, m);
        cur_y = gg_lerp(96.0, 72.0, m);
        cur_sc = (click > 0.0 && click < 0.45) ? 0.88 : 1.0;
        cur_rip = click;
    }

    gg_draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, day_rip, 52.0);

    if (night_op > 0.001) {
        gboolean grouped = night_op < 0.999;
        if (grouped) cairo_push_group(cr);
        gg_draw_night_sky(cr, sh.x, sh.y, sh.w, sh.h, p);
        if (n_rip_op > 0.001) {
            gg_set_color(cr, p->night_ripple, n_rip_op);
            cairo_set_line_width(cr, 1.2);
            cairo_new_path(cr);
            cairo_arc(cr, caret_x, caret_y + 4.0, n_rip_r, 0.0, 2.0 * GG_PI);
            cairo_stroke(cr);
        }
        if (l1_w > 0.0) {
            gg_set_color(cr, p->night_text, 0.9);
            gg_round_rect(cr, l1_x, 66.0, l1_w, 4.0, 2.0);
            cairo_fill(cr);
        }
        if (l2_w > 0.0) {
            gg_set_color(cr, p->night_text, 0.72);
            gg_round_rect(cr, l2_x, 76.0, l2_w, 4.0, 2.0);
            cairo_fill(cr);
        }
        gg_set_color(cr, p->night_text, caret_op);
        gg_round_rect(cr, caret_x, caret_y, 1.5, 9.0, 0.75);
        cairo_fill(cr);
        if (grouped) {
            cairo_pop_group_to_source(cr);
            cairo_paint_with_alpha(cr, night_op);
        }
    }
    cairo_restore(cr); /* end screen clip */

    gg_draw_keycap(cr, 86.0, 148.0, 20.0, 18.0, "", k1_p, p);
    gg_draw_keycap(cr, 110.0, 148.0, 20.0, 18.0, "", k2_p, p);
    gg_draw_keycap(cr, 134.0, 148.0, 20.0, 18.0, "", k3_p, p);
    gg_draw_mic_pip(cr, 194.0, 157.0, is_night, p);
    gg_draw_cursor(cr, cur_x, cur_y, cur_op, cur_sc, cur_rip, is_night, p);
}

static inline void gg_draw_mode_voice(cairo_t *cr, double t, gboolean is_static,
                                      const GgPalette *p) {
    GgRect sh = gg_begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    gboolean show_night = TRUE;
    gboolean mic_muted = FALSE;
    double edge_op = 0.0;
    double day_rip = 0.0;
    double cur_x = 0.0, cur_y = 0.0, cur_op = 0.0, cur_sc = 1.0, cur_rip = 0.0;

    if (is_static) {
        show_night = TRUE;
        edge_op = 0.78;
        cur_x = sh.x + 11.0;
        cur_y = sh.y + sh.h * 0.48;
        cur_op = 1.0;
        cur_sc = 0.94;
        cur_rip = 0.35;
        mic_muted = FALSE;
    } else {
        double reset = gg_ease_in_out(gg_inv(t, 0.80, 0.92));
        gboolean is_day = (t >= 0.34 && reset < 0.5);
        show_night = !is_day;
        mic_muted = !is_day;
        edge_op = show_night ? (gg_ease_out(gg_inv(t, 0.14, 0.24)) * 0.82) : 0.0;
        if (is_day) day_rip = gg_inv(t, 0.35, 0.78);
        double m = gg_ease_in_out(gg_inv(t, 0.16, 0.30));
        double click = gg_inv(t, 0.30, 0.38);
        cur_op = gg_ease_out(gg_inv(t, 0.10, 0.18)) * (1.0 - gg_ease_out(gg_inv(t, 0.42, 0.52)));
        cur_x = gg_lerp(sh.x + 56.0, sh.x + 10.0, m);
        cur_y = gg_lerp(sh.y + 66.0, sh.y + 54.0, m);
        cur_sc = (click > 0.0 && click < 0.45) ? 0.88 : 1.0;
        cur_rip = click;
    }

    gg_draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, day_rip, 54.0);
    if (show_night) {
        gg_draw_night_sky(cr, sh.x, sh.y, sh.w, sh.h, p);
        gg_set_color(cr, p->night_text, 0.85);
        gg_round_rect(cr, 90.0, 66.0, 60.0, 4.0, 2.0);
        cairo_fill(cr);
        gg_set_color(cr, p->night_text, 0.68);
        gg_round_rect(cr, 102.0, 76.0, 36.0, 4.0, 2.0);
        cairo_fill(cr);
        if (edge_op > 0.001) {
            gg_set_color(cr, p->edge_glow, edge_op);
            cairo_set_line_width(cr, 16.0);
            gg_round_rect(cr, sh.x + 8.0, sh.y + 8.0, sh.w - 16.0, sh.h - 16.0, 4.0);
            cairo_stroke(cr);
        }
    }
    cairo_restore(cr); /* end screen clip */

    static const char *const keys[3] = {"Ctrl", "Shift", "M"};
    gg_draw_keycap_row(cr, 108.0, 148.0, keys, 3, 0.0, p);
    gg_draw_mic_pip(cr, 194.0, 157.0, mic_muted, p);
    gg_draw_cursor(cr, cur_x, cur_y, cur_op, cur_sc, cur_rip, show_night, p);
}

static inline void gg_draw_close_desktop(cairo_t *cr, double t, gboolean is_static,
                                         const GgPalette *p) {
    GgRect sh = gg_begin_desktop_shell(cr, 120.0, 74.0, 174.0, 108.0, p);
    gg_set_color(cr, p->desk_bg, 1.0);
    cairo_rectangle(cr, sh.x, sh.y, sh.w, sh.h);
    cairo_fill(cr);
    gg_round_rect(cr, sh.x + 28.0, sh.y + 22.0, 102.0, 64.0, 5.0);
    gg_set_color(cr, p->desk_win, 1.0);
    cairo_fill_preserve(cr);
    gg_set_color(cr, p->desk_win_stroke, 1.0);
    cairo_set_line_width(cr, 1.0);
    cairo_stroke(cr);
    gg_set_color(cr, p->home_tile, 1.0);
    gg_round_rect(cr, sh.x + 36.0, sh.y + 34.0, 34.0, 4.0, 2.0);
    cairo_fill(cr);

    const double bx = sh.x + sh.w - 13.0;
    const double by = sh.y + 13.0;
    double glow_op = 1.0;
    double btn_op = 0.0;
    double day_rip = 0.0;
    double cur_x = bx, cur_y = by, cur_op = 0.0, cur_sc = 1.0, cur_rip = 0.0;

    if (is_static) {
        glow_op = 1.0;
        btn_op = 1.0;
        cur_op = 1.0;
        cur_sc = 0.94;
        cur_rip = 0.3;
    } else {
        double m = gg_ease_in_out(gg_inv(t, 0.14, 0.32));
        double reveal = gg_ease_out(gg_inv(t, 0.24, 0.34));
        double click = gg_inv(t, 0.36, 0.44);
        double dismiss = gg_ease_out(gg_inv(t, 0.40, 0.50));
        double reset = gg_ease_in_out(gg_inv(t, 0.80, 0.92));
        glow_op = gg_clamp((1.0 - dismiss) + reset * dismiss, 0.0, 1.0);
        btn_op = reveal * (1.0 - dismiss);
        day_rip = gg_inv(t, 0.0, 0.30);
        cur_op = gg_ease_out(gg_inv(t, 0.10, 0.16)) * (1.0 - gg_ease_out(gg_inv(t, 0.46, 0.56)));
        cur_x = gg_lerp(sh.x + 116.0, bx, m);
        cur_y = gg_lerp(sh.y + 62.0, by, m);
        cur_sc = (click > 0.0 && click < 0.45) ? 0.86 : 1.0;
        cur_rip = click;
    }

    if (glow_op > 0.001) {
        gboolean grouped = glow_op < 0.999;
        if (grouped) cairo_push_group(cr);
        gg_draw_day_sky(cr, sh.x, sh.y, sh.w, sh.h, p, day_rip, 48.0);
        if (btn_op > 0.001) {
            cairo_new_path(cr);
            cairo_arc(cr, bx, by, 7.5, 0.0, 2.0 * GG_PI);
            gg_set_color(cr, gg_hex(0xFEFCF7, 1.0), btn_op);
            cairo_fill_preserve(cr);
            gg_set_color(cr, gg_hex(0xD5C6AA, 1.0), btn_op);
            cairo_set_line_width(cr, 1.0);
            cairo_stroke(cr);

            gg_set_color(cr, gg_hex(0x1A1A1A, 1.0), btn_op);
            cairo_set_line_width(cr, 1.4);
            cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
            cairo_new_path(cr);
            cairo_move_to(cr, bx - 2.8, by - 2.8);
            cairo_line_to(cr, bx + 2.8, by + 2.8);
            cairo_move_to(cr, bx + 2.8, by - 2.8);
            cairo_line_to(cr, bx - 2.8, by + 2.8);
            cairo_stroke(cr);
        }
        if (grouped) {
            cairo_pop_group_to_source(cr);
            cairo_paint_with_alpha(cr, glow_op);
        }
    }
    cairo_restore(cr); /* end screen clip */

    gg_draw_cursor(cr, cur_x, cur_y, cur_op, cur_sc, cur_rip, FALSE, p);
    static const char *const keys[2] = {"esc", "Ctrl+W"};
    gg_draw_keycap_row(cr, 120.0, 148.0, keys, 2, 0.0, p);
}

static inline void gg_draw_scene(cairo_t *cr, double width, double height,
                                 GgScene scene, double t, gboolean is_static,
                                 gboolean dark) {
    if (!cr || width <= 0.0 || height <= 0.0) return;
    GgPalette p = gg_palette(dark);
    double sx = width / GG_VIEWBOX_W;
    double sy = height / GG_VIEWBOX_H;
    double scale = sx < sy ? sx : sy;
    double dx = (width - GG_VIEWBOX_W * scale) * 0.5;
    double dy = (height - GG_VIEWBOX_H * scale) * 0.5;

    cairo_save(cr);
    cairo_translate(cr, dx, dy);
    cairo_scale(cr, scale, scale);
    double nt = gg_clamp(t, 0.0, 1.0);
    switch (scene) {
    case GG_SCENE_OPEN_LINUX:
        gg_draw_open_linux(cr, nt, is_static, &p);
        break;
    case GG_SCENE_MODE_TYPE:
        gg_draw_mode_type(cr, nt, is_static, &p);
        break;
    case GG_SCENE_MODE_VOICE:
        gg_draw_mode_voice(cr, nt, is_static, &p);
        break;
    case GG_SCENE_CLOSE:
    default:
        gg_draw_close_desktop(cr, nt, is_static, &p);
        break;
    }
    cairo_restore(cr);
}

static inline void gg_draw_motion_glyph(cairo_t *cr, double width, double height,
                                        gboolean paused, gboolean dark) {
    if (!cr || width <= 0.0 || height <= 0.0) return;
    GgPalette p = gg_palette(dark);
    double cx = width * 0.5;
    double cy = height * 0.5;
    cairo_save(cr);
    gg_set_color(cr, p.soft, 1.0);
    if (paused) {
        cairo_new_path(cr);
        cairo_move_to(cr, cx - 2.6, cy - 4.8);
        cairo_line_to(cr, cx + 4.4, cy);
        cairo_line_to(cr, cx - 2.6, cy + 4.8);
        cairo_close_path(cr);
        cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
        cairo_fill(cr);
    } else {
        gg_round_rect(cr, cx - 3.6, cy - 4.8, 2.4, 9.6, 0.8);
        cairo_fill(cr);
        gg_round_rect(cr, cx + 1.2, cy - 4.8, 2.4, 9.6, 0.8);
        cairo_fill(cr);
    }
    cairo_restore(cr);
}

#ifndef GG_GUIDE_CORE_ONLY

/* ---- GTK4 first-use widget controller ---- */

typedef struct GgGuide GgGuide;

typedef struct {
    GgGuide *guide;
    int idx;
} GgTileSlot;

struct GgGuide {
    GgState state;
    gboolean dark;
    gboolean pointer_moved;
    gboolean has_pointer_origin;
    double origin_x;
    double origin_y;
    guint tick_id;
    GtkSettings *settings;
    gulong settings_sig_id;
    GdkSurface *surface;
    gulong surface_sig_id;
    GtkWidget *card;
    GtkWidget *scroller;
    GtkWidget *pause_btn;
    GtkWidget *pause_glyph;
    GtkWidget *tiles[GG_TILE_COUNT];
    GtkWidget *stages[GG_TILE_COUNT];
    GtkWidget *save_error;
    GtkWidget *accept_button;
    char *pause_a11y;
    char *play_a11y;
    GgTileSlot slots[GG_TILE_COUNT];
    GgGuide **owner_slot;
};

static inline gboolean gg_read_reduced_motion(GtkSettings *settings) {
    if (!settings) return FALSE;
    gboolean animate = TRUE;
    g_object_get(settings, "gtk-enable-animations", &animate, NULL);
    return !animate;
}

static inline void gg_stop_tick(GgGuide *g) {
    if (g->tick_id && g->card) {
        gtk_widget_remove_tick_callback(g->card, g->tick_id);
    }
    g->tick_id = 0;
    g->state.has_last_frame = FALSE;
}

static inline void gg_disconnect_surface(GgGuide *g) {
    if (g->surface && g->surface_sig_id) {
        g_signal_handler_disconnect(g->surface, g->surface_sig_id);
    }
    g->surface = NULL;
    g->surface_sig_id = 0;
}

static inline void gg_disconnect_settings(GgGuide *g) {
    if (g->settings && g->settings_sig_id) {
        g_signal_handler_disconnect(g->settings, g->settings_sig_id);
    }
    g->settings = NULL;
    g->settings_sig_id = 0;
}

static gboolean gg_on_tick(GtkWidget *widget, GdkFrameClock *clock, gpointer data) {
    (void)widget;
    GgGuide *g = (GgGuide *)data;
    int idx = gg_state_advance(&g->state, gdk_frame_clock_get_frame_time(clock));
    if (idx < 0) {
        g->tick_id = 0;
        return G_SOURCE_REMOVE;
    }
    gtk_widget_queue_draw(g->stages[idx]);
    return G_SOURCE_CONTINUE;
}

static inline void gg_sync_ui(GgGuide *g) {
    gboolean paused = g->state.reduced_motion || g->state.user_paused;
    gboolean show_pause = gg_state_pause_visible(&g->state);
    gtk_widget_set_visible(g->pause_btn, show_pause);
    const char *lbl = paused ? g->play_a11y : g->pause_a11y;
    gtk_widget_set_tooltip_text(g->pause_btn, lbl);
    gtk_accessible_update_property(
        GTK_ACCESSIBLE(g->pause_btn),
        GTK_ACCESSIBLE_PROPERTY_LABEL, lbl,
        -1);
    gtk_widget_queue_draw(g->pause_glyph);

    for (int i = 0; i < GG_TILE_COUNT; ++i) {
        gboolean is_active = gg_state_is_tile_active(&g->state, i);
        if (is_active) gtk_widget_add_css_class(g->tiles[i], "active");
        else gtk_widget_remove_css_class(g->tiles[i], "active");
        gtk_accessible_update_state(
            GTK_ACCESSIBLE(g->tiles[i]),
            GTK_ACCESSIBLE_STATE_PRESSED,
            is_active ? GTK_ACCESSIBLE_TRISTATE_TRUE : GTK_ACCESSIBLE_TRISTATE_FALSE,
            -1);
        gtk_widget_queue_draw(g->stages[i]);
    }

    if (gg_state_should_tick(&g->state)) {
        if (!g->tick_id && g->card) {
            g->state.has_last_frame = FALSE;
            g->tick_id = gtk_widget_add_tick_callback(g->card, gg_on_tick, g, NULL);
        }
    } else {
        gg_stop_tick(g);
    }
}

static inline void gg_apply_bounds(GgGuide *g, int viewport_w, int viewport_h) {
    if (viewport_w <= 0 || viewport_h <= 0) return;
    gtk_widget_set_size_request(g->card, gg_card_width_for(viewport_w), -1);
    gtk_scrolled_window_set_max_content_height(
        GTK_SCROLLED_WINDOW(g->scroller),
        gg_scroll_max_height_for(viewport_h));
}

static void gg_on_surface_layout(GdkSurface *surface, int width, int height, gpointer data) {
    (void)surface;
    GgGuide *g = (GgGuide *)data;
    if (!g->state.dismissed) gg_apply_bounds(g, width, height);
}

static void gg_on_draw_stage(GtkDrawingArea *area, cairo_t *cr, int width, int height,
                             gpointer data) {
    (void)area;
    GgTileSlot *slot = (GgTileSlot *)data;
    double t = 0.0;
    gboolean is_static = gg_state_tile_frame(&slot->guide->state, slot->idx, &t);
    gg_draw_scene(cr, (double)width, (double)height, (GgScene)slot->idx, t,
                  is_static, slot->guide->dark);
}

static void gg_on_draw_pause(GtkDrawingArea *area, cairo_t *cr, int width, int height,
                             gpointer data) {
    (void)area;
    GgGuide *g = (GgGuide *)data;
    gboolean paused = g->state.reduced_motion || g->state.user_paused;
    gg_draw_motion_glyph(cr, (double)width, (double)height, paused, g->dark);
}

static inline gboolean gg_is_real_pointer(GtkEventController *ctrl) {
    GdkEvent *ev = gtk_event_controller_get_current_event(ctrl);
    if (ev && gdk_event_get_pointer_emulated(ev)) return FALSE;
    GdkDevice *dev = gtk_event_controller_get_current_event_device(ctrl);
    if (dev && gdk_device_get_source(dev) == GDK_SOURCE_TOUCHSCREEN) return FALSE;
    return TRUE;
}

static void gg_on_card_motion(GtkEventControllerMotion *motion, double x, double y,
                              gpointer data) {
    GgGuide *g = (GgGuide *)data;
    if (g->state.dismissed || !gg_is_real_pointer(GTK_EVENT_CONTROLLER(motion))) return;
    if (!g->has_pointer_origin) {
        g->origin_x = x;
        g->origin_y = y;
        g->has_pointer_origin = TRUE;
    } else if (fabs(x - g->origin_x) >= 2.0 || fabs(y - g->origin_y) >= 2.0) {
        g->pointer_moved = TRUE;
    }
}

static void gg_on_tile_enter(GtkEventControllerMotion *motion, double x, double y,
                             gpointer data) {
    (void)x;
    (void)y;
    GgTileSlot *slot = (GgTileSlot *)data;
    GgGuide *g = slot->guide;
    if (g->state.dismissed || !g->pointer_moved) return;
    if (!gg_is_real_pointer(GTK_EVENT_CONTROLLER(motion))) return;
    gg_state_hover_tile(&g->state, slot->idx);
    gg_sync_ui(g);
}

static void gg_on_tile_clicked(GtkButton *button, gpointer data) {
    (void)button;
    GgTileSlot *slot = (GgTileSlot *)data;
    GgGuide *g = slot->guide;
    if (g->state.dismissed) return;
    gg_state_select_tile(&g->state, slot->idx);
    gg_sync_ui(g);
}

static void gg_on_pause_clicked(GtkButton *button, gpointer data) {
    (void)button;
    GgGuide *g = (GgGuide *)data;
    if (g->state.dismissed) return;
    gg_state_toggle_pause(&g->state);
    gg_sync_ui(g);
}

static void gg_on_animations_changed(GObject *settings, GParamSpec *pspec, gpointer data) {
    (void)pspec;
    GgGuide *g = (GgGuide *)data;
    if (g->state.dismissed) return;
    gg_state_set_reduced_motion(&g->state, gg_read_reduced_motion(GTK_SETTINGS(settings)));
    gg_sync_ui(g);
}

static void gg_on_map(GtkWidget *widget, gpointer data) {
    GgGuide *g = (GgGuide *)data;
    if (g->state.dismissed) return;
    g->pointer_moved = FALSE;
    g->has_pointer_origin = FALSE;
    gg_disconnect_surface(g);
    GtkNative *native = gtk_widget_get_native(widget);
    GdkSurface *surface = native ? gtk_native_get_surface(native) : NULL;
    if (surface) {
        g->surface = surface;
        g->surface_sig_id = g_signal_connect(
            surface, "layout", G_CALLBACK(gg_on_surface_layout), g);
        int sw = gdk_surface_get_width(surface);
        int sh = gdk_surface_get_height(surface);
        if (sw > 0 && sh > 0) gg_apply_bounds(g, sw, sh);
    }
    gg_state_set_mapped(&g->state, TRUE);
    gg_sync_ui(g);
}

static void gg_on_unmap(GtkWidget *widget, gpointer data) {
    (void)widget;
    GgGuide *g = (GgGuide *)data;
    gg_disconnect_surface(g);
    gg_state_set_mapped(&g->state, FALSE);
    gg_stop_tick(g);
}

static inline void gg_guide_dismiss(GgGuide *g) {
    if (!g) return;
    gg_state_dismiss(&g->state);
    gg_stop_tick(g);
    gg_disconnect_surface(g);
    gg_disconnect_settings(g);
}

static void gg_on_destroy(GtkWidget *widget, gpointer data) {
    (void)widget;
    GgGuide *g = (GgGuide *)data;
    gg_guide_dismiss(g);
    g->card = NULL;
    g_free(g->pause_a11y);
    g_free(g->play_a11y);
    if (g->owner_slot) *g->owner_slot = NULL;
    g_free(g);
}

static inline GtkWidget *gg_build_label(const char *text, const char *css_class,
                                        float xalign, GtkJustification justify) {
    GtkWidget *lbl = gtk_label_new(text);
    gtk_label_set_wrap(GTK_LABEL(lbl), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(lbl), PANGO_WRAP_WORD_CHAR);
    gtk_label_set_xalign(GTK_LABEL(lbl), xalign);
    gtk_label_set_justify(GTK_LABEL(lbl), justify);
    if (css_class) gtk_widget_add_css_class(lbl, css_class);
    return lbl;
}

static inline GgGuide *gg_guide_new(const char *(*lookup)(const char *),
                                    gboolean dark,
                                    int initial_idx,
                                    int seed_w,
                                    int seed_h,
                                    GCallback on_accept,
                                    GgGuide **owner_slot) {
    GgGuide *g = g_new0(GgGuide, 1);
    g->dark = dark ? TRUE : FALSE;
    g->owner_slot = owner_slot;
    g->pause_a11y = g_strdup(lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_PAUSE_A11Y]));
    g->play_a11y = g_strdup(lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_PLAY_A11Y]));

    GtkSettings *settings = gtk_settings_get_default();
    gboolean reduced = gg_read_reduced_motion(settings);
    gg_state_init(&g->state, initial_idx, reduced);
    if (settings) {
        g->settings = settings;
        g->settings_sig_id = g_signal_connect(
            settings, "notify::gtk-enable-animations",
            G_CALLBACK(gg_on_animations_changed), g);
    }

    g->card = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_widget_set_halign(g->card, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(g->card, GTK_ALIGN_CENTER);
    gtk_widget_set_margin_top(g->card, 24);
    gtk_widget_set_margin_bottom(g->card, 24);
    gtk_widget_set_margin_start(g->card, 24);
    gtk_widget_set_margin_end(g->card, 24);
    gtk_widget_add_css_class(g->card, "guide");
    if (dark) gtk_widget_add_css_class(g->card, "dark");

    GtkEventController *card_motion = gtk_event_controller_motion_new();
    gtk_event_controller_set_propagation_phase(card_motion, GTK_PHASE_CAPTURE);
    g_signal_connect(card_motion, "motion", G_CALLBACK(gg_on_card_motion), g);
    gtk_widget_add_controller(g->card, card_motion);

    /* Header row: title + 44x44 pause/play toggle with centered 28x28 disc. */
    GtkWidget *header = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 8);
    gtk_widget_add_css_class(header, "guide-header");
    GtkWidget *title = gg_build_label(
        lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_GUIDE]), "guide-title", 0.0f, GTK_JUSTIFY_LEFT);
    gtk_widget_set_hexpand(title, TRUE);
    gtk_widget_set_valign(title, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(header), title);

    g->pause_btn = gtk_button_new();
    gtk_widget_add_css_class(g->pause_btn, "guide-pause");
    gtk_widget_set_size_request(g->pause_btn, 44, 44);
    gtk_widget_set_halign(g->pause_btn, GTK_ALIGN_END);
    gtk_widget_set_valign(g->pause_btn, GTK_ALIGN_CENTER);
    gtk_widget_set_cursor_from_name(g->pause_btn, "pointer");

    GtkWidget *disc = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_widget_add_css_class(disc, "guide-pause-disc");
    gtk_widget_set_size_request(disc, 28, 28);
    gtk_widget_set_halign(disc, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(disc, GTK_ALIGN_CENTER);

    g->pause_glyph = gtk_drawing_area_new();
    gtk_drawing_area_set_content_width(GTK_DRAWING_AREA(g->pause_glyph), 26);
    gtk_drawing_area_set_content_height(GTK_DRAWING_AREA(g->pause_glyph), 26);
    gtk_widget_set_halign(g->pause_glyph, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(g->pause_glyph, GTK_ALIGN_CENTER);
    gtk_widget_set_focusable(g->pause_glyph, FALSE);
    gtk_accessible_update_state(
        GTK_ACCESSIBLE(g->pause_glyph), GTK_ACCESSIBLE_STATE_HIDDEN, TRUE, -1);
    gtk_drawing_area_set_draw_func(
        GTK_DRAWING_AREA(g->pause_glyph), gg_on_draw_pause, g, NULL);
    gtk_box_append(GTK_BOX(disc), g->pause_glyph);
    gtk_button_set_child(GTK_BUTTON(g->pause_btn), disc);
    g_signal_connect(g->pause_btn, "clicked", G_CALLBACK(gg_on_pause_clicked), g);
    gtk_box_append(GTK_BOX(header), g->pause_btn);
    gtk_box_append(GTK_BOX(g->card), header);

    /* Scrollable body: lead, 2x2 visual tile grid, and single footer note. */
    g->scroller = gtk_scrolled_window_new();
    gtk_widget_add_css_class(g->scroller, "guide-scroll");
    gtk_scrolled_window_set_policy(
        GTK_SCROLLED_WINDOW(g->scroller), GTK_POLICY_NEVER, GTK_POLICY_AUTOMATIC);
    gtk_scrolled_window_set_propagate_natural_height(GTK_SCROLLED_WINDOW(g->scroller), TRUE);
    gtk_scrolled_window_set_propagate_natural_width(GTK_SCROLLED_WINDOW(g->scroller), FALSE);

    GtkWidget *body_box = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_widget_add_css_class(body_box, "guide-body-box");

    GtkWidget *lead = gg_build_label(
        lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_BODY]), "guide-lead", 0.0f, GTK_JUSTIFY_LEFT);
    gtk_box_append(GTK_BOX(body_box), lead);

    GtkWidget *grid = gtk_grid_new();
    gtk_grid_set_row_spacing(GTK_GRID(grid), GG_TILE_GAP);
    gtk_grid_set_column_spacing(GTK_GRID(grid), GG_TILE_GAP);
    gtk_grid_set_row_homogeneous(GTK_GRID(grid), TRUE);
    gtk_grid_set_column_homogeneous(GTK_GRID(grid), TRUE);
    gtk_widget_set_hexpand(grid, TRUE);

    static const GgWireKey title_keys[GG_TILE_COUNT] = {
        GG_KEY_TILE_OPEN_TITLE,
        GG_KEY_TILE_TYPE_TITLE,
        GG_KEY_TILE_VOICE_TITLE,
        GG_KEY_TILE_FINISH_TITLE,
    };
    static const GgWireKey caption_keys[GG_TILE_COUNT] = {
        GG_KEY_TILE_OPEN_CAPTION,
        GG_KEY_TILE_TYPE_CAPTION,
        GG_KEY_TILE_VOICE_CAPTION,
        GG_KEY_TILE_FINISH_CAPTION,
    };

    for (int i = 0; i < GG_TILE_COUNT; ++i) {
        g->slots[i].guide = g;
        g->slots[i].idx = i;

        const char *tile_title = lookup(GG_GUIDE_WIRE_KEYS[title_keys[i]]);
        const char *tile_caption = lookup(GG_GUIDE_WIRE_KEYS[caption_keys[i]]);

        GtkWidget *btn = gtk_button_new();
        gtk_widget_add_css_class(btn, "guide-tile");
        gtk_widget_set_hexpand(btn, TRUE);
        gtk_widget_set_vexpand(btn, TRUE);
        gtk_widget_set_cursor_from_name(btn, "pointer");
        gtk_accessible_update_property(
            GTK_ACCESSIBLE(btn),
            GTK_ACCESSIBLE_PROPERTY_LABEL, tile_title,
            GTK_ACCESSIBLE_PROPERTY_DESCRIPTION, tile_caption,
            -1);

        GtkWidget *col = gtk_box_new(GTK_ORIENTATION_VERTICAL, 4);
        gtk_widget_set_hexpand(col, TRUE);
        gtk_widget_set_valign(col, GTK_ALIGN_START);

        GtkWidget *stage = gtk_drawing_area_new();
        gtk_drawing_area_set_content_height(GTK_DRAWING_AREA(stage), GG_STAGE_HEIGHT);
        gtk_widget_set_hexpand(stage, TRUE);
        gtk_widget_set_focusable(stage, FALSE);
        gtk_accessible_update_state(
            GTK_ACCESSIBLE(stage), GTK_ACCESSIBLE_STATE_HIDDEN, TRUE, -1);
        gtk_drawing_area_set_draw_func(
            GTK_DRAWING_AREA(stage), gg_on_draw_stage, &g->slots[i], NULL);
        gtk_box_append(GTK_BOX(col), stage);

        GtkWidget *t_lbl = gg_build_label(
            tile_title, "guide-tile-title", 0.5f, GTK_JUSTIFY_CENTER);
        gtk_widget_set_halign(t_lbl, GTK_ALIGN_CENTER);
        gtk_box_append(GTK_BOX(col), t_lbl);

        GtkWidget *c_lbl = gg_build_label(
            tile_caption, "guide-tile-caption", 0.5f, GTK_JUSTIFY_CENTER);
        gtk_widget_set_halign(c_lbl, GTK_ALIGN_CENTER);
        gtk_box_append(GTK_BOX(col), c_lbl);

        gtk_button_set_child(GTK_BUTTON(btn), col);
        g_signal_connect(btn, "clicked", G_CALLBACK(gg_on_tile_clicked), &g->slots[i]);

        GtkEventController *enter = gtk_event_controller_motion_new();
        g_signal_connect(enter, "enter", G_CALLBACK(gg_on_tile_enter), &g->slots[i]);
        gtk_widget_add_controller(btn, enter);

        gtk_grid_attach(GTK_GRID(grid), btn, i % 2, i / 2, 1, 1);
        g->tiles[i] = btn;
        g->stages[i] = stage;
    }

    gtk_box_append(GTK_BOX(body_box), grid);

    GtkWidget *footer = gg_build_label(
        lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_FOOTER]), "guide-footer", 0.0f, GTK_JUSTIFY_LEFT);
    gtk_box_append(GTK_BOX(body_box), footer);

    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(g->scroller), body_box);
    gtk_box_append(GTK_BOX(g->card), g->scroller);

    /* Keep save_error outside the scroll area so retry failures stay visible. */
    g->save_error = gg_build_label(
        lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_SAVE_FAILED]), "error", 0.0f, GTK_JUSTIFY_LEFT);
    gtk_label_set_max_width_chars(GTK_LABEL(g->save_error), 46);
    gtk_widget_set_visible(g->save_error, FALSE);
    gtk_box_append(GTK_BOX(g->card), g->save_error);

    g->accept_button = gtk_button_new_with_label(lookup(GG_GUIDE_WIRE_KEYS[GG_KEY_ACCEPT]));
    gtk_widget_set_halign(g->accept_button, GTK_ALIGN_END);
    gtk_widget_set_size_request(g->accept_button, 120, 44);
    gtk_widget_add_css_class(g->accept_button, "accept");
    gtk_widget_set_cursor_from_name(g->accept_button, "pointer");
    if (on_accept) g_signal_connect(g->accept_button, "clicked", on_accept, NULL);
    gtk_box_append(GTK_BOX(g->card), g->accept_button);

    int init_w = seed_w > 0 ? seed_w : GG_FALLBACK_VIEWPORT_W;
    int init_h = seed_h > 0 ? seed_h : GG_FALLBACK_VIEWPORT_H;
    gg_apply_bounds(g, init_w, init_h);
    gg_sync_ui(g);

    g_signal_connect(g->card, "map", G_CALLBACK(gg_on_map), g);
    g_signal_connect(g->card, "unmap", G_CALLBACK(gg_on_unmap), g);
    g_signal_connect(g->card, "destroy", G_CALLBACK(gg_on_destroy), g);
    return g;
}

#endif /* GG_GUIDE_CORE_ONLY */
