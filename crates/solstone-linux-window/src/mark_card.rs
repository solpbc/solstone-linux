// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use gtk::cairo;
use gtk::prelude::*;
use resvg::usvg::{Options, Tree, fontdb};
use solstone_linux::copy::CopyKey;
use solstone_linux::window_control::MarkRenderDocument;
use std::sync::{Arc, OnceLock};

static FONT_DATA: &[u8] = include_bytes!("../assets/Comfortaa-Bold.ttf");

pub fn mark_card_accessible_name(mark: &MarkRenderDocument) -> String {
    solstone_linux::copy::journal_mark_speech(
        &mark.icon1.color.name,
        &mark.icon2.color.name,
        &mark.words[0],
        &mark.words[1],
    )
}

pub fn create_font_database() -> fontdb::Database {
    let mut db = fontdb::Database::new();
    db.load_font_data(FONT_DATA.to_vec());
    db
}

fn shared_font_database() -> Arc<fontdb::Database> {
    static FONT_DB: OnceLock<Arc<fontdb::Database>> = OnceLock::new();
    Arc::clone(FONT_DB.get_or_init(|| Arc::new(create_font_database())))
}

const CARD_WIDTH: f32 = 240.0;
const CARD_HEIGHT: f32 = 130.0;
const CARD_SIDE_PADDING: f32 = 22.0;

/// The width of the two words as the card draws them, in the bundled font.
fn measured_words_width(word1: &str, word2: &str) -> Option<f32> {
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><text font-family="Comfortaa" font-weight="700" font-size="18" xml:space="preserve">{word1} · {word2}</text></svg>"##
    );
    let options = Options {
        fontdb: shared_font_database(),
        ..Options::default()
    };
    let tree = Tree::from_str(&svg, &options).ok()?;
    Some(tree.root().abs_bounding_box().width())
}

/// The card hugs its content, and never gets narrower than the chips' usual card.
pub fn mark_card_width(mark: &MarkRenderDocument) -> f32 {
    let word1 = gtk::glib::markup_escape_text(&mark.words[0].to_lowercase());
    let word2 = gtk::glib::markup_escape_text(&mark.words[1].to_lowercase());
    measured_words_width(&word1, &word2).map_or(CARD_WIDTH, |words| {
        (words + 2.0 * CARD_SIDE_PADDING).ceil().max(CARD_WIDTH)
    })
}

pub fn build_mark_card_svg(mark: &MarkRenderDocument) -> String {
    let total_width = mark_card_width(mark);
    let total_height = CARD_HEIGHT;
    let chip_y = 20.0;
    let chip1_cx = (total_width - (48.0 * 2.0 + 11.0)) / 2.0 + 24.0;
    let chip1_cy = chip_y + 24.0;
    let chip2_cx = chip1_cx + 48.0 + 11.0;
    let chip2_cy = chip_y + 24.0;

    let w1 = gtk::glib::markup_escape_text(&mark.words[0].to_lowercase());
    let w2 = gtk::glib::markup_escape_text(&mark.words[1].to_lowercase());

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{total_width}" height="{total_height}" viewBox="0 0 {total_width} {total_height}">
  <rect x="0.5" y="0.5" width="{}" height="{}" rx="12" fill="#fffdf9" stroke="#e7d8c6" stroke-width="1"/>
  <g transform="rotate({}, {chip1_cx}, {chip1_cy})">
    <rect x="{}" y="{}" width="48" height="48" rx="12" fill="{}" fill-opacity="0.12" stroke="{}" stroke-width="2"/>
    <g transform="translate({}, {})">
      <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        {}
      </svg>
    </g>
  </g>
  <g transform="rotate({}, {chip2_cx}, {chip2_cy})">
    <rect x="{}" y="{}" width="48" height="48" rx="12" fill="{}" fill-opacity="0.12" stroke="{}" stroke-width="2"/>
    <g transform="translate({}, {})">
      <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="{}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
        {}
      </svg>
    </g>
  </g>
  <text x="{}" y="105" font-family="Comfortaa" font-weight="700" font-size="18" text-anchor="middle" xml:space="preserve"><tspan fill="#1A1A1A">{w1}</tspan><tspan fill="#6E6453"> · </tspan><tspan fill="#1A1A1A">{w2}</tspan></text>
</svg>"##,
        total_width - 1.0,
        total_height - 1.0,
        mark.icon1.rot,
        chip1_cx - 24.0,
        chip1_cy - 24.0,
        mark.icon1.color.hex,
        mark.icon1.color.hex,
        chip1_cx - 14.0,
        chip1_cy - 14.0,
        mark.icon1.color.hex,
        mark.icon1.svg,
        mark.icon2.rot,
        chip2_cx - 24.0,
        chip2_cy - 24.0,
        mark.icon2.color.hex,
        mark.icon2.color.hex,
        chip2_cx - 14.0,
        chip2_cy - 14.0,
        mark.icon2.color.hex,
        mark.icon2.svg,
        total_width / 2.0,
    )
}

pub fn render_mark_card_svg(svg_str: &str, scale: f32) -> Option<resvg::tiny_skia::Pixmap> {
    let opt = Options {
        fontdb: shared_font_database(),
        ..Options::default()
    };
    let tree = Tree::from_str(svg_str, &opt).ok()?;
    let width = (tree.size().width() * scale).ceil() as u32;
    let height = (tree.size().height() * scale).ceil() as u32;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

pub fn semibold_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    let attributes = gtk::pango::AttrList::new();
    attributes.insert(gtk::pango::AttrInt::new_weight(
        gtk::pango::Weight::Semibold,
    ));
    label.set_attributes(Some(&attributes));
    label
}

pub fn create_mark_card_widget(mark: MarkRenderDocument) -> gtk::Widget {
    let accessible_name = mark_card_accessible_name(&mark);
    let width = mark_card_width(&mark);
    create_card_widget(build_mark_card_svg(&mark), accessible_name, width)
}

/// The card with its heading above it, for a mark the owner has confirmed.
pub fn create_headed_mark_card_widget(mark: MarkRenderDocument, heading: CopyKey) -> gtk::Widget {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card.set_halign(gtk::Align::Center);
    card.append(&semibold_label(heading.as_str()));
    card.append(&create_mark_card_widget(mark));
    card.upcast()
}

/// What a mark slot draws when it has no mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EmptyMark {
    /// No journal identity here yet.
    Generic,
    /// A mark exists and can't be shown right now.
    Unavailable,
    /// Something answered and presented no identity. It isn't ours, so no brand colour.
    NotPresented,
}

fn split_middot_pair(phrase: &str) -> (&str, &str) {
    match phrase.split_once('·') {
        Some((first, second)) => (first.trim(), second.trim()),
        None => (phrase.trim(), ""),
    }
}

fn empty_mark_card_svg(state: EmptyMark) -> (String, &'static str) {
    let (first, second, speech, fill, border1, border2, backing, dash, rotation, glyph) =
        match state {
            EmptyMark::Unavailable => (
                CopyKey::MarkUnavailableFirst.as_str(),
                CopyKey::MarkUnavailableSecond.as_str(),
                CopyKey::MarkUnavailableSpeech,
                "#FEFCF8",
                "#ECE3D0",
                "#ECE3D0",
                "0",
                "none",
                0,
                "?",
            ),
            EmptyMark::Generic => (
                CopyKey::MarkGenericFirst.as_str(),
                CopyKey::MarkGenericSecond.as_str(),
                CopyKey::MarkGenericSpeech,
                "#FEFCF8",
                "#B06A1A",
                "#A57F0E",
                "6",
                "5.69 4.27",
                45,
                "",
            ),
            EmptyMark::NotPresented => {
                let (first, second) = split_middot_pair(CopyKey::MarkNotPresented.as_str());
                (
                    first,
                    second,
                    CopyKey::UnknownJournalNoIdentity,
                    "#FEFCF8",
                    "#6E6453",
                    "#6E6453",
                    "6",
                    "5.69 4.27",
                    45,
                    "",
                )
            }
        };
    let w1 = gtk::glib::markup_escape_text(first);
    let w2 = gtk::glib::markup_escape_text(second);
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="240" height="130" viewBox="0 0 240 130">
<rect x="0.5" y="0.5" width="239" height="129" rx="12" fill="#fffdf9" stroke="#e7d8c6"/>
<rect x="66.5" y="20" width="48" height="48" rx="12" fill="{fill}" stroke="{fill}" stroke-width="{backing}"/>
<rect x="66.5" y="20" width="48" height="48" rx="12" fill="none" stroke="{border1}" stroke-width="2" stroke-dasharray="{dash}"/>
<g transform="rotate({rotation},149.5,44)"><rect x="125.5" y="20" width="48" height="48" rx="12" fill="{fill}" stroke="{fill}" stroke-width="{backing}"/><rect x="125.5" y="20" width="48" height="48" rx="12" fill="none" stroke="{border2}" stroke-width="2" stroke-dasharray="{dash}"/></g>
<text x="90.5" y="53" font-family="Comfortaa" font-size="28" text-anchor="middle" fill="#6E6453">{glyph}</text>
<text x="149.5" y="53" font-family="Comfortaa" font-size="28" text-anchor="middle" fill="#6E6453">{glyph}</text>
<text x="120" y="105" font-family="Comfortaa" font-weight="700" font-size="18" text-anchor="middle" xml:space="preserve"><tspan fill="#1A1A1A">{w1}</tspan><tspan fill="#6E6453"> · </tspan><tspan fill="#1A1A1A">{w2}</tspan></text></svg>"##
    );
    (svg, speech.as_str())
}

pub fn create_empty_mark_widget(unavailable: bool) -> gtk::Widget {
    create_empty_state_widget(if unavailable {
        EmptyMark::Unavailable
    } else {
        EmptyMark::Generic
    })
}

/// The "what answered" slot when nothing was claimed.
pub fn create_not_presented_mark_widget() -> gtk::Widget {
    create_empty_state_widget(EmptyMark::NotPresented)
}

fn create_empty_state_widget(state: EmptyMark) -> gtk::Widget {
    let (svg, speech) = empty_mark_card_svg(state);
    create_card_widget(svg, speech.into(), CARD_WIDTH)
}

fn create_card_widget(svg: String, accessible_name: String, width: f32) -> gtk::Widget {
    // GtkBuilder is how a GTK 4.6 binding sets an accessible label: the direct call
    // needs the crate's 4.10 feature, above this window's floor.
    let name = gtk::glib::markup_escape_text(&accessible_name);
    let ui = format!(
        r#"<interface><object class="GtkDrawingArea" id="card"><property name="accessible-role">img</property><property name="focusable">true</property><accessibility><property name="label">{name}</property></accessibility></object></interface>"#
    );
    let area: gtk::DrawingArea = gtk::Builder::from_string(&ui)
        .object("card")
        .expect("the card's interface names its one object");
    area.set_content_width(width as i32);
    area.set_content_height(CARD_HEIGHT as i32);

    area.set_draw_func(move |widget, cr, _width, _height| paint_svg(widget, cr, &svg));

    area.set_halign(gtk::Align::Center);
    area.upcast()
}

const CHIPS_HEIGHT: f32 = 26.0;
/// The two chips with room for their turn: 48-unit chips, 11 apart, 10 around.
const CHIPS_VIEW_WIDTH: f32 = 127.0;
const CHIPS_VIEW_HEIGHT: f32 = 68.0;

/// The mark's two chips alone, small enough to sit in a line of text.
pub fn build_mark_chips_svg(mark: &MarkRenderDocument) -> String {
    let width = (CHIPS_HEIGHT * CHIPS_VIEW_WIDTH / CHIPS_VIEW_HEIGHT).ceil();
    let chip = |icon: &solstone_linux::window_control::MarkIconDocument, x: f32| {
        let (cx, cy) = (x + 24.0, 34.0);
        format!(
            r##"<g transform="rotate({rot}, {cx}, {cy})"><rect x="{x}" y="10" width="48" height="48" rx="12" fill="{hex}" fill-opacity="0.12" stroke="{hex}" stroke-width="3"/><g transform="translate({}, 20)"><svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">{svg}</svg></g></g>"##,
            x + 10.0,
            rot = icon.rot,
            hex = icon.color.hex,
            svg = icon.svg,
        )
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{CHIPS_HEIGHT}" viewBox="0 0 {CHIPS_VIEW_WIDTH} {CHIPS_VIEW_HEIGHT}">{}{}</svg>"##,
        chip(&mark.icon1, 10.0),
        chip(&mark.icon2, 69.0),
    )
}

/// A drawing area for the chips; [`show_mark_chips`] gives it a mark.
pub fn mark_chips_area() -> gtk::DrawingArea {
    let area = gtk::DrawingArea::new();
    area.set_content_height(CHIPS_HEIGHT as i32);
    area.set_content_width((CHIPS_HEIGHT * CHIPS_VIEW_WIDTH / CHIPS_VIEW_HEIGHT).ceil() as i32);
    area.set_valign(gtk::Align::Center);
    area.set_can_focus(false);
    area
}

pub fn show_mark_chips(area: &gtk::DrawingArea, mark: &MarkRenderDocument) {
    let svg = build_mark_chips_svg(mark);
    area.set_draw_func(move |widget, cr, _width, _height| paint_svg(widget, cr, &svg));
}

fn paint_svg(widget: &gtk::DrawingArea, cr: &cairo::Context, svg: &str) {
    let scale = widget.scale_factor() as f32;
    if let Some(pixmap) = render_mark_card_svg(svg, scale) {
        let width = pixmap.width() as i32;
        let height = pixmap.height() as i32;
        let stride = width * 4;
        let mut cairo_data = pixmap.data().to_vec();
        for pixel in cairo_data.chunks_exact_mut(4) {
            let r = pixel[0];
            let g = pixel[1];
            let b = pixel[2];
            let a = pixel[3];
            pixel[0] = b;
            pixel[1] = g;
            pixel[2] = r;
            pixel[3] = a;
        }
        if let Ok(surface) = cairo::ImageSurface::create_for_data(
            cairo_data,
            cairo::Format::ARgb32,
            width,
            height,
            stride,
        ) {
            cr.save().ok();
            cr.scale(1.0 / scale as f64, 1.0 / scale as f64);
            let _ = cr.set_source_surface(&surface, 0.0, 0.0);
            let _ = cr.paint();
            cr.restore().ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstone_linux::window_control::{MarkColorDocument, MarkIconDocument, MarkRenderDocument};

    fn dark_pixels(
        pixmap: &resvg::tiny_skia::Pixmap,
        xs: std::ops::Range<u32>,
        ys: std::ops::Range<u32>,
    ) -> usize {
        ys.flat_map(|y| xs.clone().map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let pixel = pixmap.pixel(x, y).unwrap();
                pixel.alpha() > 200
                    && pixel.red() < 140
                    && pixel.green() < 140
                    && pixel.blue() < 140
            })
            .count()
    }

    #[test]
    fn empty_mark_words_and_unavailable_questions_draw_visible_ink() {
        for state in [
            EmptyMark::Generic,
            EmptyMark::Unavailable,
            EmptyMark::NotPresented,
        ] {
            let (svg, _) = empty_mark_card_svg(state);
            let pixmap = render_mark_card_svg(&svg, 1.0).unwrap();
            assert!(
                dark_pixels(&pixmap, 20..220, 85..115) > 50,
                "empty mark words must remain visible"
            );
            if state == EmptyMark::Unavailable {
                assert!(
                    dark_pixels(&pixmap, 75..105, 25..60) > 10,
                    "first unavailable chip must contain its question mark"
                );
                assert!(
                    dark_pixels(&pixmap, 135..165, 25..60) > 10,
                    "second unavailable chip must contain its question mark"
                );
            }
        }
    }

    #[test]
    fn nothing_claimed_keeps_the_slot_and_speaks_its_own_name() {
        let (not_presented, speech) = empty_mark_card_svg(EmptyMark::NotPresented);
        let (generic, generic_speech) = empty_mark_card_svg(EmptyMark::Generic);
        assert_eq!(speech, CopyKey::UnknownJournalNoIdentity.as_str());
        assert_ne!(speech, generic_speech);

        // Same two-word slot, so the layout doesn't jump, in its own colour.
        let not_presented = render_mark_card_svg(&not_presented, 1.0).unwrap();
        let generic = render_mark_card_svg(&generic, 1.0).unwrap();
        assert_eq!(not_presented.width(), generic.width());
        assert_eq!(not_presented.height(), generic.height());
        assert_ne!(not_presented.data(), generic.data());
    }

    #[test]
    fn split_middot_pair_and_not_presented_svg_populate_both_word_slots() {
        assert_eq!(split_middot_pair("not · presented"), ("not", "presented"));
        assert_eq!(split_middot_pair("दिखाया · नहीं गया"), ("दिखाया", "नहीं गया"));

        let (first, second) = split_middot_pair(CopyKey::MarkNotPresented.as_str());
        assert!(!first.is_empty() && !first.contains('·'));
        assert!(!second.is_empty() && !second.contains('·'));

        let (svg, _) = empty_mark_card_svg(EmptyMark::NotPresented);
        let expected_slot = format!(
            r##"<tspan fill="#1A1A1A">{}</tspan><tspan fill="#6E6453"> · </tspan><tspan fill="#1A1A1A">{}</tspan>"##,
            gtk::glib::markup_escape_text(first),
            gtk::glib::markup_escape_text(second),
        );
        assert!(
            svg.contains(&expected_slot),
            "not-presented SVG must populate both word slots cleanly: {svg}"
        );
    }

    fn mark_with_words(word1: &str, word2: &str) -> MarkRenderDocument {
        let icon = |name: &str, rot| MarkIconDocument {
            name: name.into(),
            svg: "<path d=\"M0 0 L10 10\"/>".into(),
            color: MarkColorDocument {
                name: "gold".into(),
                hex: "#ffd700".into(),
            },
            rot,
        };
        MarkRenderDocument {
            icon1: icon("star", 0),
            icon2: icon("moon", 45),
            words: [word1.into(), word2.into()],
        }
    }

    #[test]
    fn the_longest_words_stay_inside_the_card() {
        let short = mark_with_words("afoot", "unfixed");
        assert_eq!(mark_card_width(&short), CARD_WIDTH);

        let long = mark_with_words("mammogram", "womanhood");
        let width = mark_card_width(&long);
        assert!(width > CARD_WIDTH, "got {width}");
        let words = measured_words_width("mammogram", "womanhood").unwrap();
        assert!(
            width - words >= 2.0 * CARD_SIDE_PADDING,
            "got {width}, {words}"
        );

        // Rendered, the words leave the card's own edge columns clear.
        let pixmap = render_mark_card_svg(&build_mark_card_svg(&long), 1.0).unwrap();
        assert_eq!(pixmap.width(), width.ceil() as u32);
        assert_eq!(dark_pixels(&pixmap, 2..10, 85..115), 0);
        assert_eq!(
            dark_pixels(&pixmap, pixmap.width() - 10..pixmap.width() - 2, 85..115),
            0
        );
        assert!(dark_pixels(&pixmap, 10..pixmap.width() - 10, 85..115) > 50);
    }

    #[test]
    fn accessible_name_matches_speech() {
        let mark = MarkRenderDocument {
            icon1: MarkIconDocument {
                name: "star".into(),
                svg: "<path d=\"M0 0 L10 10\"/>".into(),
                color: MarkColorDocument {
                    name: "gold".into(),
                    hex: "#ffd700".into(),
                },
                rot: 0,
            },
            icon2: MarkIconDocument {
                name: "moon".into(),
                svg: "<path d=\"M0 0 L10 10\"/>".into(),
                color: MarkColorDocument {
                    name: "silver".into(),
                    hex: "#c0c0c0".into(),
                },
                rot: 45,
            },
            words: ["amber".into(), "river".into()],
        };
        let expected =
            solstone_linux::copy::journal_mark_speech("gold", "silver", "amber", "river");
        assert_eq!(mark_card_accessible_name(&mark), expected);

        let svg = build_mark_card_svg(&mark);
        assert!(!svg.is_empty());
        let database = create_font_database();
        let faces: Vec<_> = database
            .faces()
            .map(|face| (&face.families, face.weight))
            .collect();
        assert!(
            database
                .query(&fontdb::Query {
                    families: &[fontdb::Family::Name("Comfortaa")],
                    weight: fontdb::Weight::BOLD,
                    ..Default::default()
                })
                .is_some(),
            "bundled Comfortaa must resolve: {faces:?}"
        );
        let pixmap = render_mark_card_svg(&svg, 1.0).unwrap();
        let dark_word_pixels = dark_pixels(&pixmap, 20..220, 85..115);
        assert!(
            dark_word_pixels > 50,
            "mark words must draw visible ink; got {dark_word_pixels}, fonts {faces:?}"
        );
    }

    #[test]
    fn shared_font_database_caches_and_matches_fresh_render() {
        let first = shared_font_database();
        let second = shared_font_database();
        assert!(Arc::ptr_eq(&first, &second));

        let mark = mark_with_words("mammogram", "womanhood");
        let svg = build_mark_card_svg(&mark);
        let cached_pixmap = render_mark_card_svg(&svg, 1.0).unwrap();

        let render_with = |fontdb: Arc<fontdb::Database>| {
            let opt = Options {
                fontdb,
                ..Options::default()
            };
            let tree = Tree::from_str(&svg, &opt).unwrap();
            let width = tree.size().width().ceil() as u32;
            let height = tree.size().height().ceil() as u32;
            let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height).unwrap();
            resvg::render(
                &tree,
                resvg::tiny_skia::Transform::identity(),
                &mut pixmap.as_mut(),
            );
            pixmap
        };

        let fresh_pixmap = render_with(Arc::new(create_font_database()));
        assert_eq!(cached_pixmap.width(), fresh_pixmap.width());
        assert_eq!(cached_pixmap.height(), fresh_pixmap.height());
        assert_eq!(cached_pixmap.data(), fresh_pixmap.data());

        // Negative control: rendering without bundled Comfortaa omits the text glyphs.
        let empty_pixmap = render_with(Arc::new(fontdb::Database::new()));
        assert_ne!(cached_pixmap.data(), empty_pixmap.data());

        let fresh_word_width = {
            let word_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><text font-family="Comfortaa" font-weight="700" font-size="18" xml:space="preserve">mammogram · womanhood</text></svg>"##;
            let opt = Options {
                fontdb: Arc::new(create_font_database()),
                ..Options::default()
            };
            Tree::from_str(word_svg, &opt)
                .unwrap()
                .root()
                .abs_bounding_box()
                .width()
        };
        assert_eq!(
            measured_words_width("mammogram", "womanhood"),
            Some(fresh_word_width)
        );
        assert_eq!(
            mark_card_width(&mark),
            (fresh_word_width + 2.0 * CARD_SIDE_PADDING)
                .ceil()
                .max(CARD_WIDTH)
        );
    }
}
