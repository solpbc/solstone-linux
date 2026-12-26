// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The night sky over the sun arc: stars, the figure of the mark's ten tips, the
//! aurora, and the trails of a ten-minute meteor shower at solar midnight.
//!
//! A pure function of the surface size, the local minute, sunrise, sunset and the
//! owner's appearance, like [`crate::sun_arc`]. The same size has the same stars
//! every night. By day there is no sky, and nothing here is worked out.
//!
//! The design is shared with the other apps, so the numbers and the order of the
//! random draws are fixed: a draw that nothing reads still decides which stars follow.

use crate::sun_arc::{
    self, Appearance, Arc, GLOW_COLOR, Point, Rgb, SunFrame, SunTimes, TWILIGHT_MINUTES,
    true_dark_half, wrap_minutes,
};
use std::f64::consts::{PI, TAU};

const PHI: f64 = 1.618_033_988_749_895;
/// Every star, in light and dark.
pub const STAR_COLOR: Rgb = GLOW_COLOR;
/// A trail is this wide.
pub const TRAIL_WIDTH: f64 = 0.9;
/// The aurora is worked out at a quarter of the size and drawn up soft.
pub const AURORA_STEP: f64 = 4.0;

/// One star per this many square pixels of the sky that turns through the night.
const STAR_AREA: f64 = 9000.0;
/// Fainter stars along the sun's road, for each star of the field.
const ROAD_STARS: f64 = 2.6;
/// Each of the four levels of stars comes out as the night passes this.
const LEVEL_AT: [f64; 4] = [0.18, 0.38, 0.58, 0.74];
const TIP_LEVELS: [i32; 10] = [0, 1, 0, 0, 1, 0, 0, 1, 0, 1];
/// The mark's ring over its tips.
const RING_RATIO: f64 = 6.5 / 13.5;
const SHOWER_MINUTES: f64 = 10.0;
const SHOWER_SEED: i32 = 1021;
/// The design rounds a full turn here, so the stars along the road do too.
#[allow(clippy::approx_constant)]
const ROAD_TURN: f64 = 6.283;
const AURORA_EASE_MINUTES: f64 = 45.0;
const AURORA_GREEN: [f64; 3] = [108.0, 240.0, 168.0];
const AURORA_VIOLET: [f64; 3] = [162.0, 124.0, 255.0];

/// What to draw, in order: the aurora, the dots, then the trails.
#[derive(Clone, Debug, PartialEq)]
pub struct NightSky {
    pub aurora: Option<Aurora>,
    pub dots: Vec<Dot>,
    pub trails: Vec<Trail>,
    pub trail_color: Rgb,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub at: Point,
    pub radius: f64,
    pub alpha: f64,
}

/// A meteor's path, clear at `from` and brightest at `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trail {
    pub from: Point,
    pub to: Point,
    pub alpha: f64,
}

/// A small picture, one pixel for each [`AURORA_STEP`] of the surface: blue, green,
/// red, alpha, with the colors already multiplied by the alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Aurora {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// `None` by day. `still` keeps the aurora in one shape for the night.
#[must_use]
pub fn night_sky(
    width: f64,
    height: f64,
    minutes: f64,
    times: SunTimes,
    appearance: Appearance,
    still: bool,
) -> Option<NightSky> {
    let frame = sun_arc::frame(width, height, minutes, times.rise, times.set, appearance);
    if frame.night <= 0.0 {
        return None;
    }
    let sky = Sky {
        width,
        height,
        side: width.min(height),
        arc: sun_arc::arc(width, height),
        dark: appearance == Appearance::Dark,
        frame,
    };
    let hour = sky.hour(minutes, times);
    let mut dots = Vec::new();
    sky.stars(&hour, &mut dots);
    sky.tips(&hour, &mut dots);
    Some(NightSky {
        aurora: (hour.aurora > 0.001).then(|| {
            // A new shape each minute.
            let phase = if still { 2.1 } else { minutes.floor() * 0.9 };
            sky.aurora(hour.aurora, phase)
        }),
        dots,
        trails: sky.trails(&hour),
        trail_color: if sky.dark {
            Rgb {
                r: 0xFC,
                g: 0xF3,
                b: 0xE4,
            }
        } else {
            Rgb {
                r: 0xFF,
                g: 0xFF,
                b: 0xFF,
            }
        },
    })
}

/// How far the night is.
#[derive(Clone, Copy, Debug)]
struct Hour {
    /// How much of the stars is out, 0 to 1.
    stars: f64,
    /// How far the sky has turned, from half a sweep before solar midnight to half after.
    turn: f64,
    aurora: f64,
    /// Minutes since solar midnight.
    since_midnight: f64,
}

struct Sky {
    width: f64,
    height: f64,
    side: f64,
    arc: Arc,
    dark: bool,
    frame: SunFrame,
}

impl Sky {
    fn hour(&self, minutes: f64, times: SunTimes) -> Hour {
        let set = if times.set < times.rise {
            times.set + 1440.0
        } else {
            times.set
        };
        let dusk = set + TWILIGHT_MINUTES;
        let length = wrap_minutes(times.rise - TWILIGHT_MINUTES - dusk);
        let since_dusk = wrap_minutes(minutes - dusk);
        let progress = if length > 0.0 && since_dusk <= length {
            since_dusk / length
        } else if self.frame.t < 0.0 {
            0.0
        } else {
            1.0
        };
        let half = true_dark_half(length);
        let into_dark = wrap_minutes(since_dusk - (length / 2.0 - half));
        let left = 2.0 * half - into_dark;
        Hour {
            stars: (self.frame.night * (1.0 - 0.62 * self.frame.twilight)).clamp(0.0, 1.0),
            turn: self.arc.sweep * (progress - 0.5),
            aurora: if left > 0.0 {
                smooth(into_dark.min(left) / AURORA_EASE_MINUTES.min(half))
            } else {
                0.0
            },
            since_midnight: wrap_minutes(since_dusk - length / 2.0),
        }
    }

    /// Where a point of the sky is once the sky has turned.
    fn turned(&self, p: Point, angle: f64) -> Point {
        let centre = self.arc.centre;
        let (dx, dy) = (p.x - centre.x, p.y - centre.y);
        let (sin, cos) = angle.sin_cos();
        Point {
            x: centre.x + dx * cos - dy * sin,
            y: centre.y + dx * sin + dy * cos,
        }
    }

    /// Stars step back where the sun's light is.
    fn beside_the_light(&self, p: Point) -> f64 {
        let light: f64 = [self.frame.halo, self.frame.glow]
            .iter()
            .flatten()
            .map(|glow| glow.at(p))
            .sum();
        1.0 - (1.9 * light).min(0.9)
    }

    /// Level 0 is the brightest. On a light sky a star is a little larger and brighter.
    fn level(&self, level: i32) -> (f64, f64) {
        let radius = 1.75 * PHI.powf(-0.5 * f64::from(level));
        let alpha = 0.92 * PHI.powf(-0.75 * f64::from(level));
        if self.dark {
            (radius, alpha)
        } else {
            (radius, (alpha * 1.05 + 0.08).min(1.0))
        }
    }

    fn grown(&self, radius: f64) -> f64 {
        if self.dark { radius } else { radius * 1.1 }
    }

    fn stars(&self, hour: &Hour, dots: &mut Vec<Dot>) {
        for star in field(self.width, self.height, self.side, &self.arc) {
            let at = self.turned(star.at, hour.turn);
            if at.x < -3.0 || at.y < -3.0 || at.x > self.width + 3.0 || at.y > self.height + 3.0 {
                continue;
            }
            let out = smooth((hour.stars - LEVEL_AT[star.level as usize]) / 0.2);
            if out <= 0.0 {
                continue;
            }
            let (radius, alpha) = self.level(star.level);
            let alpha = alpha * out * self.beside_the_light(at);
            if alpha >= 0.01 {
                push_star(dots, at, self.grown(radius), alpha);
            }
        }
    }

    /// Ten stars where the beams of the noon sun end.
    fn tips(&self, hour: &Hour, dots: &mut Vec<Dot>) {
        let out = smooth((hour.stars - 0.3) / 0.35);
        for (beam, level) in (0..).zip(TIP_LEVELS) {
            let noon = self.arc.at(0.5);
            let at = self.turned(along(noon, beam, self.arc.sun / PHI), hour.turn);
            let (radius, alpha) = self.level(level);
            let alpha = (alpha * 1.25).min(1.0) * out * self.beside_the_light(at);
            if alpha <= 0.01 {
                continue;
            }
            let radius = self.grown((radius * 1.35 + 0.4) * 0.8);
            dots.push(Dot {
                at,
                radius: radius * 4.2,
                alpha: alpha * 0.14,
            });
            push_star(dots, at, radius, alpha);
        }
    }

    /// A trail shows from the start of the minute its meteor falls in until the shower ends.
    fn trails(&self, hour: &Hour) -> Vec<Trail> {
        if hour.since_midnight >= SHOWER_MINUTES || hour.stars <= 0.2 {
            return Vec::new();
        }
        let middle = self.turned(self.arc.at(0.5), hour.turn);
        let peak = if self.dark { 0.95 } else { 0.98 };
        shower(self.side)
            .into_iter()
            .filter(|meteor| hour.since_midnight * 60.0 + 59.0 >= meteor.falls_at)
            .map(|meteor| {
                let start = self.arc.sun * RING_RATIO * (0.25 + 0.4 * (meteor.offset - 1.05));
                Trail {
                    from: along(middle, meteor.beam, start),
                    to: along(middle, meteor.beam, start + meteor.length),
                    alpha: peak * 0.42 * meteor.brightness,
                }
            })
            .collect()
    }

    /// Rays standing on the sun's road, green below and violet above.
    fn aurora(&self, strength: f64, phase: f64) -> Aurora {
        let (width, height) = (
            (self.width / AURORA_STEP).ceil() as usize,
            (self.height / AURORA_STEP).ceil() as usize,
        );
        let peak = strength * if self.dark { 0.34 } else { 0.42 * 1.3 };
        let step = (phase * 3.0).floor();
        let mut picture = vec![[0.0f64; 4]; width * height];
        for column in 0..width {
            let x = column as f64 * AURORA_STEP + AURORA_STEP / 2.0;
            let across = x / self.side;
            let dx = x - self.arc.centre.x;
            let road = self.arc.centre.y - (self.arc.radius.powi(2) - dx * dx).max(0.0).sqrt();
            let bottom = road + self.side * 0.04 * (across * 6.0 + phase * 0.8).sin();
            let fold =
                0.5 + 0.5 * (across * 9.0 + phase).sin() * (across * 3.3 - phase * 0.6).sin();
            let ray = (hash(column as f64, step) + hash(column as f64 + 1.0, step)) / 2.0;
            let light = peak
                * (0.3 + 0.7 * fold * fold)
                * (0.55 + 0.45 * (across * 27.0 + phase * 2.3).sin())
                * (0.45 + 0.75 * ray);
            if light < 0.004 {
                continue;
            }
            let low = bottom / AURORA_STEP + 2.0;
            let high = (bottom - self.side * 0.42 * (0.7 + 0.3 * fold)) / AURORA_STEP;
            for row in 0..height {
                let color = ray_color((low - (row as f64 + 0.5)) / (low - high), light);
                // Each ray is a little wider than its column.
                for (next, share) in [(column, 1.0), (column + 1, 0.2)] {
                    if next < width {
                        let under = &mut picture[row * width + next];
                        let clear = 1.0 - color[3] * share;
                        for (channel, value) in under.iter_mut().zip(color) {
                            *channel = value * share + *channel * clear;
                        }
                    }
                }
            }
        }
        let pixels = soften(&picture, width, height)
            .iter()
            .flat_map(|[red, green, blue, alpha]| {
                [*blue, *green, *red, *alpha].map(|value| (value * 255.0).round() as u8)
            })
            .collect();
        Aurora {
            width,
            height,
            pixels,
        }
    }
}

struct Star {
    at: Point,
    level: i32,
}

/// Every star that crosses the surface tonight, where it is at solar midnight.
fn field(width: f64, height: f64, side: f64, arc: &Arc) -> Vec<Star> {
    let mut near = f64::INFINITY;
    let mut far = 0.0f64;
    let mut first = f64::INFINITY;
    let mut last = f64::NEG_INFINITY;
    for step in 0..=400 {
        let f = f64::from(step) / 100.0;
        let (x, y) = if f < 1.0 {
            (f * width, 0.0)
        } else if f < 2.0 {
            (width, (f - 1.0) * height)
        } else if f < 3.0 {
            ((3.0 - f) * width, height)
        } else {
            (0.0, (4.0 - f) * height)
        };
        let (dx, dy) = (x - arc.centre.x, y - arc.centre.y);
        let mut angle = dy.atan2(dx);
        while angle - arc.from > PI {
            angle -= TAU;
        }
        while angle - arc.from < -PI {
            angle += TAU;
        }
        near = near.min(dx.hypot(dy));
        far = far.max(dx.hypot(dy));
        first = first.min(angle);
        last = last.max(angle);
    }
    let turn = arc.sweep.abs() / 2.0 + 0.01;
    let (first, last) = (first - turn, last + turn);
    let (near, far) = ((near - 4.0).max(0.0), far + 4.0);
    let rings = far * far - near * near;
    let count = (0.5 * rings * (last - first) / STAR_AREA).round();

    let mut random = Random((width * 7919.0 + height * 104_729.0 + 124.0) as i64 as i32);
    let mut stars = Vec::new();
    let mut push = |random: &mut Random, radius: f64, angle: f64, level: i32| {
        stars.push(Star {
            at: Point {
                x: arc.centre.x + radius * angle.cos(),
                y: arc.centre.y + radius * angle.sin(),
            },
            level,
        });
        // The design's twinkle, which nothing shows.
        for _ in 0..4 {
            random.next();
        }
    };
    for _ in 0..count as u32 {
        let radius = (near * near + random.next() * rings).sqrt();
        let angle = first + random.next() * (last - first);
        let level = match random.next() {
            r if r < 0.07 => 0,
            r if r < 0.23 => 1,
            r if r < 0.53 => 2,
            _ => 3,
        };
        push(&mut random, radius, angle, level);
    }
    for _ in 0..(count * ROAD_STARS).round() as u32 {
        let spread =
            (-2.0 * (random.next() + 1e-9).ln()).sqrt() * (ROAD_TURN * random.next()).cos();
        let angle = first + random.next() * (last - first);
        let level = if random.next() < 0.12 { 2 } else { 3 };
        push(
            &mut random,
            arc.radius + spread * side / PHI.powi(4),
            angle,
            level,
        );
    }
    stars
}

struct Meteor {
    /// Seconds after solar midnight.
    falls_at: f64,
    beam: i32,
    offset: f64,
    length: f64,
    brightness: f64,
}

/// The same eleven every night.
fn shower(side: f64) -> Vec<Meteor> {
    let mut random = Random(SHOWER_SEED);
    (0..11)
        .map(|n| {
            let falls_at = (f64::from(n) + 0.15 + random.next() * 0.7) * 54.5;
            random.next(); // how long it falls, which a still trail doesn't show
            let beam = (random.next() * 10.0).floor() as i32;
            let offset = 1.05 + random.next() * 1.1;
            let length = side * (0.16 + random.next() * 0.14);
            random.next(); // a lane, for a shower that falls one way
            Meteor {
                falls_at,
                beam,
                offset,
                length,
                brightness: 0.65 + random.next() * 0.35,
            }
        })
        .collect()
}

fn push_star(dots: &mut Vec<Dot>, at: Point, radius: f64, alpha: f64) {
    dots.push(Dot { at, radius, alpha });
    if radius > 1.3 && alpha > 0.4 {
        dots.push(Dot {
            at,
            radius: radius * 2.6,
            alpha: alpha * 0.16,
        });
    }
}

/// A point `distance` out from `from`, along one of the mark's ten beams.
fn along(from: Point, beam: i32, distance: f64) -> Point {
    let angle = f64::from(36 * beam - 90).to_radians();
    Point {
        x: from.x + distance * angle.cos(),
        y: from.y + distance * angle.sin(),
    }
}

/// One ray's color at `t` from its foot (0) to its end (1), multiplied by its alpha.
fn ray_color(t: f64, light: f64) -> [f64; 4] {
    const STOPS: [(f64, f64, f64); 5] = [
        // place, alpha, how violet
        (0.0, 0.0, 0.0),
        (0.06, 1.0, 0.0),
        (0.35, 0.55, 0.0),
        (0.7, 0.3, 1.0),
        (1.0, 0.0, 1.0),
    ];
    for pair in STOPS.windows(2) {
        let ((from, a0, v0), (to, a1, v1)) = (pair[0], pair[1]);
        if t >= from && t < to {
            let k = (t - from) / (to - from);
            let alpha = light * (a0 + (a1 - a0) * k);
            let violet = v0 + (v1 - v0) * k;
            let mix = |i: usize| {
                (AURORA_GREEN[i] + (AURORA_VIOLET[i] - AURORA_GREEN[i]) * violet) / 255.0 * alpha
            };
            return [mix(0), mix(1), mix(2), alpha];
        }
    }
    [0.0; 4]
}

/// A small blur, across and then down.
fn soften(picture: &[[f64; 4]], width: usize, height: usize) -> Vec<[f64; 4]> {
    const REACH: usize = 3;
    let mut share = [0.0f64; 2 * REACH + 1];
    for (i, value) in share.iter_mut().enumerate() {
        let d = i as f64 - REACH as f64;
        *value = (-d * d / (2.0 * 0.9 * 0.9)).exp();
    }
    let total: f64 = share.iter().sum();
    let pass = |source: &[[f64; 4]], step: usize, place: fn(usize, usize) -> usize, end: usize| {
        let mut out = vec![[0.0f64; 4]; source.len()];
        for (index, pixel) in out.iter_mut().enumerate() {
            let here = place(index, width);
            for (i, share) in share.iter().enumerate() {
                if here + i >= REACH && here + i - REACH < end {
                    let from = source[index + i * step - REACH * step];
                    for (channel, value) in pixel.iter_mut().zip(from) {
                        *channel += value * share / total;
                    }
                }
            }
        }
        out
    };
    let across = pass(picture, 1, |index, width| index % width, width);
    pass(&across, width, |index, width| index / width, height)
}

fn smooth(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn hash(a: f64, b: f64) -> f64 {
    let x = (a * 12.9898 + b * 78.233).sin() * 43758.5453;
    x - x.floor()
}

struct Random(i32);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6D2B_79F5);
        let seed = self.0 as u32;
        let mut t = (seed ^ (seed >> 15)).wrapping_mul(1 | seed);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMES: SunTimes = SunTimes {
        rise: 408.0,
        set: 1136.0,
    };

    fn close(got: f64, expect: f64) {
        assert!((got - expect).abs() < 0.002, "{got} is not {expect}");
    }

    fn sky(width: f64, height: f64, minutes: f64) -> Sky {
        Sky {
            width,
            height,
            side: width.min(height),
            arc: sun_arc::arc(width, height),
            dark: true,
            frame: sun_arc::frame(
                width,
                height,
                minutes,
                TIMES.rise,
                TIMES.set,
                Appearance::Dark,
            ),
        }
    }

    /// The numbers are from the shared design, so every app has the same sky.
    #[test]
    fn the_stars_are_where_the_other_apps_have_them() {
        for (width, height, count, some) in [
            (
                1440.0,
                900.0,
                3078,
                [
                    (0, -479.072, 36.265, 2),
                    (1, 2009.284, 939.394, 3),
                    (1539, -255.525, -523.239, 2),
                    (3077, 924.369, -47.429, 3),
                ],
            ),
            (
                393.0,
                852.0,
                788,
                [
                    (0, -264.233, 330.579, 3),
                    (1, -705.079, -84.899, 2),
                    (394, 732.679, 1205.733, 3),
                    (787, 296.386, 560.156, 3),
                ],
            ),
        ] {
            let stars = field(
                width,
                height,
                f64::min(width, height),
                &sun_arc::arc(width, height),
            );
            assert_eq!(stars.len(), count);
            for (index, x, y, level) in some {
                close(stars[index].at.x, x);
                close(stars[index].at.y, y);
                assert_eq!(stars[index].level, level);
            }
        }
    }

    #[test]
    fn the_figure_and_the_shower_are_where_the_other_apps_have_them() {
        let arc = sun_arc::arc(1440.0, 900.0);
        for (beam, x, y) in [(0, 872.818, -195.582), (3, 1300.793, 393.476)] {
            let tip = along(arc.at(0.5), beam, arc.sun / PHI);
            close(tip.x, x);
            close(tip.y, y);
        }
        let meteors = shower(900.0);
        assert_eq!(meteors.len(), 11);
        for (index, falls_at, beam, offset, length, brightness) in [
            (0, 44.36704, 2, 1.97192, 252.65431, 0.89462),
            (10, 583.06304, 0, 1.64601, 211.55819, 0.68485),
        ] {
            let meteor = &meteors[index];
            close(meteor.falls_at, falls_at);
            assert_eq!(meteor.beam, beam);
            close(meteor.offset, offset);
            close(meteor.length, length);
            close(meteor.brightness, brightness);
        }
    }

    #[test]
    fn the_night_is_as_far_as_in_the_other_apps() {
        for (minutes, stars, turn, aurora, since_midnight) in [
            (1150.0, 0.219_132, 0.314_159, 0.0, 1098.0),
            (1175.0, 0.381_352, -0.305_486, 0.0, 1123.0),
            (1300.0, 0.654_173, -0.185_026, 0.0, 1248.0),
            (1412.0, 1.0, -0.077_094, 0.126_200, 1360.0),
            (1435.0, 1.0, -0.054_930, 0.824_593, 1383.0),
            (60.0, 1.0, 0.007_709, 1.0, 8.0),
            (390.0, 0.268_368, 0.314_159, 0.0, 338.0),
        ] {
            let hour = sky(1440.0, 900.0, minutes).hour(minutes, TIMES);
            for (got, expect) in [
                (hour.stars, stars),
                (hour.turn, turn),
                (hour.aurora, aurora),
                (hour.since_midnight, since_midnight),
            ] {
                assert!((got - expect).abs() < 1e-5, "{minutes}: {got} {expect}");
            }
        }
    }

    #[test]
    fn a_day_has_no_sky_and_a_shower_leaves_when_it_is_over() {
        let at =
            |minutes, still| night_sky(1440.0, 900.0, minutes, TIMES, Appearance::Light, still);
        for noon in [TIMES.rise, 780.0, TIMES.set] {
            assert_eq!(at(noon, false), None);
        }
        let dusk = at(TIMES.set + 60.0, false).unwrap();
        assert!(dusk.aurora.is_none() && dusk.trails.is_empty() && !dusk.dots.is_empty());
        // Solar midnight is at 0:52.
        let trails = |minutes| at(minutes, false).unwrap().trails.len();
        assert_eq!(trails(51.0), 0);
        assert_eq!(trails(52.0), 1);
        assert!(trails(56.0) > 1 && trails(56.0) < 11);
        assert_eq!(trails(61.0), 11);
        assert_eq!(trails(62.0), 0);
    }

    #[test]
    fn the_aurora_changes_with_the_minute_unless_it_is_kept_still() {
        let aurora = |minutes, still| {
            night_sky(480.0, 400.0, minutes, TIMES, Appearance::Dark, still)
                .and_then(|sky| sky.aurora)
                .unwrap()
        };
        assert_ne!(aurora(52.0, false), aurora(53.0, false));
        assert_eq!(aurora(52.0, true), aurora(53.0, true));
        let picture = aurora(52.0, false);
        assert_eq!(picture.pixels.len(), picture.width * picture.height * 4);
        assert!(picture.pixels.iter().any(|value| *value > 0));
        for pixel in picture.pixels.chunks_exact(4) {
            assert!(pixel[..3].iter().all(|color| *color <= pixel[3]));
        }
    }
}
