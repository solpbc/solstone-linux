// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! The night sky on the window's ground: one finished picture, drawn over the ground
//! and under the sun. It is made away from the main thread, when a frame is drawn that
//! the last picture doesn't fit, so a Home that isn't drawn makes no sky.

use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;
use std::rc::Rc;
use std::time::Duration;

use gtk::cairo::{self, ImageSurface};
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use solstone_linux::night_sky::{AURORA_STEP, NightSky, STAR_COLOR, TRAIL_WIDTH, night_sky};
use solstone_linux::sun_arc::{Appearance, Rgb, SunTimes};

/// A window being resized waits until it has kept its size this long.
const SETTLE: Duration = Duration::from_millis(150);

/// Everything a picture of the sky is made from.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Sky {
    pub(crate) width: i32,
    pub(crate) height: i32,
    /// Pixels of the display for each pixel of the window.
    pub(crate) scale: i32,
    pub(crate) minutes: f64,
    pub(crate) times: SunTimes,
    pub(crate) appearance: Appearance,
    /// The owner turned the desktop's animations off.
    pub(crate) still: bool,
}

#[derive(Default)]
pub(crate) struct Night {
    picture: RefCell<Option<(Sky, ImageSurface)>>,
    asked: Cell<Option<Sky>>,
}

impl Night {
    /// Draws the last picture, and asks for a new one if it is not of this sky.
    pub(crate) fn draw(self: &Rc<Self>, area: &gtk::DrawingArea, cr: &cairo::Context, sky: Sky) {
        if let Some((made, picture)) = self.picture.borrow().as_ref() {
            let _ = cr.save();
            cr.scale(
                f64::from(sky.width) / f64::from(made.width),
                f64::from(sky.height) / f64::from(made.height),
            );
            if cr.set_source_surface(picture, 0.0, 0.0).is_ok() {
                let _ = cr.paint();
            }
            let _ = cr.restore();
        }
        let last = self.asked.replace(Some(sky));
        if last == Some(sky) {
            return;
        }
        let settled = last.is_none_or(|last| (last.width, last.height) == (sky.width, sky.height));
        let night = Rc::downgrade(self);
        let area = area.downgrade();
        glib::MainContext::default().spawn_local(async move {
            let wanted = || {
                night
                    .upgrade()
                    .filter(|night| night.asked.get() == Some(sky))
            };
            if !settled {
                glib::timeout_future(SETTLE).await;
            }
            if wanted().is_none() {
                return;
            }
            let made = gio::spawn_blocking(move || pixels(sky)).await;
            let (Some(night), Some(area), Ok(Some(pixels))) = (wanted(), area.upgrade(), made)
            else {
                return;
            };
            if let Some(picture) = surface(pixels, sky.width * sky.scale, sky.height * sky.scale) {
                picture.set_device_scale(f64::from(sky.scale), f64::from(sky.scale));
                *night.picture.borrow_mut() = Some((sky, picture));
                area.queue_draw();
            }
        });
    }

    /// There is no sky to keep by day, or on the plain ground.
    pub(crate) fn clear(&self) {
        self.asked.set(None);
        self.picture.borrow_mut().take();
    }
}

fn pixels(sky: Sky) -> Option<Vec<u8>> {
    let night = night_sky(
        f64::from(sky.width),
        f64::from(sky.height),
        sky.minutes,
        sky.times,
        sky.appearance,
        sky.still,
    )?;
    let mut picture = ImageSurface::create(
        cairo::Format::ARgb32,
        sky.width * sky.scale,
        sky.height * sky.scale,
    )
    .ok()?;
    picture.set_device_scale(f64::from(sky.scale), f64::from(sky.scale));
    paint(&picture, night).ok()?;
    let pixels = picture.data().ok()?.to_vec();
    Some(pixels)
}

fn paint(picture: &ImageSurface, night: NightSky) -> Result<(), cairo::Error> {
    let cr = cairo::Context::new(picture)?;
    if let Some(aurora) = night.aurora
        && let Some(small) = surface(aurora.pixels, aurora.width as i32, aurora.height as i32)
    {
        cr.save()?;
        cr.scale(AURORA_STEP, AURORA_STEP);
        cr.set_source_surface(&small, 0.0, 0.0)?;
        cr.source().set_filter(cairo::Filter::Bilinear);
        cr.paint()?;
        cr.restore()?;
    }
    for dot in night.dots {
        let (red, green, blue) = channels(STAR_COLOR);
        cr.set_source_rgba(red, green, blue, dot.alpha);
        cr.arc(dot.at.x, dot.at.y, dot.radius, 0.0, TAU);
        cr.fill()?;
    }
    cr.set_line_width(TRAIL_WIDTH);
    cr.set_line_cap(cairo::LineCap::Round);
    for trail in night.trails {
        let (red, green, blue) = channels(night.trail_color);
        let fade = cairo::LinearGradient::new(trail.from.x, trail.from.y, trail.to.x, trail.to.y);
        fade.add_color_stop_rgba(0.0, red, green, blue, 0.0);
        fade.add_color_stop_rgba(1.0, red, green, blue, trail.alpha);
        cr.set_source(&fade)?;
        cr.move_to(trail.from.x, trail.from.y);
        cr.line_to(trail.to.x, trail.to.y);
        cr.stroke()?;
    }
    Ok(())
}

fn surface(pixels: Vec<u8>, width: i32, height: i32) -> Option<ImageSurface> {
    ImageSurface::create_for_data(pixels, cairo::Format::ARgb32, width, height, width * 4).ok()
}

fn channels(color: Rgb) -> (f64, f64, f64) {
    (
        f64::from(color.r) / 255.0,
        f64::from(color.g) / 255.0,
        f64::from(color.b) / 255.0,
    )
}
