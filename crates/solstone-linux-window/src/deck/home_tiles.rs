// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pinned tile cards on home, and arranging home's cards.
//!
//! The running app reads the journal and hands this window a tiles document
//! over D-Bus. A tile card shows the tile's glyph, title and where it came
//! from, never anything from the journal. Arranging (drag, or `move earlier`
//! and `move later` in each card's menu) exists only while the journal has
//! tiles. With tiles dark home is exactly as it is without them.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk::gdk;
use gtk::glib;
use gtk::prelude::*;
use solstone_i18n::{message, text};
use solstone_linux::shell_model::TileId;
use solstone_linux::tiles::{self, Availability, PinItem, PinOrigin, TilesDocument};

use super::{DeckState, ServiceReading, ServiceSnap, ShelfRow, View};

const GLYPH_ARROW: &str = r#"<path d="M8 16L16 8M9.5 8H16v6.5"/>"#;
const CHIP: i32 = tiles::CHIP_PX as i32;
/// How long the move announcement stays on the moved card for assistive tech.
const ANNOUNCE_FOR: Duration = Duration::from_secs(6);

pub(super) const TILE_CSS: &str = "\
.sol-tile-chip {\
  min-width: 34px;\
  min-height: 34px;\
  border-radius: 9px;\
}\
.sol-tile-chip label {\
  font-family: \"Comfortaa\", sans-serif;\
  font-weight: 700;\
  font-size: 17px;\
}\
.sol-tile-chip.sol-chip-neutral {\
  background-color: #ECE3D0;\
  border: 1px solid #E2D7BF;\
  color: #1A1A1A;\
}\
window.sol-dark .sol-tile-chip.sol-chip-neutral {\
  background-color: #484038;\
  border-color: #514840;\
  color: #FCF3E4;\
}\
.sol-tile-arrow { opacity: 0.7; }\
.sol-tile-soft { color: #5B5246; }\
window.sol-dark .sol-tile-soft { color: #D0C6B8; }\
.sol-tilecard-offline .sol-tile-chip { opacity: 0.55; filter: grayscale(1); }\
.sol-tilecard-offline .sol-tile-arrow { opacity: 0.32; }\
.sol-tile.sol-lifted, window.sol-dark .sol-tile.sol-lifted {\
  border-color: #E8913A;\
  box-shadow: 0 12px 28px rgba(60, 40, 20, 0.28);\
}\
.sol-tile.sol-drop-slot, window.sol-dark .sol-tile.sol-drop-slot {\
  border: 1.5px dashed #E8913A;\
}\
popover.sol-card-menu > contents {\
  padding: 6px 0;\
  border-radius: 13px;\
  background-color: #FFFFFF;\
  color: #1A1A1A;\
}\
window.sol-dark popover.sol-card-menu > contents {\
  background-color: #3A2F26;\
  color: #FCF3E4;\
}\
popover.sol-card-menu button { color: inherit; }\
popover.sol-card-menu button {\
  padding: 9px 16px;\
  border-radius: 0;\
  font-size: 15px;\
}\
";

/// One pinned tile's card on the grid.
pub(super) struct TileCard {
    pub(super) key: String,
    pin: PinItem,
    pub(super) root: gtk::Box,
    name: gtk::Label,
    hint: gtk::Label,
    chip: gtk::Box,
    title: gtk::Label,
    sub: gtk::Label,
    chip_key: Option<String>,
    offline: Option<bool>,
    /// A move announcement is on the card's description for a moment.
    announcing: bool,
}

#[derive(Default)]
pub(super) struct TilesState {
    pub(super) doc: Option<TilesDocument>,
    in_flight: bool,
    fetched_at: Option<Instant>,
    follow_up: bool,
    was_answering: bool,
    was_offline: bool,
    last_mark: Option<String>,
    generation: u64,
    pub(super) fixture_locked: bool,
    /// Decoded icons by content address. `None` marks a failed decode.
    textures: HashMap<String, Option<gdk::Texture>>,
    icons_inflight: BTreeSet<String>,
    pub(super) cards: Vec<TileCard>,
    order_scope: Option<String>,
    saved_order: Vec<String>,
    /// The movable cards on the grid now, in order.
    pub(super) arranged: Vec<String>,
    /// Arranging is wired on these source roots.
    wired_sources: bool,
    color_rules: BTreeSet<String>,
    color_provider: Option<gtk::CssProvider>,
}

impl TilesState {
    /// A frame fixture's tiles: no daemon, no journal, nothing stored.
    pub(super) fn fixture(
        doc: TilesDocument,
        icons: HashMap<String, Vec<u8>>,
        order: Option<Vec<String>>,
    ) -> Self {
        let textures = icons
            .into_iter()
            .map(|(cid, bytes)| (cid, decode_icon(&bytes)))
            .collect();
        Self {
            order_scope: Some(scope_of(Some(&doc))),
            saved_order: order.unwrap_or_default(),
            doc: Some(doc),
            fixture_locked: true,
            textures,
            ..Self::default()
        }
    }
}

/// Whether home has tiles now. False means home is exactly as before tiles.
pub(super) fn live(state: &DeckState) -> bool {
    state
        .tiles
        .borrow()
        .doc
        .as_ref()
        .is_some_and(TilesDocument::live)
}

fn scope_of(doc: Option<&TilesDocument>) -> String {
    doc.and_then(|d| d.scope.clone())
        .unwrap_or_else(|| "unpaired".to_owned())
}

/// The card key for a source card. Import and add more are not movable.
pub(super) fn source_card_key(id: TileId) -> Option<String> {
    let slug = match id {
        TileId::Screen => "screen",
        TileId::Terminal => "terminal",
        TileId::Browsers => "browsers",
        TileId::Obsidian => "obsidian",
        TileId::Screenshots => "screenshots",
        TileId::Folders => "folders",
        TileId::Import => return None,
    };
    Some(tiles::source_key(slug))
}

// ---------------------------------------------------------------------------
// reading the tiles document

/// Decide whether to read the tiles document now: on connect, on reconnect,
/// and every 30 s while home is on screen and the journal is reachable.
pub(super) fn reconcile(state: &Rc<DeckState>, view: &View, snap: &ServiceSnap) {
    let answering = snap.reading == ServiceReading::Answering;
    let mark = snap.mark.as_ref().map(|m| format!("{m:?}"));
    let home_on_screen = state.row.get() == ShelfRow::Home && state.ui.window.is_mapped();
    let fetch = {
        let mut tiles = state.tiles.borrow_mut();
        if tiles.fixture_locked {
            return;
        }
        if answering && mark != tiles.last_mark {
            // A different journal, or none: forget what this window drew.
            let had = tiles.last_mark.is_some() || tiles.doc.is_some();
            tiles.last_mark.clone_from(&mark);
            if had {
                tiles.doc = None;
                tiles.fetched_at = None;
                tiles.generation = tiles.generation.wrapping_add(1);
            }
        }
        let became_answering = answering && !tiles.was_answering;
        let became_online = answering && tiles.was_offline && !view.offline;
        let due = answering
            && !view.offline
            && home_on_screen
            && tiles
                .fetched_at
                .is_none_or(|at| at.elapsed() >= tiles::POLL_INTERVAL);
        tiles.was_answering = answering;
        tiles.was_offline = view.offline;
        became_answering || became_online || due
    };
    if fetch {
        fetch_doc(state, true);
    }
}

/// The window came to the front.
pub(super) fn on_focus(state: &Rc<DeckState>) {
    let stale = state
        .tiles
        .borrow()
        .fetched_at
        .is_none_or(|at| at.elapsed() >= Duration::from_secs(3));
    if stale {
        fetch_doc(state, true);
    }
}

pub(super) fn fetch_doc(state: &Rc<DeckState>, force: bool) {
    let generation = {
        let mut tiles = state.tiles.borrow_mut();
        if tiles.fixture_locked {
            return;
        }
        if tiles.in_flight {
            tiles.follow_up |= force;
            return;
        }
        tiles.in_flight = true;
        tiles.follow_up = false;
        tiles.generation
    };
    let state = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let client = solstone_linux::dbus_client::ControlClient::session()
            .await
            .ok();
        let fetched = match &client {
            Some(client) => client
                .tile_pins()
                .await
                .ok()
                .and_then(|raw| tiles::decode_document(&raw)),
            None => None,
        };
        let follow_up = {
            let mut tiles = state.tiles.borrow_mut();
            tiles.in_flight = false;
            if tiles.generation == generation {
                match fetched {
                    Some(doc) => tiles.doc = Some(doc),
                    // The app didn't answer: keep what is drawn, quieter.
                    None => {
                        if let Some(doc) = tiles.doc.as_mut() {
                            doc.availability = Availability::Unknown;
                        }
                    }
                }
                tiles.fetched_at = Some(Instant::now());
            }
            std::mem::take(&mut tiles.follow_up)
        };
        if let Some(client) = client {
            load_icons(&state, &client).await;
        }
        if state.ui.window.is_mapped() {
            super::refresh(&state);
        }
        if follow_up {
            fetch_doc(&state, true);
        }
    });
}

async fn load_icons(state: &Rc<DeckState>, client: &solstone_linux::dbus_client::ControlClient) {
    let wanted: Vec<String> = {
        let mut tiles = state.tiles.borrow_mut();
        let Some(doc) = tiles.doc.as_ref() else {
            return;
        };
        let wanted: Vec<String> = doc
            .visible_pins()
            .iter()
            .filter_map(|pin| tiles::pick_icon(&pin.icons))
            .map(|icon| icon.cid.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|cid| !tiles.textures.contains_key(cid) && !tiles.icons_inflight.contains(cid))
            .collect();
        tiles.icons_inflight.extend(wanted.iter().cloned());
        wanted
    };
    for cid in wanted {
        let bytes = client.tile_icon(&cid).await.unwrap_or_default();
        let mut tiles = state.tiles.borrow_mut();
        tiles.icons_inflight.remove(&cid);
        // Nothing stored yet: ask again on the next read.
        if !bytes.is_empty() {
            tiles.textures.insert(cid, decode_icon(&bytes));
        }
    }
}

/// Decode icon bytes with the platform's image decoder, after the size and
/// format checks. SVG and anything else never reach a decoder.
fn decode_icon(bytes: &[u8]) -> Option<gdk::Texture> {
    let kind = tiles::acceptable_icon(bytes)?;
    let loader = gtk::gdk_pixbuf::PixbufLoader::with_mime_type(kind.mime()).ok()?;
    let refused = Rc::new(Cell::new(false));
    {
        let refused = Rc::clone(&refused);
        loader.connect_size_prepared(move |_, w, h| {
            let cap = tiles::MAX_ICON_SIDE as i32;
            if w <= 0 || h <= 0 || w > cap || h > cap {
                refused.set(true);
            }
        });
    }
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    if refused.get() {
        return None;
    }
    let pixbuf = loader.pixbuf()?;
    Some(gdk::Texture::for_pixbuf(&pixbuf))
}

// ---------------------------------------------------------------------------
// the cards

fn origin_line(pin: &PinItem) -> String {
    match &pin.origin {
        PinOrigin::Agent { label } => message!("linux.home.tile.origin.agent", "agent" => label),
        PinOrigin::OwnerFile => text!("linux.home.tile.origin.file").to_owned(),
        PinOrigin::AtprotoRecord {
            handle_hint: Some(handle),
        } => message!("linux.home.tile.origin.record", "handle" => handle),
        PinOrigin::AtprotoRecord { handle_hint: None } | PinOrigin::Other => {
            text!("linux.home.tile.origin.record.nohandle").to_owned()
        }
    }
}

fn spoken_label(pin: &PinItem, offline: bool) -> String {
    let second = if offline {
        text!("linux.home.tile.offline").to_owned()
    } else {
        origin_line(pin)
    };
    format!(
        "{}, {}, {}",
        pin.title(),
        text!("linux.home.tile.a11y.kind"),
        second
    )
}

fn new_card(pin: &PinItem) -> TileCard {
    let (root, name, hint) = super::described_box_button(true);
    let name = name.expect("a tile card is labelled");
    root.add_css_class("sol-tile");
    root.add_css_class("sol-tilecard");
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let chip = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    chip.add_css_class("sol-tile-chip");
    chip.set_size_request(CHIP, CHIP);
    chip.set_halign(gtk::Align::Start);
    chip.set_valign(gtk::Align::Start);
    chip.set_overflow(gtk::Overflow::Hidden);
    top.append(&chip);
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    top.append(&spacer);
    let arrow = super::glyph_widget_px(GLYPH_ARROW, 22);
    arrow.add_css_class("sol-tile-arrow");
    arrow.set_valign(gtk::Align::Start);
    top.append(&arrow);
    let title = gtk::Label::new(None);
    title.add_css_class("sol-name");
    title.add_css_class("sol-display");
    title.add_css_class("sol-ink");
    title.set_halign(gtk::Align::Start);
    title.set_xalign(0.0);
    title.set_wrap(true);
    title.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    title.set_lines(2);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let sub = gtk::Label::new(None);
    sub.add_css_class("sol-faint");
    sub.set_halign(gtk::Align::Fill);
    sub.set_xalign(0.0);
    sub.set_single_line_mode(true);
    sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
    root.append(&top);
    root.append(&title);
    root.append(&sub);
    TileCard {
        key: pin.key(),
        pin: pin.clone(),
        root,
        name,
        hint,
        chip,
        title,
        sub,
        chip_key: None,
        offline: None,
        announcing: false,
    }
}

fn paint_card(tiles: &mut TilesState, index: usize, pin: &PinItem, offline: bool) {
    let texture = tiles::pick_icon(&pin.icons)
        .and_then(|icon| tiles.textures.get(&icon.cid).cloned().flatten());
    let letter = tiles::letter_chip(pin);
    let chip_key = match &texture {
        Some(_) => format!(
            "icon:{}",
            tiles::pick_icon(&pin.icons).map_or("", |i| i.cid.as_str())
        ),
        None => format!("letter:{}:{:?}", letter.letter, letter.colors),
    };
    if let Some(((bg_r, bg_g, bg_b), (fg_r, fg_g, fg_b))) =
        letter.colors.filter(|_| texture.is_none())
    {
        ensure_color_rule(tiles, (bg_r, bg_g, bg_b), (fg_r, fg_g, fg_b));
    }
    let card = &mut tiles.cards[index];
    card.pin = pin.clone();
    card.title.set_text(pin.title());
    card.sub.set_text(&if offline {
        text!("linux.home.tile.offline").to_owned()
    } else {
        origin_line(pin)
    });
    // The whole value is spoken even when the drawn line ends in an ellipsis.
    card.name.set_text(&spoken_label(pin, offline));
    if !card.announcing {
        card.hint.set_text(if offline {
            ""
        } else {
            text!("linux.home.tile.a11y.hint")
        });
    }
    if card.offline != Some(offline) {
        if offline {
            card.root.add_css_class("sol-tilecard-offline");
            card.title.remove_css_class("sol-ink");
            card.title.add_css_class("sol-tile-soft");
        } else {
            card.root.remove_css_class("sol-tilecard-offline");
            card.title.remove_css_class("sol-tile-soft");
            card.title.add_css_class("sol-ink");
        }
        card.offline = Some(offline);
    }
    if card.chip_key.as_deref() == Some(chip_key.as_str()) {
        return;
    }
    while let Some(child) = card.chip.first_child() {
        card.chip.remove(&child);
    }
    for class in card.chip.css_classes() {
        if class.starts_with("sol-chip-") {
            card.chip.remove_css_class(&class);
        }
    }
    if let Some(texture) = texture {
        // An image at a fixed pixel size scales the icon into the chip. A
        // picture would ask for the icon's own size.
        let image = gtk::Image::from_paintable(Some(&texture));
        image.set_pixel_size(CHIP);
        card.chip.append(&image);
    } else {
        let label = gtk::Label::new(Some(&letter.letter));
        label.set_hexpand(true);
        label.set_halign(gtk::Align::Center);
        label.set_valign(gtk::Align::Center);
        card.chip.append(&label);
        match letter.colors {
            Some((bg, fg)) => card.chip.add_css_class(&color_class(bg, fg)),
            None => card.chip.add_css_class("sol-chip-neutral"),
        }
    }
    card.chip_key = Some(chip_key);
}

fn color_class((br, bg, bb): (u8, u8, u8), (fr, fg, fb): (u8, u8, u8)) -> String {
    format!("sol-chip-{br:02x}{bg:02x}{bb:02x}-{fr:02x}{fg:02x}{fb:02x}")
}

/// One display-wide rule per color pair a package asks for.
fn ensure_color_rule(tiles: &mut TilesState, ground: (u8, u8, u8), ink: (u8, u8, u8)) {
    let class = color_class(ground, ink);
    if !tiles.color_rules.insert(class) {
        return;
    }
    let css: String = tiles
        .color_rules
        .iter()
        .map(|class| {
            let hex = class.trim_start_matches("sol-chip-");
            let (g, i) = hex.split_once('-').unwrap_or((hex, hex));
            format!(".sol-tile-chip.{class} {{ background-color: #{g}; color: #{i}; }}\n")
        })
        .collect();
    let provider = tiles.color_provider.get_or_insert_with(|| {
        let provider = gtk::CssProvider::new();
        if let Some(display) = gdk::Display::default() {
            gtk::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 2,
            );
        }
        provider
    });
    provider.load_from_data(&css);
}

/// Make sure every pin on home has a painted card, and return the roots in
/// the journal's order.
pub(super) fn sync_cards(state: &Rc<DeckState>, offline: bool) -> Vec<(String, gtk::Box)> {
    let (pins, unreachable): (Vec<PinItem>, bool) = {
        let tiles = state.tiles.borrow();
        match tiles.doc.as_ref() {
            Some(doc) => (
                doc.visible_pins().to_vec(),
                doc.availability.is_unreachable(),
            ),
            None => (Vec::new(), false),
        }
    };
    let offline = offline || unreachable;
    let mut fresh = Vec::new();
    {
        let mut tiles = state.tiles.borrow_mut();
        tiles
            .cards
            .retain(|card| pins.iter().any(|p| p.key() == card.key));
        for pin in &pins {
            let index = match tiles.cards.iter().position(|c| c.key == pin.key()) {
                Some(index) => index,
                None => {
                    tiles.cards.push(new_card(pin));
                    fresh.push(pin.key());
                    tiles.cards.len() - 1
                }
            };
            paint_card(&mut tiles, index, pin, offline);
        }
    }
    for key in fresh {
        wire_tile_card(state, &key);
    }
    let tiles = state.tiles.borrow();
    pins.iter()
        .filter_map(|pin| {
            tiles
                .cards
                .iter()
                .find(|c| c.key == pin.key())
                .map(|c| (c.key.clone(), c.root.clone()))
        })
        .collect()
}

/// The movable cards on home in this device's order.
pub(super) fn arrange(state: &DeckState, sources: &[String], pins: &[String]) -> Vec<String> {
    let mut tiles = state.tiles.borrow_mut();
    let arranged = if tiles.doc.as_ref().is_some_and(TilesDocument::live) {
        let scope = scope_of(tiles.doc.as_ref());
        if tiles.order_scope.as_deref() != Some(scope.as_str()) && !tiles.fixture_locked {
            tiles.saved_order = tiles::load_home_order(&super::state_dir(), &scope);
            tiles.order_scope = Some(scope);
        }
        tiles::arrange(sources, pins, &tiles.saved_order)
    } else {
        // Tiles dark: nothing stored is drawn, sources keep today's order.
        sources.to_vec()
    };
    tiles.arranged.clone_from(&arranged);
    arranged
}

// ---------------------------------------------------------------------------
// tapping, the menu and arranging

fn open_pin(pin: &PinItem) {
    let (tile_id, manifest_cid, title) = (
        pin.tile_id.clone(),
        pin.manifest_cid.clone(),
        pin.title().to_owned(),
    );
    glib::MainContext::default().spawn_local(async move {
        if let Ok(client) = solstone_linux::dbus_client::ControlClient::session().await {
            // The tile view shows every outcome itself. The card ignores it.
            let _ = client.open_web_tile(&tile_id, &manifest_cid, &title).await;
        }
    });
}

fn pin_for(state: &DeckState, key: &str) -> Option<PinItem> {
    state
        .tiles
        .borrow()
        .cards
        .iter()
        .find(|c| c.key == key)
        .map(|c| c.pin.clone())
}

fn root_for(state: &DeckState, key: &str) -> Option<gtk::Widget> {
    if let Some(card) = state.tiles.borrow().cards.iter().find(|c| c.key == key) {
        return Some(card.root.clone().upcast());
    }
    state
        .ui
        .tiles
        .iter()
        .find(|t| source_card_key(t.id).as_deref() == Some(key))
        .map(|t| t.root.clone().upcast())
}

fn wire_tile_card(state: &Rc<DeckState>, key: &str) {
    let Some(root) = root_for(state, key) else {
        return;
    };
    let click = gtk::GestureClick::new();
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        click.connect_released(move |gesture, _, _, _| {
            gesture.set_state(gtk::EventSequenceState::Claimed);
            if let Some(pin) = pin_for(&state, &key) {
                open_pin(&pin);
            }
        });
    }
    root.add_controller(click);
    let keys = gtk::EventControllerKey::new();
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        keys.connect_key_pressed(move |_, keyval, _, _| {
            if matches!(
                keyval,
                gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space | gdk::Key::KP_Space
            ) {
                if let Some(pin) = pin_for(&state, &key) {
                    open_pin(&pin);
                }
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    root.add_controller(keys);
    wire_arranging(state, &root, key);
}

/// Source cards get the same moves. Their tap and switch are unchanged.
pub(super) fn wire_source_cards(state: &Rc<DeckState>) {
    if std::mem::replace(&mut state.tiles.borrow_mut().wired_sources, true) {
        return;
    }
    for tile in &state.ui.tiles {
        if let Some(key) = source_card_key(tile.id) {
            wire_arranging(state, tile.root.upcast_ref(), &key);
        }
    }
}

fn wire_arranging(state: &Rc<DeckState>, root: &gtk::Widget, key: &str) {
    let menu_click = gtk::GestureClick::new();
    menu_click.set_button(gdk::BUTTON_SECONDARY);
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        menu_click.connect_pressed(move |gesture, _, x, y| {
            if !live(&state) {
                return;
            }
            gesture.set_state(gtk::EventSequenceState::Claimed);
            show_menu(&state, &key, Some((x, y)));
        });
    }
    root.add_controller(menu_click);
    let menu_keys = gtk::EventControllerKey::new();
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        menu_keys.connect_key_pressed(move |_, keyval, _, modifiers| {
            let menu_key = keyval == gdk::Key::Menu
                || (keyval == gdk::Key::F10 && modifiers.contains(gdk::ModifierType::SHIFT_MASK));
            if !menu_key || !live(&state) {
                return glib::Propagation::Proceed;
            }
            show_menu(&state, &key, None);
            glib::Propagation::Stop
        });
    }
    root.add_controller(menu_keys);

    let drag = gtk::DragSource::new();
    drag.set_actions(gdk::DragAction::MOVE);
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        drag.connect_prepare(move |_, _, _| {
            live(&state).then(|| gdk::ContentProvider::for_value(&key.to_value()))
        });
    }
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        drag.connect_drag_begin(move |source, _| {
            if let Some(root) = root_for(&state, &key) {
                let paintable = gtk::WidgetPaintable::new(Some(&root));
                source.set_icon(Some(&paintable), 24, 24);
                root.add_css_class("sol-lifted");
            }
        });
    }
    {
        let state = Rc::clone(state);
        let key = key.to_owned();
        drag.connect_drag_end(move |_, _, _| {
            if let Some(root) = root_for(&state, &key) {
                root.remove_css_class("sol-lifted");
            }
        });
    }
    root.add_controller(drag);

    let drop = gtk::DropTarget::new(glib::Type::STRING, gdk::DragAction::MOVE);
    // While tiles are dark the card takes no drop at all, from this app or
    // another one, so a dark home stays exactly as it is.
    {
        let state = Rc::clone(state);
        drop.connect_accept(move |_, _| live(&state));
    }
    {
        let state = Rc::clone(state);
        let root = root.clone();
        drop.connect_enter(move |_, _, _| {
            if !live(&state) {
                return gdk::DragAction::empty();
            }
            root.add_css_class("sol-drop-slot");
            gdk::DragAction::MOVE
        });
    }
    {
        let root = root.clone();
        drop.connect_leave(move |_| root.remove_css_class("sol-drop-slot"));
    }
    {
        let state = Rc::clone(state);
        let onto = key.to_owned();
        let root = root.clone();
        drop.connect_drop(move |_, value, _, _| {
            root.remove_css_class("sol-drop-slot");
            if !live(&state) {
                return false;
            }
            let Ok(dragged) = value.get::<String>() else {
                return false;
            };
            let next = {
                let tiles = state.tiles.borrow();
                tiles::drop_card(&tiles.arranged, &dragged, &onto)
            };
            match next {
                Some((order, position)) => {
                    commit_order(&state, order, &dragged, position);
                    true
                }
                None => false,
            }
        });
    }
    root.add_controller(drop);
}

fn show_menu(state: &Rc<DeckState>, key: &str, at: Option<(f64, f64)>) {
    let Some(anchor) = root_for(state, key) else {
        return;
    };
    let (first, last) = {
        let tiles = state.tiles.borrow();
        let index = tiles.arranged.iter().position(|k| k == key);
        (
            index == Some(0),
            index.is_none_or(|i| i + 1 == tiles.arranged.len()),
        )
    };
    let is_tile = key.starts_with("tile:");
    let popover = gtk::Popover::new();
    popover.add_css_class("sol-card-menu");
    popover.set_has_arrow(false);
    popover.set_position(gtk::PositionType::Bottom);
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let item = |label: &str| {
        let button = gtk::Button::with_label(label);
        button.add_css_class("flat");
        if let Some(child) = button.child().and_downcast::<gtk::Label>() {
            child.set_xalign(0.0);
        }
        column.append(&button);
        button
    };
    let earlier = item(text!("linux.home.tile.menu.earlier"));
    earlier.set_sensitive(!first);
    let later = item(text!("linux.home.tile.menu.later"));
    later.set_sensitive(!last);
    let unpin = is_tile.then(|| item(text!("linux.home.tile.menu.unpin")));
    popover.set_child(Some(&column));
    popover.set_parent(&anchor);
    if let Some((x, y)) = at {
        popover.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    }
    popover.connect_closed(|popover| {
        let popover = popover.clone();
        glib::idle_add_local_once(move || popover.unparent());
    });
    for (button, step) in [(&earlier, -1isize), (&later, 1)] {
        let state = Rc::clone(state);
        let key = key.to_owned();
        let popover = popover.clone();
        button.connect_clicked(move |_| {
            popover.popdown();
            let next = {
                let tiles = state.tiles.borrow();
                tiles::move_card(&tiles.arranged, &key, step)
            };
            if let Some((order, position)) = next {
                commit_order(&state, order, &key, position);
            }
        });
    }
    if let Some(unpin) = unpin {
        let state = Rc::clone(state);
        let key = key.to_owned();
        let popover = popover.clone();
        unpin.connect_clicked(move |_| {
            popover.popdown();
            if let Some(pin) = pin_for(&state, &key) {
                unpin_pin(&state, pin.tile_id);
            }
        });
    }
    popover.popup();
    earlier.grab_focus();
    if !earlier.is_sensitive() {
        later.grab_focus();
    }
}

fn commit_order(state: &Rc<DeckState>, order: Vec<String>, moved: &str, position: usize) {
    let count = order.len();
    {
        let mut tiles = state.tiles.borrow_mut();
        if !tiles.fixture_locked {
            let scope = scope_of(tiles.doc.as_ref());
            // A failed save only means the order isn't kept after a restart.
            let _ = tiles::save_home_order(&super::state_dir(), &scope, &order);
        }
        tiles.saved_order = order;
    }
    state.runtime.borrow_mut().placed_key = None;
    super::apply_layout(state);
    announce_move(state, moved, position, count);
}

/// GTK 4.6 has no announcement call, so the moved card takes focus and
/// carries the announcement as its description for a moment.
fn announce_move(state: &Rc<DeckState>, key: &str, position: usize, count: usize) {
    let words = message!(
        "linux.home.tile.a11y.moved",
        "position" => position,
        "count" => count
    );
    let Some((root, hint)) = describe(state, key, true) else {
        return;
    };
    hint.set_text(&words);
    root.grab_focus();
    let state = Rc::clone(state);
    let key = key.to_owned();
    glib::timeout_add_local_once(ANNOUNCE_FOR, move || {
        if describe(&state, &key, false).is_some() {
            super::refresh(&state);
        }
    });
}

/// A card's root and description label, marking whether a move
/// announcement is on it. Ending one restores the card's own description.
fn describe(state: &DeckState, key: &str, announcing: bool) -> Option<(gtk::Widget, gtk::Label)> {
    {
        let mut tiles = state.tiles.borrow_mut();
        if let Some(card) = tiles.cards.iter_mut().find(|c| c.key == key) {
            card.announcing = announcing;
            if !announcing {
                let offline = card.offline.unwrap_or(false);
                card.hint.set_text(if offline {
                    ""
                } else {
                    text!("linux.home.tile.a11y.hint")
                });
            }
            return Some((card.root.clone().upcast(), card.hint.clone()));
        }
    }
    let tile = state
        .ui
        .tiles
        .iter()
        .find(|t| source_card_key(t.id).as_deref() == Some(key))?;
    if !announcing {
        tile.hint.set_text("");
    }
    Some((tile.root.clone().upcast(), tile.hint.clone()))
}

fn unpin_pin(state: &Rc<DeckState>, tile_id: String) {
    if state.tiles.borrow().fixture_locked {
        return;
    }
    let state = Rc::clone(state);
    glib::MainContext::default().spawn_local(async move {
        let done = match solstone_linux::dbus_client::ControlClient::session().await {
            Ok(client) => client
                .unpin_tile(&tile_id)
                .await
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .is_some_and(|reply| reply["result"] == "done"),
            Err(_) => false,
        };
        if done {
            // It leaves at once. The next read confirms it.
            if let Some(doc) = state.tiles.borrow_mut().doc.as_mut() {
                doc.pins.retain(|p| p.tile_id != tile_id);
            }
            super::refresh(&state);
        }
        fetch_doc(&state, true);
    });
}

/// Frame captures can open a card's menu or draw a drag in progress.
pub(super) fn apply_frame_hooks(state: &Rc<DeckState>) {
    let (menu, lifted, slot) = {
        let rt = state.runtime.borrow();
        let Some(fx) = rt.deck_fixture.as_ref() else {
            return;
        };
        (
            fx.card_menu.clone(),
            fx.lifted.clone(),
            fx.drop_slot.clone(),
        )
    };
    if let Some(root) = lifted.and_then(|key| root_for(state, &key)) {
        root.add_css_class("sol-lifted");
    }
    if let Some(root) = slot.and_then(|key| root_for(state, &key)) {
        root.add_css_class("sol-drop-slot");
    }
    if let Some(key) = menu {
        let state = Rc::clone(state);
        glib::timeout_add_local_once(Duration::from_millis(400), move || {
            if live(&state) {
                show_menu(&state, &key, None);
            }
        });
    }
}
