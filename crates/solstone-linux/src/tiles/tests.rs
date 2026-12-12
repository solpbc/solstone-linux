// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use serde_json::json;

const TILE_A: &str = "tl_0123456789abcdef01234567";
const TILE_B: &str = "tl_89abcdef0123456789abcdef";
const TILE_C: &str = "tl_fedcba9876543210fedcba98";
const REV_1: &str = "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945";
const REV_2: &str = "9a0b5c1d2e3f40516273849506a7b8c9d0e1f2031425364758697a8b9cadbecf";

fn base32_lower_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut out = String::new();
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for &b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn raw_cid(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut prefixed = vec![0x01, 0x55, 0x12, 0x20];
    prefixed.extend_from_slice(&Sha256::digest(bytes));
    format!("b{}", base32_lower_encode(&prefixed))
}

fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes
}

fn pin_json(tile_id: &str, name: &str, origin: serde_json::Value, at: i64) -> serde_json::Value {
    json!({
        "tile_id": tile_id,
        "manifest_cid": "bafyreigh2akiscaildcqabsyg3dfr6chu3fgpregiymsck7e7aqa4s52zy",
        "name": name,
        "origin": origin,
        "pinned_at_ms": at,
        "has_pending_update": false,
        "has_wasm_asset": false,
    })
}

fn pin(tile_id: &str, name: &str) -> PinItem {
    serde_json::from_value(pin_json(tile_id, name, json!({"kind": "owner_file"}), 1)).unwrap()
}

// The contract's own vectors, copied from the journal's
// `contracts/tiles/app-api.v1.vectors.json`.
fn vector_pins_200_body() -> serde_json::Value {
    json!({ "items": [], "pins_rev": REV_1 })
}

fn vector_status_corrupt_registry() -> serde_json::Value {
    json!({ "capabilities": ["tiles"], "tiles_pins_rev": null })
}

#[test]
fn status_decode_keeps_absent_null_and_value_apart() {
    // No capability at all: dark.
    let dark = decode_status(&json!({ "capabilities": ["shared_sources"] }));
    assert_eq!(dark.availability, Availability::Off);
    assert_eq!(dark.lock_revision, LockRevision::Absent);
    // A shipped journal that never mentions tiles: dark.
    assert_eq!(decode_status(&json!({})).availability, Availability::Off);
    // The capability but no revision field: still dark.
    assert_eq!(
        decode_status(&json!({ "capabilities": ["tiles"] })).availability,
        Availability::Off
    );
    // The revision present but `null` (the corrupt-registry vector): unreadable.
    let corrupt = decode_status(&vector_status_corrupt_registry());
    assert_eq!(corrupt.availability, Availability::Unreadable);
    // A revision without the capability is not tiles on.
    assert_eq!(
        decode_status(&json!({ "tiles_pins_rev": REV_1 })).availability,
        Availability::Off
    );
    // A revision value: on.
    let on = decode_status(&json!({
        "capabilities": ["shared_sources", "tiles"],
        "tiles_pins_rev": REV_1,
        "dashboard_lock_revision": 7,
    }));
    assert_eq!(
        on.availability,
        Availability::On {
            rev: REV_1.to_owned()
        }
    );
    assert_eq!(on.lock_revision, LockRevision::Value(json!(7)));
    let null_lock = decode_status(&json!({ "dashboard_lock_revision": null }));
    assert_eq!(null_lock.lock_revision, LockRevision::Null);
}

#[test]
fn no_cards_when_status_lacks_tiles() {
    let reading = decode_status(&json!({ "capabilities": ["shared_sources"] }));
    let doc = TilesDocument {
        availability: reading.availability,
        pins: vec![pin(TILE_A, "who i talked with this month")],
        ..TilesDocument::off()
    };
    assert!(!doc.live());
    assert!(doc.visible_pins().is_empty());
    // Unreachable with nothing kept from an earlier "on" is dark too.
    let never_on = TilesDocument {
        availability: Availability::Unknown,
        ..TilesDocument::off()
    };
    assert!(!never_on.live());
    // Unreachable with a kept list shows those cards, quieter.
    let kept = TilesDocument {
        availability: Availability::Unknown,
        pins: vec![pin(TILE_A, "who i talked with this month")],
        ..TilesDocument::off()
    };
    assert!(kept.live() && kept.availability.is_unreachable());
    assert_eq!(kept.visible_pins().len(), 1);
    // And a stored order naming that tile places nothing for it.
    let order = arrange(
        &[source_key("screen")],
        &doc.visible_pins()
            .iter()
            .map(PinItem::key)
            .collect::<Vec<_>>(),
        &[tile_key(TILE_A), source_key("screen")],
    );
    assert_eq!(order, vec![source_key("screen")]);
}

#[test]
fn document_round_trips_the_lock_revision_as_sent() {
    for (lock, expect) in [
        (LockRevision::Absent, None),
        (LockRevision::Null, Some(json!(null))),
        (LockRevision::Value(json!("r9")), Some(json!("r9"))),
    ] {
        let doc = TilesDocument {
            dashboard_lock_revision: lock_value(&lock),
            ..TilesDocument::off()
        };
        let text = doc.encoded();
        assert_eq!(text.contains("dashboard_lock_revision"), expect.is_some());
        let back = decode_document(&text).unwrap();
        assert_eq!(back.dashboard_lock_revision, expect);
    }
    assert!(decode_document(r#"{"v":2,"availability":{"state":"off"}}"#).is_none());
}

#[test]
fn pins_parse_the_contract_vector_and_full_items() {
    let (rev, items) = parse_pins(&serde_json::to_vec(&vector_pins_200_body()).unwrap()).unwrap();
    assert_eq!(rev, REV_1);
    assert!(items.is_empty());

    let body = json!({
        "pins_rev": REV_2,
        "items": [
            pin_json(TILE_A, "who i talked with this month",
                json!({"kind": "agent", "label": "Claude"}), 10),
            pin_json("tl_not-a-real-id", "dropped", json!({"kind": "owner_file"}), 11),
            pin_json(TILE_B, "minesweeper",
                json!({"kind": "atproto_record", "uri": "at://did:plc:abc/ing.dasl.masl/1",
                       "handle_hint": "alice.example.com"}), 12),
            pin_json(TILE_C, "gib the cat", json!({"kind": "something_new"}), 13),
            pin_json(TILE_A, "a duplicate", json!({"kind": "owner_file"}), 14),
        ],
    });
    let (rev, items) = parse_pins(&serde_json::to_vec(&body).unwrap()).unwrap();
    assert_eq!(rev, REV_2);
    let ids: Vec<&str> = items.iter().map(|p| p.tile_id.as_str()).collect();
    assert_eq!(ids, vec![TILE_A, TILE_B, TILE_C]);
    assert_eq!(
        items[0].origin,
        PinOrigin::Agent {
            label: "Claude".into()
        }
    );
    assert_eq!(
        items[1].origin,
        PinOrigin::AtprotoRecord {
            handle_hint: Some("alice.example.com".into())
        }
    );
    assert_eq!(items[2].origin, PinOrigin::Other);
    assert!(parse_pins(b"{\"pins_rev\":\"\",\"items\":[]}").is_none());
    assert!(parse_pins(b"not json").is_none());
}

#[test]
fn pins_answers_map_without_ever_unpairing() {
    let ok = LinkOutcome::Success {
        status: StatusCode::OK,
        body: serde_json::to_vec(&vector_pins_200_body()).unwrap(),
    };
    assert_eq!(
        classify_pins(&ok),
        PinsAnswer::Replace {
            rev: REV_1.into(),
            items: vec![]
        }
    );
    let not_modified = LinkOutcome::Success {
        status: StatusCode::NOT_MODIFIED,
        body: vec![],
    };
    assert_eq!(classify_pins(&not_modified), PinsAnswer::NotModified);
    assert_eq!(
        classify_pins(&LinkOutcome::LocalRejected {
            status: StatusCode::NOT_FOUND
        }),
        PinsAnswer::Off
    );
    // A refused tiles route means "not now". The handle never reports it to
    // the upload client, which is what would latch an unpair.
    assert_eq!(
        classify_pins(&LinkOutcome::Forbidden),
        PinsAnswer::Unavailable
    );
    assert_eq!(
        classify_pins(&LinkOutcome::LocalRejected {
            status: StatusCode::FORBIDDEN
        }),
        PinsAnswer::Unavailable
    );
    let corrupt = LinkOutcome::Success {
        status: StatusCode::SERVICE_UNAVAILABLE,
        body: serde_json::to_vec(&json!({
            "error": "registry unreadable", "reason_code": "registry_corrupt", "detail": "x"
        }))
        .unwrap(),
    };
    assert_eq!(classify_pins(&corrupt), PinsAnswer::Unreadable);
    let busy = LinkOutcome::Success {
        status: StatusCode::SERVICE_UNAVAILABLE,
        body: vec![],
    };
    assert_eq!(classify_pins(&busy), PinsAnswer::Unknown);
    assert_eq!(
        classify_pins(&LinkOutcome::TransportUnavailable),
        PinsAnswer::Unknown
    );

    assert_eq!(classify_unpin(&ok), UnpinResult::Done);
    assert_eq!(
        classify_unpin(&LinkOutcome::Forbidden),
        UnpinResult::Unavailable
    );
    assert_eq!(
        classify_unpin(&LinkOutcome::TransportUnavailable),
        UnpinResult::Offline
    );
}

#[test]
fn order_merge_appends_new_pins_and_keeps_default_places() {
    let screen = source_key("screen");
    let terminal = source_key("terminal");
    let obsidian = source_key("obsidian");
    let (a, b, c) = (tile_key(TILE_A), tile_key(TILE_B), tile_key(TILE_C));

    // Nothing arranged yet: today's source order, then pins in journal order.
    let sources = vec![screen.clone(), terminal.clone(), obsidian.clone()];
    let pins = vec![a.clone(), b.clone()];
    assert_eq!(
        arrange(&sources, &pins, &[]),
        vec![
            screen.clone(),
            terminal.clone(),
            obsidian.clone(),
            a.clone(),
            b.clone()
        ]
    );

    // The owner put tile B first. A new pin C goes after every other card.
    let saved = vec![
        b.clone(),
        screen.clone(),
        terminal.clone(),
        obsidian.clone(),
        a.clone(),
    ];
    let pins = vec![a.clone(), b.clone(), c.clone()];
    assert_eq!(
        arrange(&sources, &pins, &saved),
        vec![
            b.clone(),
            screen.clone(),
            terminal.clone(),
            obsidian.clone(),
            a.clone(),
            c.clone()
        ]
    );

    // Unpinning A just takes it off; nothing else moves.
    let pins = vec![b.clone(), c.clone()];
    assert_eq!(
        arrange(&sources, &pins, &saved),
        vec![
            b.clone(),
            screen.clone(),
            terminal.clone(),
            obsidian.clone(),
            c.clone()
        ]
    );

    // The fold took terminal off the grid: it is skipped, the rest keep order.
    let folded = vec![screen.clone(), obsidian.clone()];
    assert_eq!(
        arrange(&folded, std::slice::from_ref(&b), &saved),
        vec![b.clone(), screen.clone(), obsidian.clone()]
    );

    // A source the owner never ranked (promoted by a fault) keeps its default
    // place after its nearest default neighbour, ahead of the pins.
    let ranked = vec![obsidian.clone(), screen.clone(), a.clone()];
    assert_eq!(
        arrange(&sources, std::slice::from_ref(&a), &ranked),
        vec![
            obsidian.clone(),
            screen.clone(),
            terminal.clone(),
            a.clone()
        ]
    );

    // Import and add more are never in the movable list, so they stay last
    // wherever a saved list would have put them.
    let with_import = vec![source_key("import"), screen.clone()];
    assert_eq!(
        arrange(std::slice::from_ref(&screen), &[], &with_import),
        vec![screen.clone()]
    );
}

#[test]
fn moves_step_and_drop_with_positions() {
    let order: Vec<String> = ["source:screen", "source:terminal", "tile:x"]
        .map(String::from)
        .to_vec();
    let (next, position) = move_card(&order, "tile:x", -1).unwrap();
    assert_eq!(next, ["source:screen", "tile:x", "source:terminal"]);
    assert_eq!(position, 2);
    assert!(move_card(&order, "source:screen", -1).is_none());
    assert!(move_card(&order, "tile:x", 1).is_none());
    assert!(move_card(&order, "tile:missing", 1).is_none());
    let (next, position) = drop_card(&order, "tile:x", "source:screen").unwrap();
    assert_eq!(next, ["tile:x", "source:screen", "source:terminal"]);
    assert_eq!(position, 1);
    assert!(drop_card(&order, "tile:x", "tile:x").is_none());
}

#[test]
fn stored_list_is_scoped_to_the_pairing_and_survives_a_relaunch() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let stored = Stored {
        v: DOCUMENT_VERSION,
        pairing_id: "pair-1".into(),
        pins_rev: REV_1.into(),
        items: vec![pin(TILE_A, "who i talked with this month")],
    };
    assert!(save_stored(&state, &stored));
    assert!(state.join(DIR).join("CACHEDIR.TAG").is_file());
    // What a relaunch reads before the journal answers.
    assert_eq!(load_stored(&state, "pair-1"), Some(stored.clone()));
    // A different pairing reads nothing and clears what was there.
    assert_eq!(load_stored(&state, "pair-2"), None);
    assert_eq!(load_stored(&state, "pair-1"), None);

    // Unpair (or the first status saying off) clears the list and icons.
    let bytes = png(64, 64);
    let cid = raw_cid(&bytes);
    assert!(save_stored(&state, &stored));
    assert!(save_icon(&state, &cid, &bytes));
    assert_eq!(stored_icon(&state, &cid), Some(bytes));
    forget(&state);
    assert_eq!(load_stored(&state, "pair-1"), None);
    assert_eq!(stored_icon(&state, &cid), None);
}

#[test]
fn home_order_is_kept_per_pairing() {
    let temp = tempfile::tempdir().unwrap();
    let state = temp.path().join("state");
    let keys = vec![tile_key(TILE_A), source_key("screen")];
    save_home_order(&state, "scope-a", &keys).unwrap();
    assert_eq!(load_home_order(&state, "scope-a"), keys);
    assert!(load_home_order(&state, "scope-b").is_empty());
    assert_ne!(scope_for("pair-1"), scope_for("pair-2"));
    assert!(!scope_for("pair-1").contains("pair"));
}

#[test]
fn icons_are_raster_capped_and_content_addressed() {
    let icons = vec![
        PinIcon {
            cid: "bsvg".repeat(3),
            content_type: "image/svg+xml".into(),
            sizes: Some("any".into()),
            purpose: None,
        },
        PinIcon {
            cid: "bmask".repeat(3),
            content_type: "image/png".into(),
            sizes: Some("192x192".into()),
            purpose: Some("maskable".into()),
        },
        PinIcon {
            cid: "bsmall".repeat(2),
            content_type: "image/png".into(),
            sizes: Some("48x48".into()),
            purpose: None,
        },
        PinIcon {
            cid: "bbig".repeat(3),
            content_type: "image/webp".into(),
            sizes: Some("512x512".into()),
            purpose: Some("any".into()),
        },
        PinIcon {
            cid: "bfit".repeat(3),
            content_type: "image/png".into(),
            sizes: Some("96x96 128x128".into()),
            purpose: None,
        },
    ];
    assert_eq!(pick_icon(&icons).unwrap().cid, "bfit".repeat(3));
    assert_eq!(pick_icon(&icons[..3]).unwrap().cid, "bsmall".repeat(2));
    assert!(pick_icon(&icons[..2]).is_none());

    assert_eq!(sniff_icon(&png(64, 32)), Some((IconKind::Png, 64, 32)));
    assert_eq!(acceptable_icon(&png(64, 64)), Some(IconKind::Png));
    assert_eq!(acceptable_icon(&png(2048, 64)), None);
    let jpeg = [
        0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xC0, 0x00, 0x0B, 0x08, 0x00, 0x30,
        0x00, 0x40, 0x01, 0x01, 0x11, 0x00,
    ];
    assert_eq!(sniff_icon(&jpeg), Some((IconKind::Jpeg, 64, 48)));
    let mut webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\0\0\0\0".to_vec();
    webp.extend_from_slice(&[63, 0, 0, 31, 0, 0]);
    webp.extend_from_slice(&[0; 4]);
    assert_eq!(sniff_icon(&webp), Some((IconKind::Webp, 64, 32)));
    assert_eq!(
        sniff_icon(b"<svg xmlns='http://www.w3.org/2000/svg'/>"),
        None
    );
    let mut too_big = png(64, 64);
    too_big.resize(MAX_ICON_BYTES + 1, 0);
    assert_eq!(acceptable_icon(&too_big), None);

    let bytes = png(64, 64);
    let cid = raw_cid(&bytes);
    assert!(valid_cid(&cid));
    assert!(verified_icon(&cid, &bytes));
    assert!(!verified_icon(&cid, &png(65, 64)));
    assert!(!verified_icon(
        "bafyreigh2akiscaildcqabsyg3dfr6chu3fgpregiymsck7e7aqa4s52zy",
        &bytes
    ));
}

/// One (bytes, CID) pair computed outside every app (Python `hashlib` and
/// `base64.b32encode`), shared verbatim by each app's icon check.
#[test]
fn raw_cid_digest_reads_an_independent_vector() {
    let bytes = b"solstone tile icon cid vector 1";
    let raw = "bafkreiamwkjl4g2rn2cjsj7jc7ibor3fld6soilu2dr6su2xdgileu5mva";
    let dag_cbor = "bafyreiamwkjl4g2rn2cjsj7jc7ibor3fld6soilu2dr6su2xdgileu5mva";
    let digest = raw_cid_digest(raw).expect("a raw sha2-256 cid");
    {
        use sha2::{Digest, Sha256};
        assert_eq!(Sha256::digest(bytes).as_slice(), digest);
        let mut changed = bytes.to_vec();
        changed[0] ^= 1;
        assert_ne!(Sha256::digest(&changed).as_slice(), digest);
    }
    assert_eq!(raw_cid_digest(dag_cbor), None);
    assert_eq!(raw_cid_digest(&raw[..raw.len() - 4]), None);
    assert_eq!(raw_cid_digest("bafkrei!!"), None);
}

#[test]
fn letter_chip_falls_back_to_neutral_below_four_and_a_half_to_one() {
    let mut item = pin(TILE_A, "sleep and walking rhythm");
    item.background_color = Some("#1F3A5F".into());
    item.theme_color = Some("#F2C14E".into());
    let chip = letter_chip(&item);
    assert_eq!(chip.letter, "s");
    assert_eq!(chip.colors, Some(((0x1F, 0x3A, 0x5F), (0xF2, 0xC1, 0x4E))));

    item.theme_color = Some("#2A4A70".into());
    assert_eq!(letter_chip(&item).colors, None);
    item.theme_color = Some("#fff".into());
    assert!(letter_chip(&item).colors.is_some());
    item.theme_color = None;
    assert_eq!(letter_chip(&item).colors, None);

    item.short_name = Some("where my week took me".into());
    assert_eq!(letter_chip(&item).letter, "w");
    assert_eq!(item.title(), "where my week took me");
    assert!(parse_hex_color("#12345").is_none());
    assert!(parse_hex_color("red").is_none());
    assert!((contrast_ratio((0, 0, 0), (255, 255, 255)) - 21.0).abs() < 0.01);
}

#[test]
fn ids_and_cids_are_path_safe() {
    assert!(valid_tile_id(TILE_A));
    assert!(!valid_tile_id("tl_0123456789ABCDEF01234567"));
    assert!(!valid_tile_id("tl_0123456789abcdef0123456"));
    assert!(!valid_tile_id("../0123456789abcdef01234567"));
    assert!(!valid_cid("b../../etc"));
    assert!(!valid_cid("Bafy"));
    assert_eq!(icon_path(Path::new("/s"), "b/x"), None);
}

#[cfg(feature = "full-tests")]
mod handle {
    use super::*;
    use crate::config::Config;
    use crate::private_link::start_private_link_for_test;
    use crate::private_link_test_peer::PrivateLinkPeer;
    use crate::test_support::MutableClock;

    const STATUS: &str = "/api/system/status";
    const PINS: &str = "/app/tiles/api/pins";

    fn body(value: &serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(value).unwrap()
    }

    fn status(rev: Option<&str>) -> Vec<u8> {
        let mut value = json!({ "capabilities": ["shared_sources", "tiles"] });
        if let Some(rev) = rev {
            value["tiles_pins_rev"] = json!(rev);
        }
        body(&value)
    }

    fn requests_to(peer: &PrivateLinkPeer, path: &str) -> usize {
        peer.requests().iter().filter(|r| r.path == path).count()
    }

    #[tokio::test]
    async fn handle_syncs_pins_keeps_them_offline_and_a_refusal_never_unpairs() {
        let peer = PrivateLinkPeer::start().await;
        let (_link, owner) = start_private_link_for_test(peer.credential(), "desktop").await;
        let temp = tempfile::tempdir().unwrap();
        let config = Config {
            base_dir: temp.path().join("data"),
            config_dir: temp.path().join("config"),
            ..Config::default()
        };
        let upload = Arc::new(UploadClient::new(
            &config,
            owner.capability(),
            Arc::new(MutableClock::new(0.0, 0.0)),
        ));
        let state = temp.path().join("state");
        let handle = TilesHandle::new(Arc::clone(&upload), state.clone());
        let cap = upload.capture_association().capability.clone().unwrap();

        // A dark journal: off, and the pins route is never asked.
        peer.set_route(
            STATUS,
            200,
            body(&json!({ "capabilities": ["shared_sources"] })),
        );
        let doc = handle.pins_document().await;
        assert_eq!(doc.availability, Availability::Off);
        assert!(doc.visible_pins().is_empty());
        assert_eq!(requests_to(&peer, PINS), 0);

        // Tiles on: the list arrives, is kept, and its icon is fetched by CID.
        let icon = png(96, 96);
        let icon_cid = raw_cid(&icon);
        let mut item = pin_json(
            TILE_A,
            "who i talked with this month",
            json!({"kind": "agent", "label": "Claude"}),
            1,
        );
        item["icons"] = json!([{
            "src": "icon.png", "cid": icon_cid, "content_type": "image/png", "sizes": "96x96"
        }]);
        cap.forget_tiles_status();
        peer.set_route(STATUS, 200, status(Some(REV_1)));
        peer.set_route(
            PINS,
            200,
            body(&json!({ "pins_rev": REV_1, "items": [item] })),
        );
        peer.set_route(
            &format!("/app/tiles/api/blobs/{icon_cid}"),
            200,
            icon.clone(),
        );
        let doc = handle.pins_document().await;
        assert_eq!(doc.availability, Availability::On { rev: REV_1.into() });
        assert_eq!(doc.pins.len(), 1);
        assert!(doc.scope.is_some());
        assert_eq!(handle.icon(&icon_cid), icon);

        // The same revision: no second pins request.
        cap.forget_tiles_status();
        let before = requests_to(&peer, PINS);
        let doc = handle.pins_document().await;
        assert_eq!(doc.pins.len(), 1);
        assert_eq!(requests_to(&peer, PINS), before);

        // A new revision asks with If-None-Match; a 304 keeps the list.
        cap.forget_tiles_status();
        peer.set_route(STATUS, 200, status(Some(REV_2)));
        peer.set_route(PINS, 304, Vec::new());
        let doc = handle.pins_document().await;
        assert_eq!(doc.pins.len(), 1);
        let last = peer
            .requests()
            .into_iter()
            .rev()
            .find(|r| r.path == PINS)
            .unwrap();
        assert!(last.headers.iter().any(|(name, value)| {
            name.eq_ignore_ascii_case("if-none-match") && value == &format!("\"{REV_1}\"")
        }));

        // A refused tiles route is "not now": the list stays and the pairing
        // is untouched.
        cap.forget_tiles_status();
        peer.set_route(PINS, 403, b"forbidden".to_vec());
        let doc = handle.pins_document().await;
        assert_eq!(doc.availability, Availability::Unavailable);
        assert_eq!(doc.pins.len(), 1);
        assert!(!upload.is_revoked());

        // A corrupt registry keeps the list.
        cap.forget_tiles_status();
        peer.set_route(
            PINS,
            503,
            body(&json!({"error": "x", "reason_code": "registry_corrupt", "detail": "x"})),
        );
        let doc = handle.pins_document().await;
        assert_eq!(doc.availability, Availability::Unreadable);
        assert_eq!(doc.pins.len(), 1);

        // So does `tiles_pins_rev: null`, without asking for pins.
        cap.forget_tiles_status();
        let before = requests_to(&peer, PINS);
        peer.set_route(STATUS, 200, body(&vector_status_corrupt_registry()));
        let doc = handle.pins_document().await;
        assert_eq!(doc.availability, Availability::Unreadable);
        assert_eq!(doc.pins.len(), 1);
        assert_eq!(requests_to(&peer, PINS), before);

        // A broken status response cannot authorize an open or delete the cache.
        assert!(ensure_blobs_dir(&state));
        let asset = blobs_dir(&state).join(&icon_cid);
        std::fs::write(&asset, &icon).unwrap();
        for bad in [b"{".to_vec(), b"null".to_vec()] {
            cap.forget_tiles_status();
            peer.set_route(STATUS, 200, bad);
            let doc = handle.pins_document().await;
            assert_eq!(doc.availability, Availability::Unreadable);
            assert_eq!(doc.pins.len(), 1);
            assert_eq!(handle.icon(&icon_cid), icon);
            assert_eq!(std::fs::read(&asset).unwrap(), icon);
            assert_eq!(requests_to(&peer, PINS), before);
        }

        // A relaunch while the journal doesn't answer: the kept list, quieter.
        let relaunched = TilesHandle::new(Arc::clone(&upload), state.clone());
        cap.forget_tiles_status();
        peer.set_route(STATUS, 500, Vec::new());
        let doc = relaunched.pins_document().await;
        assert_eq!(doc.availability, Availability::Unknown);
        assert!(doc.live());
        assert_eq!(doc.pins.len(), 1);
        assert_eq!(relaunched.icon(&icon_cid), icon);

        // Unpin sends `pinned: false`. A refusal there never unpairs either.
        peer.set_route(
            &format!("/app/tiles/api/tiles/{TILE_A}/pin"),
            200,
            body(&json!({ "tile_id": TILE_A, "pinned": false, "pins_rev": REV_2 })),
        );
        assert_eq!(handle.unpin_result(TILE_A).await, UnpinResult::Done);
        let put = peer
            .requests()
            .into_iter()
            .rev()
            .find(|r| r.path.ends_with("/pin"))
            .unwrap();
        assert_eq!(put.method, "PUT");
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&put.body).unwrap(),
            json!({ "pinned": false })
        );
        peer.set_route(
            &format!("/app/tiles/api/tiles/{TILE_A}/pin"),
            403,
            Vec::new(),
        );
        assert_eq!(handle.unpin_result(TILE_A).await, UnpinResult::Unavailable);
        assert!(!upload.is_revoked());

        // The first status saying off clears the kept list and icons.
        cap.forget_tiles_status();
        peer.set_route(
            STATUS,
            200,
            body(&json!({ "capabilities": ["shared_sources"] })),
        );
        let doc = handle.pins_document().await;
        assert_eq!(doc.availability, Availability::Off);
        assert!(handle.icon(&icon_cid).is_empty());
        assert!(!asset.exists());
        cap.forget_tiles_status();
        peer.set_route(STATUS, 500, Vec::new());
        let doc = handle.pins_document().await;
        assert!(!doc.live(), "nothing kept after off, so nothing is drawn");

        owner.shutdown().await.unwrap();
        peer.shutdown().await;
    }
}
