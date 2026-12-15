// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Pinned tiles on home: what the journal's status says about tiles, the
//! pinned list the window draws as cards, the icons for those cards, and the
//! owner's per-device order of home cards.
//!
//! The service reads the journal and keeps the last pinned list and its icon
//! bytes for this pairing, so a relaunch while the journal can't be reached
//! still shows the cards. They are package metadata (ids, names, colors,
//! origin, icon content addresses), never journal content. Both are cleared on
//! unpair, on a new pairing, and on the first status that reports tiles off.
//! The window reads them over D-Bus and never talks to the journal itself.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde::{Deserialize, Deserializer, Serialize};

use crate::private_link::LinkOutcome;
use crate::upload::UploadClient;

/// The capability token a journal advertises when tiles are on.
pub const CAPABILITY: &str = "tiles";
/// The status field carrying the pinned list's revision.
pub const REVISION_FIELD: &str = "tiles_pins_rev";
/// The status field the tile view uses to close an open tile.
pub const LOCK_REVISION_FIELD: &str = "dashboard_lock_revision";
/// Version of the document the service hands the window.
pub const DOCUMENT_VERSION: u32 = 1;
/// The window polls this often while home is on screen or a tile is open.
pub const POLL_INTERVAL: Duration = Duration::from_secs(30);
/// A status answer this fresh is reused instead of asking again.
pub const STATUS_REUSE: Duration = Duration::from_secs(5);
/// The largest icon the card draws, in bytes.
pub const MAX_ICON_BYTES: usize = 256 * 1024;
/// The largest icon the card draws, in pixels along either side.
pub const MAX_ICON_SIDE: u32 = 1024;
/// The chip's side in logical pixels.
pub const CHIP_PX: u32 = 34;
/// The most pins the service keeps, matching the journal's library bound.
const MAX_PINS: usize = 128;
const ICON_RETRY: Duration = Duration::from_secs(600);

const DIR: &str = "tiles";
const PINS_FILE: &str = "pins.json";
const ICONS_DIR: &str = "icons";
/// Tile assets the tile view keeps, by content address.
const BLOBS_DIR: &str = "blobs";
const ORDER_FILE: &str = "home-order.json";
/// Backup tools that follow the cache-directory convention skip this folder.
const CACHEDIR_TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n\
# This folder holds pinned tile names and icons for the solstone app's home page.\n\
# The app fetches them again from your journal, so backups can skip it.\n";

// ---------------------------------------------------------------------------
// status

/// Whether tiles are on, as one value the window and the tile view share.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Availability {
    /// No `tiles` capability, or no revision field: tiles are dark.
    Off,
    /// The revision is `null`: the journal can't read its registry now.
    Unreadable,
    /// Tiles are on and the pinned list has this revision.
    On { rev: String },
    /// The journal can't be reached.
    Unknown,
    /// The journal refused the tiles routes for this device. Not an unpair.
    Unavailable,
}

impl Availability {
    /// Whether the cards should read as not connected.
    #[must_use]
    pub fn is_unreachable(&self) -> bool {
        matches!(self, Self::Unknown)
    }
}

/// `dashboard_lock_revision`, passed through exactly as status sends it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum LockRevision {
    #[default]
    Absent,
    Null,
    Value(serde_json::Value),
}

/// What a tile open reads: status, plus whether a pinned list is kept here
/// for this pairing (tiles read on for it at least once).
#[derive(Clone, Debug, PartialEq)]
pub struct OpenReading {
    pub availability: Availability,
    pub lock_revision: LockRevision,
    pub stored_list: bool,
}

/// What one status response says about tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusReading {
    pub availability: Availability,
    pub lock_revision: LockRevision,
    /// True only when the response was a JSON object advertising `"tiles"` in `capabilities`.
    /// Malformed non-object responses keep this false so a dark journal stays dark.
    pub tiles_advertised: bool,
}

/// Decode a status body, keeping an absent revision and a `null` one apart.
#[must_use]
pub fn decode_status(status: &serde_json::Value) -> StatusReading {
    let lock_revision = match status.get(LOCK_REVISION_FIELD) {
        None => LockRevision::Absent,
        Some(serde_json::Value::Null) => LockRevision::Null,
        Some(value) => LockRevision::Value(value.clone()),
    };
    let advertised = status.is_object()
        && crate::private_link::capabilities_from_status(status)
            .iter()
            .any(|c| c == CAPABILITY);
    // A malformed reply carries no authority to open a tile or erase the
    // last good list. An older journal can send a valid object without tiles.
    let availability = if !status.is_object() {
        Availability::Unreadable
    } else if !advertised {
        Availability::Off
    } else {
        match status.get(REVISION_FIELD) {
            None => Availability::Off,
            Some(serde_json::Value::String(rev)) if valid_rev(rev) => {
                Availability::On { rev: rev.clone() }
            }
            // `null`, or anything a journal shouldn't send: keep the local list.
            Some(_) => Availability::Unreadable,
        }
    };
    StatusReading {
        availability,
        lock_revision,
        tiles_advertised: advertised,
    }
}

fn valid_rev(rev: &str) -> bool {
    !rev.is_empty() && rev.len() <= 128 && rev.bytes().all(|b| b.is_ascii_alphanumeric())
}

// ---------------------------------------------------------------------------
// pins

/// One pinned tile, as the card needs it. Unknown fields are ignored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinItem {
    pub tile_id: String,
    pub manifest_cid: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub icons: Vec<PinIcon>,
    pub origin: PinOrigin,
    #[serde(default)]
    pub pinned_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinIcon {
    pub cid: String,
    pub content_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sizes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
}

/// Where a pinned tile came from. The card's sub-line says it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PinOrigin {
    Agent {
        label: String,
    },
    OwnerFile,
    AtprotoRecord {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        handle_hint: Option<String>,
    },
    #[serde(other)]
    Other,
}

impl PinItem {
    /// The title the card shows: `short_name`, else `name`.
    #[must_use]
    pub fn title(&self) -> &str {
        self.short_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| self.name.trim())
    }

    /// The card key for this pin.
    #[must_use]
    pub fn key(&self) -> String {
        tile_key(&self.tile_id)
    }
}

#[derive(Deserialize)]
struct PinsSnapshot {
    pins_rev: String,
    #[serde(default)]
    items: Vec<serde_json::Value>,
}

/// Parse a `GET /app/tiles/api/pins` body. Items that don't decode or fail
/// validation are dropped, so one bad package never hides the rest.
#[must_use]
pub fn parse_pins(body: &[u8]) -> Option<(String, Vec<PinItem>)> {
    let snapshot: PinsSnapshot = serde_json::from_slice(body).ok()?;
    if !valid_rev(&snapshot.pins_rev) {
        return None;
    }
    let mut seen = BTreeSet::new();
    let items = snapshot
        .items
        .into_iter()
        .filter_map(|v| serde_json::from_value::<PinItem>(v).ok())
        .filter_map(sanitize_pin)
        .filter(|p| seen.insert(p.tile_id.clone()))
        .take(MAX_PINS)
        .collect();
    Some((snapshot.pins_rev, items))
}

fn sanitize_pin(mut pin: PinItem) -> Option<PinItem> {
    if !valid_tile_id(&pin.tile_id) || !valid_cid(&pin.manifest_cid) {
        return None;
    }
    pin.name = clean_text(&pin.name, 256);
    pin.short_name = pin
        .short_name
        .map(|s| clean_text(&s, 128))
        .filter(|s| !s.is_empty());
    if pin.name.is_empty() && pin.short_name.is_none() {
        return None;
    }
    pin.theme_color = pin.theme_color.filter(|c| parse_hex_color(c).is_some());
    pin.background_color = pin
        .background_color
        .filter(|c| parse_hex_color(c).is_some());
    pin.icons.retain(|icon| valid_cid(&icon.cid));
    pin.icons.truncate(16);
    pin.origin = match pin.origin {
        PinOrigin::Agent { label } => {
            let label = clean_text(&label, 128);
            if label.is_empty() {
                PinOrigin::Other
            } else {
                PinOrigin::Agent { label }
            }
        }
        PinOrigin::AtprotoRecord { handle_hint } => PinOrigin::AtprotoRecord {
            handle_hint: handle_hint
                .map(|h| clean_text(h.trim_start_matches('@'), 253))
                .filter(|h| !h.is_empty() && !h.contains(char::is_whitespace)),
        },
        other => other,
    };
    Some(pin)
}

fn clean_text(raw: &str, max_chars: usize) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .take(max_chars)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `tl_` and 24 lowercase hex digits.
#[must_use]
pub fn valid_tile_id(id: &str) -> bool {
    id.len() == 27
        && id.starts_with("tl_")
        && id[3..]
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A base32 CIDv1 string, safe to put in a path segment.
#[must_use]
pub fn valid_cid(cid: &str) -> bool {
    (8..=128).contains(&cid.len())
        && cid.starts_with('b')
        && cid
            .bytes()
            .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
}

/// The SHA-256 digest a raw-codec CIDv1 commits to, if it is one.
#[must_use]
pub fn raw_cid_digest(cid: &str) -> Option<[u8; 32]> {
    let bytes = base32_lower_decode(cid.strip_prefix('b')?)?;
    // version 1, raw codec 0x55, sha2-256 0x12, 32-byte length 0x20
    let rest = bytes.strip_prefix(&[0x01, 0x55, 0x12, 0x20])?;
    rest.try_into().ok()
}

/// A 36-byte CIDv1 (sha2-256), as 72 lowercase hex digits: the form the tile
/// window's channel carries.
#[must_use]
pub(crate) fn cid_bytes_hex(cid: &str) -> Option<String> {
    if !valid_cid(cid) {
        return None;
    }
    let bytes = base32_lower_decode(cid.strip_prefix('b')?)?;
    if bytes.len() != 36 || bytes[0] != 0x01 || bytes[2] != 0x12 || bytes[3] != 0x20 {
        return None;
    }
    Some(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn base32_lower_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer = 0u64;
    let mut bits = 0u32;
    for b in text.bytes() {
        let value = match b {
            b'a'..=b'z' => b - b'a',
            b'2'..=b'7' => b - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | u64::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

// ---------------------------------------------------------------------------
// the chip

/// The raster formats the card draws. Everything else gets a letter chip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    Png,
    Jpeg,
    Webp,
}

impl IconKind {
    #[must_use]
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Webp => "image/webp",
        }
    }

    fn from_content_type(content_type: &str) -> Option<Self> {
        let base = content_type
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        match base.as_str() {
            "image/png" => Some(Self::Png),
            "image/jpeg" | "image/jpg" => Some(Self::Jpeg),
            "image/webp" => Some(Self::Webp),
            _ => None,
        }
    }
}

/// Pick the icon the card fetches: PNG, JPEG or WebP, purpose absent or
/// `any`, preferring the smallest at least twice the chip's side.
#[must_use]
pub fn pick_icon(icons: &[PinIcon]) -> Option<&PinIcon> {
    let want = CHIP_PX * 2;
    let candidates: Vec<(&PinIcon, Option<u32>)> = icons
        .iter()
        .filter(|icon| IconKind::from_content_type(&icon.content_type).is_some())
        .filter(|icon| {
            icon.purpose.as_deref().is_none_or(|p| {
                let p = p.trim();
                p.is_empty() || p.split_ascii_whitespace().any(|t| t == "any")
            })
        })
        .map(|icon| (icon, icon.sizes.as_deref().and_then(largest_declared_side)))
        .collect();
    let big_enough = candidates
        .iter()
        .filter(|(_, side)| side.is_some_and(|s| s >= want))
        .min_by_key(|(_, side)| *side);
    if let Some((icon, _)) = big_enough {
        return Some(*icon);
    }
    let undeclared = candidates.iter().find(|(_, side)| side.is_none());
    if let Some((icon, _)) = undeclared {
        return Some(*icon);
    }
    candidates
        .iter()
        .max_by_key(|(_, side)| *side)
        .map(|(icon, _)| *icon)
}

fn largest_declared_side(sizes: &str) -> Option<u32> {
    sizes
        .split_ascii_whitespace()
        .filter_map(|token| {
            let (w, h) = token
                .to_ascii_lowercase()
                .split_once('x')
                .map(|(w, h)| (w.parse::<u32>().ok(), h.parse::<u32>().ok()))?;
            Some(w?.min(h?))
        })
        .max()
}

/// The format and pixel size an icon declares in its own header, read
/// without decoding it, so an oversized image is refused before any decoder
/// sees it.
#[must_use]
pub fn sniff_icon(bytes: &[u8]) -> Option<(IconKind, u32, u32)> {
    if let Some(rest) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") {
        if rest.len() < 16 || &rest[4..8] != b"IHDR" {
            return None;
        }
        let w = u32::from_be_bytes(rest[8..12].try_into().ok()?);
        let h = u32::from_be_bytes(rest[12..16].try_into().ok()?);
        return Some((IconKind::Png, w, h));
    }
    if bytes.starts_with(&[0xFF, 0xD8]) {
        let (w, h) = jpeg_size(bytes)?;
        return Some((IconKind::Jpeg, w, h));
    }
    if bytes.len() >= 30 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        let chunk = &bytes[12..16];
        let data = &bytes[20..];
        let (w, h) = match chunk {
            b"VP8X" if data.len() >= 10 => {
                let w = 1 + u32::from_le_bytes([data[4], data[5], data[6], 0]);
                let h = 1 + u32::from_le_bytes([data[7], data[8], data[9], 0]);
                (w, h)
            }
            b"VP8 " if data.len() >= 10 && data[3..6] == [0x9d, 0x01, 0x2a] => {
                let w = u32::from(u16::from_le_bytes([data[6], data[7]]) & 0x3fff);
                let h = u32::from(u16::from_le_bytes([data[8], data[9]]) & 0x3fff);
                (w, h)
            }
            b"VP8L" if data.len() >= 5 && data[0] == 0x2f => {
                let bits = u32::from_le_bytes([data[1], data[2], data[3], data[4]]);
                (1 + (bits & 0x3fff), 1 + ((bits >> 14) & 0x3fff))
            }
            _ => return None,
        };
        return Some((IconKind::Webp, w, h));
    }
    None
}

fn jpeg_size(bytes: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 4 <= bytes.len() {
        if bytes[i] != 0xFF {
            return None;
        }
        let marker = bytes[i + 1];
        if marker == 0xFF {
            i += 1;
            continue;
        }
        if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            i += 2;
            continue;
        }
        let len = usize::from(u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]));
        if len < 2 {
            return None;
        }
        let is_sof = matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC);
        if is_sof {
            if i + 9 > bytes.len() {
                return None;
            }
            let h = u32::from(u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]));
            let w = u32::from(u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]));
            return Some((w, h));
        }
        i += 2 + len;
    }
    None
}

/// Whether icon bytes are something the card may hand the platform decoder.
#[must_use]
pub fn acceptable_icon(bytes: &[u8]) -> Option<IconKind> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return None;
    }
    let (kind, w, h) = sniff_icon(bytes)?;
    (w > 0 && h > 0 && w <= MAX_ICON_SIDE && h <= MAX_ICON_SIDE).then_some(kind)
}

/// An sRGB color from `#RGB` or `#RRGGBB`.
#[must_use]
pub fn parse_hex_color(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.trim().strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let digit = |i: usize, len: usize| u8::from_str_radix(&hex[i..i + len], 16).ok();
    match hex.len() {
        3 => Some((digit(0, 1)? * 17, digit(1, 1)? * 17, digit(2, 1)? * 17)),
        6 => Some((digit(0, 2)?, digit(2, 2)?, digit(4, 2)?)),
        _ => None,
    }
}

fn relative_luminance((r, g, b): (u8, u8, u8)) -> f64 {
    let channel = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// The WCAG contrast ratio between two colors.
#[must_use]
pub fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
    let (la, lb) = (relative_luminance(a), relative_luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// A letter chip: the first letter of the title, on the package's colors
/// when they reach 4.5:1, else on the neutral ground (`colors` is `None`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LetterChip {
    pub letter: String,
    /// `(ground, ink)` from `background_color` and `theme_color`.
    pub colors: Option<(Rgb, Rgb)>,
}

/// An sRGB color.
pub type Rgb = (u8, u8, u8);

#[must_use]
pub fn letter_chip(pin: &PinItem) -> LetterChip {
    let letter = pin
        .title()
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(String::from)
        .unwrap_or_default();
    let ground = pin.background_color.as_deref().and_then(parse_hex_color);
    let ink = pin.theme_color.as_deref().and_then(parse_hex_color);
    let colors = match (ground, ink) {
        (Some(ground), Some(ink)) if contrast_ratio(ground, ink) >= 4.5 => Some((ground, ink)),
        _ => None,
    };
    LetterChip { letter, colors }
}

// ---------------------------------------------------------------------------
// the document the window reads

/// What the service hands the window (D-Bus `TilePins`) and the tile view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TilesDocument {
    pub v: u32,
    pub availability: Availability,
    /// Passed through from status: absent, `null`, or the value as sent.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_value"
    )]
    pub dashboard_lock_revision: Option<serde_json::Value>,
    /// Names this pairing without being its identifier, so the window can
    /// keep a per-pairing order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(default)]
    pub pins: Vec<PinItem>,
}

fn present_value<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<serde_json::Value>, D::Error> {
    serde_json::Value::deserialize(deserializer).map(Some)
}

impl TilesDocument {
    #[must_use]
    pub fn off() -> Self {
        Self {
            v: DOCUMENT_VERSION,
            availability: Availability::Off,
            dashboard_lock_revision: None,
            scope: None,
            pins: Vec::new(),
        }
    }

    /// Whether home has tiles at all: the journal advertised them, or a list
    /// it advertised earlier is kept while it can't be reached. When this is
    /// false home is exactly as it is without tiles: no cards, no arranging.
    #[must_use]
    pub fn live(&self) -> bool {
        match self.availability {
            Availability::On { .. } | Availability::Unreadable | Availability::Unavailable => true,
            Availability::Unknown => !self.pins.is_empty(),
            Availability::Off => false,
        }
    }

    /// The pins home draws now: none at all while tiles are dark.
    #[must_use]
    pub fn visible_pins(&self) -> &[PinItem] {
        if self.live() { &self.pins } else { &[] }
    }

    #[must_use]
    pub fn encoded(&self) -> String {
        serde_json::to_string(self).expect("tiles document serializes")
    }
}

#[must_use]
pub fn decode_document(text: &str) -> Option<TilesDocument> {
    serde_json::from_str::<TilesDocument>(text)
        .ok()
        .filter(|doc| doc.v == DOCUMENT_VERSION)
}

fn lock_value(lock: &LockRevision) -> Option<serde_json::Value> {
    match lock {
        LockRevision::Absent => None,
        LockRevision::Null => Some(serde_json::Value::Null),
        LockRevision::Value(value) => Some(value.clone()),
    }
}

/// A short stable name for a pairing that isn't the pairing identifier.
#[must_use]
pub fn scope_for(pairing_id: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(format!("solstone-home-order\0{pairing_id}").as_bytes());
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// the stored list

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Stored {
    v: u32,
    pairing_id: String,
    pins_rev: String,
    items: Vec<PinItem>,
}

fn dir(state_dir: &Path) -> PathBuf {
    state_dir.join(DIR)
}

fn icon_path(state_dir: &Path, cid: &str) -> Option<PathBuf> {
    valid_cid(cid).then(|| dir(state_dir).join(ICONS_DIR).join(cid))
}

/// Where the tile view keeps assets. Cleared with the list.
pub(crate) fn blobs_dir(state_dir: &Path) -> PathBuf {
    dir(state_dir).join(BLOBS_DIR)
}

pub(crate) fn ensure_blobs_dir(state_dir: &Path) -> bool {
    ensure_store(state_dir) && ensure_dir(&blobs_dir(state_dir))
}

/// Remove the stored pinned list, icons and tile assets. The home order is
/// kept: it is scoped to the pairing, and a new pairing reads none of it.
pub(crate) fn forget(state_dir: &Path) {
    let root = dir(state_dir);
    for path in [
        root.join(PINS_FILE),
        root.join(ICONS_DIR),
        root.join(BLOBS_DIR),
    ] {
        let removed = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        if let Err(e) = removed
            && e.kind() != std::io::ErrorKind::NotFound
        {
            tracing::warn!(%e, "could not clear pinned tiles");
        }
    }
}

fn ensure_dir(path: &Path) -> bool {
    crate::private_file::ensure_private_directory(path).is_ok()
}

fn ensure_store(state_dir: &Path) -> bool {
    let root = dir(state_dir);
    if !ensure_dir(state_dir) || !ensure_dir(&root) {
        return false;
    }
    let tag = root.join("CACHEDIR.TAG");
    if !tag.exists() {
        let _ = crate::private_file::atomic_write_bytes(&tag, CACHEDIR_TAG.as_bytes());
    }
    true
}

fn load_stored(state_dir: &Path, pairing_id: &str) -> Option<Stored> {
    let file = crate::private_file::open_regular_readonly(&dir(state_dir).join(PINS_FILE)).ok()?;
    let stored: Stored = serde_json::from_reader(file).ok()?;
    if stored.v != DOCUMENT_VERSION {
        return None;
    }
    if stored.pairing_id != pairing_id {
        forget(state_dir);
        return None;
    }
    Some(stored)
}

fn save_stored(state_dir: &Path, stored: &Stored) -> bool {
    if !ensure_store(state_dir) {
        return false;
    }
    let bytes = serde_json::to_vec(stored).expect("stored pins serialize");
    crate::private_file::atomic_write_bytes(&dir(state_dir).join(PINS_FILE), &bytes).is_ok()
}

/// The stored bytes for one icon, if it passed the checks when it arrived.
#[must_use]
pub fn stored_icon(state_dir: &Path, cid: &str) -> Option<Vec<u8>> {
    use std::io::Read;
    let path = icon_path(state_dir, cid)?;
    let file = crate::private_file::open_regular_readonly(&path).ok()?;
    let mut bytes = Vec::new();
    file.take(MAX_ICON_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    acceptable_icon(&bytes)?;
    Some(bytes)
}

fn save_icon(state_dir: &Path, cid: &str, bytes: &[u8]) -> bool {
    let Some(path) = icon_path(state_dir, cid) else {
        return false;
    };
    if !ensure_store(state_dir) || !ensure_dir(&dir(state_dir).join(ICONS_DIR)) {
        return false;
    }
    crate::private_file::atomic_write_bytes(&path, bytes).is_ok()
}

fn prune_icons(state_dir: &Path, keep: &BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir(state_dir).join(ICONS_DIR)) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !keep.contains(name.as_ref()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

// ---------------------------------------------------------------------------
// the home order

/// The card key for a source card.
#[must_use]
pub fn source_key(slug: &str) -> String {
    format!("source:{slug}")
}

/// The card key for a pinned tile.
#[must_use]
pub fn tile_key(tile_id: &str) -> String {
    format!("tile:{tile_id}")
}

/// Arrange home's movable cards.
///
/// `sources` are the source cards on the grid now, in today's order; `pins`
/// are the pinned tiles in the journal's order; `saved` is this device's
/// ranking. Ranked cards sort by it. An unranked source keeps its default
/// place after its nearest default neighbour, an unranked pin goes after
/// every other card, and a ranked key that is no longer on the grid is
/// skipped. `import` and `add more` are not movable and are not here.
#[must_use]
pub fn arrange(sources: &[String], pins: &[String], saved: &[String]) -> Vec<String> {
    let present: BTreeSet<&String> = sources.iter().chain(pins).collect();
    let mut placed: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    for key in saved {
        if present.contains(key) && seen.insert(key.clone()) {
            placed.push(key.clone());
        }
    }
    for (index, key) in sources.iter().enumerate() {
        if seen.contains(key) {
            continue;
        }
        let at = sources[..index]
            .iter()
            .rev()
            .find_map(|prior| placed.iter().position(|p| p == prior))
            .map_or(0, |i| i + 1);
        placed.insert(at, key.clone());
        seen.insert(key.clone());
    }
    for key in pins {
        if seen.insert(key.clone()) {
            placed.push(key.clone());
        }
    }
    placed
}

/// Move one card a step earlier (`-1`) or later (`1`). Returns the new
/// order and the card's new 1-based position, or `None` at an edge.
#[must_use]
pub fn move_card(order: &[String], key: &str, step: isize) -> Option<(Vec<String>, usize)> {
    let from = order.iter().position(|k| k == key)?;
    let to = from.checked_add_signed(step)?;
    if to >= order.len() {
        return None;
    }
    let mut next = order.to_vec();
    let card = next.remove(from);
    next.insert(to, card);
    Some((next, to + 1))
}

/// Put a dragged card where another card is. Returns the new order and the
/// card's 1-based position.
#[must_use]
pub fn drop_card(order: &[String], key: &str, onto: &str) -> Option<(Vec<String>, usize)> {
    let from = order.iter().position(|k| k == key)?;
    let to = order.iter().position(|k| k == onto)?;
    if from == to {
        return None;
    }
    let mut next = order.to_vec();
    let card = next.remove(from);
    next.insert(to, card);
    Some((next, to + 1))
}

#[derive(Serialize, Deserialize)]
struct SavedOrder {
    v: u32,
    scope: String,
    keys: Vec<String>,
}

/// This device's ranking of home cards for this pairing.
#[must_use]
pub fn load_home_order(state_dir: &Path, scope: &str) -> Vec<String> {
    let Ok(file) = crate::private_file::open_regular_readonly(&dir(state_dir).join(ORDER_FILE))
    else {
        return Vec::new();
    };
    match serde_json::from_reader::<_, SavedOrder>(file) {
        Ok(saved) if saved.v == 1 && saved.scope == scope => saved
            .keys
            .into_iter()
            .filter(|k| k.len() <= 64 && (k.starts_with("source:") || k.starts_with("tile:")))
            .take(MAX_PINS + 16)
            .collect(),
        _ => Vec::new(),
    }
}

/// Save this device's ranking of home cards for this pairing.
pub fn save_home_order(state_dir: &Path, scope: &str, keys: &[String]) -> std::io::Result<()> {
    if !ensure_store(state_dir) {
        return Err(std::io::Error::other("could not prepare the tiles folder"));
    }
    let bytes = serde_json::to_vec(&SavedOrder {
        v: 1,
        scope: scope.to_owned(),
        keys: keys.to_vec(),
    })
    .map_err(std::io::Error::other)?;
    crate::private_file::atomic_write_bytes(&dir(state_dir).join(ORDER_FILE), &bytes)
        .map_err(|err| std::io::Error::other(err.to_string()))
}

// ---------------------------------------------------------------------------
// answers from the journal

/// What one `GET /app/tiles/api/pins` answer means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PinsAnswer {
    Replace {
        rev: String,
        items: Vec<PinItem>,
    },
    NotModified,
    /// Tiles off: a dark journal.
    Off,
    /// Refused for this device now. The pairing is untouched.
    Unavailable,
    /// The journal can't read its registry: keep the local list.
    Unreadable,
    /// Not reachable, or an answer we can't use: keep the local list.
    Unknown,
}

pub(crate) fn classify_pins(outcome: &LinkOutcome) -> PinsAnswer {
    match outcome {
        LinkOutcome::Success { status, body } if *status == StatusCode::OK => {
            match parse_pins(body) {
                Some((rev, items)) => PinsAnswer::Replace { rev, items },
                None => PinsAnswer::Unreadable,
            }
        }
        LinkOutcome::Success { status, .. } if *status == StatusCode::NOT_MODIFIED => {
            PinsAnswer::NotModified
        }
        LinkOutcome::Success { status, body } if *status == StatusCode::SERVICE_UNAVAILABLE => {
            if reason_code(body).as_deref() == Some("registry_corrupt") {
                PinsAnswer::Unreadable
            } else {
                PinsAnswer::Unknown
            }
        }
        LinkOutcome::Forbidden => PinsAnswer::Unavailable,
        LinkOutcome::LocalRejected { status } if *status == StatusCode::FORBIDDEN => {
            PinsAnswer::Unavailable
        }
        LinkOutcome::LocalRejected { status } if *status == StatusCode::NOT_FOUND => {
            PinsAnswer::Off
        }
        LinkOutcome::Success { .. }
        | LinkOutcome::LocalRejected { .. }
        | LinkOutcome::TransportUnavailable => PinsAnswer::Unknown,
    }
}

fn reason_code(body: &[u8]) -> Option<String> {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()?
        .get("reason_code")?
        .as_str()
        .map(str::to_owned)
}

/// What an unpin answer means, for the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnpinResult {
    Done,
    Unavailable,
    Offline,
}

pub(crate) fn classify_unpin(outcome: &LinkOutcome) -> UnpinResult {
    match outcome {
        LinkOutcome::Success { status, .. } if status.is_success() => UnpinResult::Done,
        // An unknown tile is already off home.
        LinkOutcome::LocalRejected { status } if *status == StatusCode::NOT_FOUND => {
            UnpinResult::Done
        }
        LinkOutcome::TransportUnavailable => UnpinResult::Offline,
        _ => UnpinResult::Unavailable,
    }
}

// ---------------------------------------------------------------------------
// the service's handle

/// The service side of home's tiles, read by the window over D-Bus.
#[derive(Clone, Default)]
pub struct TilesHandle {
    upload: Option<Arc<UploadClient>>,
    state_dir: PathBuf,
    flight: Arc<tokio::sync::Mutex<()>>,
    icon_failures: Arc<Mutex<HashMap<String, Instant>>>,
}

impl TilesHandle {
    #[must_use]
    pub fn new(upload: Arc<UploadClient>, state_dir: PathBuf) -> Self {
        Self {
            upload: Some(upload),
            state_dir,
            ..Self::default()
        }
    }

    pub async fn pins(&self) -> String {
        self.pins_document().await.encoded()
    }

    /// Read status (sharing a fresh answer) and the pinned list when its
    /// revision moved. Concurrent callers share one read.
    pub async fn pins_document(&self) -> TilesDocument {
        let _flight = self.flight.lock().await;
        let Some(upload) = &self.upload else {
            return TilesDocument::off();
        };
        let assoc = upload.capture_association();
        let fallback_facts = upload.link_fact_state();
        if upload.is_revoked()
            || fallback_facts
                .as_ref()
                .is_some_and(|facts| facts.terminal_revocation)
        {
            forget(&self.state_dir);
            return TilesDocument::off();
        }
        let Some(cap) = assoc.capability.clone() else {
            return TilesDocument::off();
        };
        let facts = cap.facts().snapshot();
        if facts.terminal_revocation {
            forget(&self.state_dir);
            return TilesDocument::off();
        }
        if facts.pairing_required || facts.journal_mark_held {
            return TilesDocument::off();
        }
        let pairing_id = cap.writer().pairing_id().to_owned();
        let scope = Some(scope_for(&pairing_id));
        let stored = load_stored(&self.state_dir, &pairing_id);
        let kept = stored.as_ref().map(|s| s.items.clone()).unwrap_or_default();
        let doc =
            |availability: Availability, lock: &LockRevision, pins: Vec<PinItem>| TilesDocument {
                v: DOCUMENT_VERSION,
                availability,
                dashboard_lock_revision: lock_value(lock),
                scope: scope.clone(),
                pins,
            };

        let reading = cap.tiles_status(STATUS_REUSE).await;
        if !upload.association_is_current(&assoc) {
            return TilesDocument::off();
        }
        let Some(reading) = reading else {
            if cap.explicit_tiles_off() {
                forget(&self.state_dir);
                return doc(Availability::Off, &LockRevision::Absent, Vec::new());
            }
            // Unreachable: the last list stays, quieter. No list means no cards.
            return doc(Availability::Unknown, &LockRevision::Absent, kept);
        };
        let lock = reading.lock_revision.clone();
        let rev = match reading.availability {
            Availability::On { rev } => rev,
            Availability::Off => {
                forget(&self.state_dir);
                return doc(Availability::Off, &lock, Vec::new());
            }
            other => {
                if cap.explicit_tiles_off() {
                    forget(&self.state_dir);
                    return doc(Availability::Off, &lock, Vec::new());
                }
                return doc(other, &lock, kept);
            }
        };
        if let Some(stored) = stored.as_ref().filter(|s| s.pins_rev == rev) {
            let items = stored.items.clone();
            self.ensure_icons(&cap, &items).await;
            return doc(Availability::On { rev }, &lock, items);
        }
        let outcome = cap
            .tiles_pins_get(stored.as_ref().map(|s| s.pins_rev.as_str()))
            .await;
        if !upload.association_is_current(&assoc) {
            return TilesDocument::off();
        }
        match classify_pins(&outcome) {
            PinsAnswer::Replace { rev, items } => {
                let stored = Stored {
                    v: DOCUMENT_VERSION,
                    pairing_id,
                    pins_rev: rev.clone(),
                    items: items.clone(),
                };
                if !save_stored(&self.state_dir, &stored) {
                    tracing::warn!("could not keep the pinned tiles list");
                }
                self.ensure_icons(&cap, &items).await;
                doc(Availability::On { rev }, &lock, items)
            }
            PinsAnswer::NotModified => {
                let rev = stored.as_ref().map_or(rev, |s| s.pins_rev.clone());
                self.ensure_icons(&cap, &kept).await;
                doc(Availability::On { rev }, &lock, kept)
            }
            PinsAnswer::Off => {
                forget(&self.state_dir);
                doc(Availability::Off, &lock, Vec::new())
            }
            PinsAnswer::Unavailable => doc(Availability::Unavailable, &lock, kept),
            PinsAnswer::Unreadable => doc(Availability::Unreadable, &lock, kept),
            PinsAnswer::Unknown => doc(Availability::Unknown, &lock, kept),
        }
    }

    async fn ensure_icons(
        &self,
        cap: &crate::private_link::PrivateLinkCapability,
        items: &[PinItem],
    ) {
        let wanted: BTreeSet<String> = items
            .iter()
            .filter_map(|p| pick_icon(&p.icons))
            .map(|icon| icon.cid.clone())
            .collect();
        for cid in &wanted {
            if icon_path(&self.state_dir, cid).is_some_and(|p| p.is_file()) {
                continue;
            }
            let recently_failed = self
                .icon_failures
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .get(cid)
                .is_some_and(|at| at.elapsed() < ICON_RETRY);
            if recently_failed || raw_cid_digest(cid).is_none() {
                continue;
            }
            let outcome = cap.tiles_blob_get(cid, MAX_ICON_BYTES).await;
            let saved = match &outcome {
                LinkOutcome::Success { status, body } if *status == StatusCode::OK => {
                    verified_icon(cid, body) && save_icon(&self.state_dir, cid, body)
                }
                _ => false,
            };
            if !saved {
                if outcome.is_transport_unavailable() {
                    break;
                }
                self.icon_failures
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(cid.clone(), Instant::now());
            }
        }
        prune_icons(&self.state_dir, &wanted);
    }

    /// The stored bytes for one pinned tile's icon, or nothing.
    #[must_use]
    pub fn icon(&self, cid: &str) -> Vec<u8> {
        stored_icon(&self.state_dir, cid).unwrap_or_default()
    }

    /// Take a tile off home. Both the card's menu and the tile view call it.
    pub async fn unpin(&self, tile_id: &str) -> String {
        let result = self.unpin_result(tile_id).await;
        serde_json::json!({ "result": result }).to_string()
    }

    /// What a tile open needs to know, and nothing more: whether tiles are on
    /// and the dashboard lock, from a status read alone. No pinned-list fetch,
    /// no icons, and not behind the pins read.
    pub async fn open_reading(&self) -> OpenReading {
        let off = OpenReading {
            availability: Availability::Off,
            lock_revision: LockRevision::Absent,
            stored_list: false,
        };
        let Some(upload) = &self.upload else {
            return off;
        };
        let assoc = upload.capture_association();
        if upload.is_revoked()
            || upload
                .link_fact_state()
                .as_ref()
                .is_some_and(|facts| facts.terminal_revocation)
        {
            return off;
        }
        let Some(cap) = assoc.capability.clone() else {
            return off;
        };
        let facts = cap.facts().snapshot();
        if facts.terminal_revocation || facts.pairing_required || facts.journal_mark_held {
            return off;
        }
        let reading = cap.tiles_status(STATUS_REUSE).await;
        if !upload.association_is_current(&assoc) {
            return off;
        }
        let pairing_id = cap.writer().pairing_id().to_owned();
        let stored_list = (load_stored(&self.state_dir, &pairing_id).is_some()
            && !cap.explicit_tiles_off())
            || cap.seen_tiles_on();
        match reading {
            Some(reading) => {
                let availability = if matches!(reading.availability, Availability::Unreadable)
                    && !reading.tiles_advertised
                    && !stored_list
                {
                    Availability::Off
                } else {
                    reading.availability
                };
                OpenReading {
                    availability,
                    lock_revision: reading.lock_revision,
                    stored_list,
                }
            }
            None => OpenReading {
                availability: Availability::Unknown,
                lock_revision: LockRevision::Absent,
                stored_list,
            },
        }
    }

    /// The stored pin for one tile, for this pairing.
    #[must_use]
    pub fn stored_pin(&self, tile_id: &str) -> Option<PinItem> {
        let upload = self.upload.as_ref()?;
        let cap = upload.capture_association().capability.clone()?;
        let stored = load_stored(&self.state_dir, cap.writer().pairing_id())?;
        stored.items.into_iter().find(|p| p.tile_id == tile_id)
    }

    pub async fn unpin_result(&self, tile_id: &str) -> UnpinResult {
        if !valid_tile_id(tile_id) {
            return UnpinResult::Unavailable;
        }
        let Some(upload) = &self.upload else {
            return UnpinResult::Unavailable;
        };
        if upload.is_revoked() {
            return UnpinResult::Unavailable;
        }
        let assoc = upload.capture_association();
        let Some(cap) = assoc.capability.clone() else {
            return UnpinResult::Unavailable;
        };
        let outcome = cap.tiles_pin_put(tile_id, false).await;
        let result = classify_unpin(&outcome);
        if result == UnpinResult::Done {
            // The next read asks status again instead of reusing an old answer.
            cap.forget_tiles_status();
        }
        result
    }
}

fn verified_icon(cid: &str, bytes: &[u8]) -> bool {
    use sha2::{Digest, Sha256};
    let Some(digest) = raw_cid_digest(cid) else {
        return false;
    };
    acceptable_icon(bytes).is_some() && Sha256::digest(bytes).as_slice() == digest
}

#[cfg(test)]
mod tests;
