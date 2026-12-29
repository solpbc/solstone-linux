// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use gtk::cairo;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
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
const EMPTY_CHIPS_WIDTH: f32 = 134.0;
const EMPTY_CHIPS_HEIGHT: f32 = 76.0;

/// Card surface and word typography for fallback mark cards (`your · journal`,
/// `mark · unavailable`, `not · presented`). Rendering the translated words with
/// GTK/Pango rather than Comfortaa-only `resvg` gives every non-Latin script
/// native Fontconfig and HarfBuzz fallback while still using Comfortaa for Latin.
pub const MARK_CARD_CSS: &str = "\
.sol-mark-card, window.sol-dark .sol-mark-card {\
  background-color: #fffdf9;\
  border: 1px solid #e7d8c6;\
  border-radius: 12px;\
  padding: 6px 22px 16px 22px;\
  min-width: 194px;\
}\
.sol-mark-card:focus-visible {\
  outline: 2px solid #E8913A;\
  outline-offset: 2px;\
}\
.sol-mark-card-words {\
  font-family: \"Comfortaa\", sans-serif;\
  font-weight: 700;\
  font-size: 18px;\
}\
";

mod mark_card_imp {
    use super::*;

    /// A vertical container that takes keyboard focus itself rather than delegating
    /// to its presentation children. Plain `gtk::Box` passes focus only to children,
    /// so Tab would skip a fallback mark card with non-focusable children.
    #[derive(Default)]
    pub(super) struct MarkCard;

    #[glib::object_subclass]
    impl ObjectSubclass for MarkCard {
        const NAME: &'static str = "SolMarkCard";
        type Type = super::MarkCard;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<gtk::BoxLayout>();
            klass.set_css_name("solmarkcard");
            klass.set_accessible_role(gtk::AccessibleRole::Img);
        }
    }

    impl ObjectImpl for MarkCard {
        fn constructed(&self) {
            self.parent_constructed();
            let card = self.obj();
            card.set_focusable(true);
            if let Some(layout) = card.layout_manager().and_downcast::<gtk::BoxLayout>() {
                layout.set_orientation(gtk::Orientation::Vertical);
                layout.set_spacing(8);
            }
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for MarkCard {
        fn grab_focus(&self) -> bool {
            let card = self.obj();
            if !card.is_focusable() {
                return false;
            }
            let Some(root) = card.root() else {
                return false;
            };
            root.set_focus(Some(&*card));
            true
        }

        fn focus(&self, _direction: gtk::DirectionType) -> bool {
            let card = self.obj();
            if card.is_focus() {
                return false;
            }
            card.grab_focus()
        }
    }
}

glib::wrapper! {
    struct MarkCard(ObjectSubclass<mark_card_imp::MarkCard>)
        @extends gtk::Widget,
        @implements gtk::Buildable, gtk::ConstraintTarget;
}

impl MarkCard {
    fn append(&self, child: &impl IsA<gtk::Widget>) {
        child.set_parent(self);
    }
}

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

fn empty_mark_words(state: EmptyMark) -> (&'static str, &'static str) {
    match state {
        EmptyMark::Unavailable => (
            CopyKey::MarkUnavailableFirst.as_str(),
            CopyKey::MarkUnavailableSecond.as_str(),
        ),
        EmptyMark::Generic => (
            CopyKey::MarkGenericFirst.as_str(),
            CopyKey::MarkGenericSecond.as_str(),
        ),
        EmptyMark::NotPresented => split_middot_pair(CopyKey::MarkNotPresented.as_str()),
    }
}

fn empty_mark_speech(state: EmptyMark) -> &'static str {
    match state {
        EmptyMark::Unavailable => CopyKey::MarkUnavailableSpeech.as_str(),
        EmptyMark::Generic => CopyKey::MarkGenericSpeech.as_str(),
        EmptyMark::NotPresented => CopyKey::UnknownJournalNoIdentity.as_str(),
    }
}

fn empty_mark_words_markup(first: &str, second: &str) -> String {
    format!(
        r##"<span foreground="#1A1A1A">{}</span><span foreground="#6E6453"> · </span><span foreground="#1A1A1A">{}</span>"##,
        gtk::glib::markup_escape_text(first),
        gtk::glib::markup_escape_text(second),
    )
}

/// Draws only the two placeholder chips. Translated words live in a GTK/Pango
/// label so scripts outside bundled Comfortaa use system fonts instead of `.notdef`.
fn empty_mark_chips_svg(state: EmptyMark) -> String {
    let (fill, border1, border2, backing, dash, rotation, glyphs) = match state {
        EmptyMark::Unavailable => (
            "#FEFCF8",
            "#ECE3D0",
            "#ECE3D0",
            "0",
            "none",
            0,
            r##"<text x="37.5" y="47" font-family="Comfortaa" font-size="28" text-anchor="middle" fill="#6E6453">?</text><text x="96.5" y="47" font-family="Comfortaa" font-size="28" text-anchor="middle" fill="#6E6453">?</text>"##,
        ),
        EmptyMark::Generic => ("#FEFCF8", "#B06A1A", "#A57F0E", "6", "5.69 4.27", 45, ""),
        EmptyMark::NotPresented => ("#FEFCF8", "#6E6453", "#6E6453", "6", "5.69 4.27", 45, ""),
    };
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{EMPTY_CHIPS_WIDTH}" height="{EMPTY_CHIPS_HEIGHT}" viewBox="0 0 {EMPTY_CHIPS_WIDTH} {EMPTY_CHIPS_HEIGHT}">
<rect x="13.5" y="14" width="48" height="48" rx="12" fill="{fill}" stroke="{fill}" stroke-width="{backing}"/>
<rect x="13.5" y="14" width="48" height="48" rx="12" fill="none" stroke="{border1}" stroke-width="2" stroke-dasharray="{dash}"/>
<g transform="rotate({rotation},96.5,38)"><rect x="72.5" y="14" width="48" height="48" rx="12" fill="{fill}" stroke="{fill}" stroke-width="{backing}"/><rect x="72.5" y="14" width="48" height="48" rx="12" fill="none" stroke="{border2}" stroke-width="2" stroke-dasharray="{dash}"/></g>
{glyphs}</svg>"##
    )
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
    // GtkBuilder sets the accessible label on GTK 4.6 without needing 4.10 APIs;
    // SolMarkCard takes Tab focus itself instead of delegating to presentation children.
    let name = gtk::glib::markup_escape_text(empty_mark_speech(state));
    let card_ui = format!(
        r#"<interface><object class="SolMarkCard" id="card"><accessibility><property name="label">{name}</property></accessibility></object></interface>"#
    );
    MarkCard::static_type();
    let card: MarkCard = gtk::Builder::from_string(&card_ui)
        .object("card")
        .expect("the card's interface names its one object");
    card.add_css_class("sol-mark-card");
    card.set_halign(gtk::Align::Center);

    let chips_ui = r#"<interface><object class="GtkDrawingArea" id="chips"><property name="accessible-role">presentation</property><property name="focusable">false</property></object></interface>"#;
    let chips: gtk::DrawingArea = gtk::Builder::from_string(chips_ui)
        .object("chips")
        .expect("the chips interface names its one object");
    chips.set_content_width(EMPTY_CHIPS_WIDTH as i32);
    chips.set_content_height(EMPTY_CHIPS_HEIGHT as i32);
    chips.set_halign(gtk::Align::Center);
    let svg = empty_mark_chips_svg(state);
    chips.set_draw_func(move |widget, cr, _width, _height| paint_svg(widget, cr, &svg));

    let (first, second) = empty_mark_words(state);
    let words_ui = r#"<interface><object class="GtkLabel" id="words"><property name="accessible-role">presentation</property><property name="focusable">false</property></object></interface>"#;
    let words: gtk::Label = gtk::Builder::from_string(words_ui)
        .object("words")
        .expect("the words interface names its one object");
    words.set_markup(&empty_mark_words_markup(first, second));
    words.add_css_class("sol-display");
    words.add_css_class("sol-mark-card-words");
    words.set_halign(gtk::Align::Center);

    card.append(&chips);
    card.append(&words);
    card.upcast()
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
    fn empty_mark_chips_draw_visible_ink_and_keep_translated_words_out_of_svg() {
        for state in [
            EmptyMark::Generic,
            EmptyMark::Unavailable,
            EmptyMark::NotPresented,
        ] {
            let svg = empty_mark_chips_svg(state);
            let pixmap = render_mark_card_svg(&svg, 1.0).unwrap();
            let (first, second) = empty_mark_words(state);
            assert!(
                !svg.contains(first) && !svg.contains(second),
                "translated words must render via GTK/Pango, never Comfortaa-only SVG: {svg}"
            );
            if state == EmptyMark::Unavailable {
                assert!(
                    dark_pixels(&pixmap, 22..52, 20..56) > 10,
                    "first unavailable chip must contain its question mark"
                );
                assert!(
                    dark_pixels(&pixmap, 82..112, 20..56) > 10,
                    "second unavailable chip must contain its question mark"
                );
            } else {
                assert!(
                    !svg.contains("<text"),
                    "generic and not-presented chip SVGs must carry no text elements: {svg}"
                );
                let non_paper_pixels = (10..66u32)
                    .flat_map(|y| (10..124u32).map(move |x| (x, y)))
                    .filter(|&(x, y)| {
                        let pixel = pixmap.pixel(x, y).unwrap();
                        pixel.alpha() > 200
                            && (pixel.red() < 220 || pixel.green() < 220 || pixel.blue() < 220)
                    })
                    .count();
                assert!(
                    non_paper_pixels > 50,
                    "dashed chip borders must draw visible ink; got {non_paper_pixels}"
                );
            }
        }
    }

    #[test]
    fn nothing_claimed_keeps_the_slot_and_speaks_its_own_name() {
        let speech = empty_mark_speech(EmptyMark::NotPresented);
        let generic_speech = empty_mark_speech(EmptyMark::Generic);
        assert_eq!(speech, CopyKey::UnknownJournalNoIdentity.as_str());
        assert_ne!(speech, generic_speech);

        // Same chip slot geometry, so the layout doesn't jump, in neutral ink.
        let not_presented =
            render_mark_card_svg(&empty_mark_chips_svg(EmptyMark::NotPresented), 1.0).unwrap();
        let generic = render_mark_card_svg(&empty_mark_chips_svg(EmptyMark::Generic), 1.0).unwrap();
        assert_eq!(not_presented.width(), generic.width());
        assert_eq!(not_presented.height(), generic.height());
        assert_ne!(not_presented.data(), generic.data());
    }

    #[test]
    fn split_middot_pair_and_not_presented_markup_populate_both_word_slots() {
        assert_eq!(split_middot_pair("not · presented"), ("not", "presented"));
        assert_eq!(split_middot_pair("दिखाया · नहीं गया"), ("दिखाया", "नहीं गया"));
        assert_eq!(
            split_middot_pair("အထောက်အထား · မပြထားပါ"),
            ("အထောက်အထား", "မပြထားပါ")
        );

        for state in [
            EmptyMark::Generic,
            EmptyMark::Unavailable,
            EmptyMark::NotPresented,
        ] {
            let (first, second) = empty_mark_words(state);
            assert!(!first.is_empty() && !first.contains('·'));
            assert!(!second.is_empty() && !second.contains('·'));

            let markup = empty_mark_words_markup(first, second);
            let (_, plain, _) = gtk::pango::parse_markup(&markup, '\0')
                .expect("empty mark word markup must be valid Pango markup");
            assert_eq!(plain.as_str(), format!("{first} · {second}"));
        }

        // Synthetic escaping check: `&`, `<`, `>` must stay literal text in Pango markup.
        let escaped_markup = empty_mark_words_markup("a & b", "<c>");
        let (_, escaped_plain, _) = gtk::pango::parse_markup(&escaped_markup, '\0')
            .expect("escaped markup must parse cleanly");
        assert_eq!(escaped_plain.as_str(), "a & b · <c>");

        // Verify every shipped locale's not-presented phrase produces clean Pango markup.
        for loc in solstone_i18n::SUPPORTED_LOCALES {
            let phrase = solstone_i18n::render(loc, "linux.copy.notpresented", &[]);
            let (first, second) = split_middot_pair(&phrase);
            assert!(!first.is_empty() && !first.contains('·'), "locale {loc}");
            assert!(!second.is_empty() && !second.contains('·'), "locale {loc}");
            let markup = empty_mark_words_markup(first, second);
            let (_, plain, _) =
                gtk::pango::parse_markup(&markup, '\0').expect("valid Pango markup");
            assert_eq!(
                plain.as_str(),
                format!("{first} · {second}"),
                "locale {loc}"
            );
        }
    }

    /// Needs a display, so it runs on request under Xvfb:
    /// `cargo test -p solstone-linux-window empty_mark_card_takes_focus_from_tab -- --ignored`.
    #[test]
    #[ignore = "needs a display"]
    fn empty_mark_card_takes_focus_from_tab() {
        gtk::init().expect("a display");
        let settle = || {
            let ctx = glib::MainContext::default();
            while ctx.iteration(false) {}
        };

        let before = gtk::Button::with_label("before");
        let card = create_not_presented_mark_widget();
        let after = gtk::Button::with_label("after");
        assert_eq!(
            card.property::<gtk::AccessibleRole>("accessible-role"),
            gtk::AccessibleRole::Img
        );

        let container = gtk::Box::new(gtk::Orientation::Vertical, 8);
        container.append(&before);
        container.append(&card);
        container.append(&after);

        let window = gtk::Window::new();
        window.set_child(Some(&container));
        window.present();
        settle();

        before.grab_focus();
        settle();
        assert!(before.is_focus());

        window.child_focus(gtk::DirectionType::TabForward);
        assert!(card.is_focus(), "Tab must land on the fallback mark card");

        window.child_focus(gtk::DirectionType::TabForward);
        assert!(after.is_focus(), "next Tab must advance past the mark card");

        window.child_focus(gtk::DirectionType::TabBackward);
        assert!(
            card.is_focus(),
            "Shift+Tab must return to the fallback mark card"
        );

        // Callers like unknown_journal_mark_block may opt out of focus explicitly.
        card.set_focusable(false);
        before.grab_focus();
        settle();
        window.child_focus(gtk::DirectionType::TabForward);
        assert!(
            after.is_focus(),
            "non-focusable fallback mark card must be skipped by Tab"
        );
        window.destroy();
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
