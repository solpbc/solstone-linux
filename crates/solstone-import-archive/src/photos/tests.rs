// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use crate::{ChosenZip, tests::sample_zip};
use std::{fs::File, io::Write};

fn picture(red: u8) -> Vec<u8> {
    let pixels = image::RgbImage::from_pixel(32, 16, image::Rgb([red, 20, 30]));
    let mut jpeg = vec![];
    JpegEncoder::new_with_quality(&mut jpeg, 90)
        .encode_image(&pixels)
        .unwrap();
    jpeg
}

fn file(bytes: &[u8]) -> File {
    let mut file = tempfile::tempfile().unwrap();
    file.write_all(bytes).unwrap();
    file
}

fn part<T>(number: usize, source: T) -> Part<T> {
    Part {
        series: "example".into(),
        number,
        total: None,
        source,
    }
}

fn zip(f: &File) -> ChosenZip<'_> {
    ChosenZip::open(f, f.metadata().unwrap().len(), &|| false).unwrap()
}

fn tgz(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let gzip = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
    let mut archive = tar::Builder::new(gzip);
    for &(name, data) in entries {
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o600);
        header.set_cksum();
        archive.append_data(&mut header, name, data).unwrap();
    }
    archive.into_inner().unwrap().finish().unwrap()
}

fn loose(entries: &[(&str, &[u8])]) -> Inventory<usize> {
    scan_files(
        entries
            .iter()
            .enumerate()
            .map(|(i, (name, bytes))| GrantedFile {
                relative: name.to_string(),
                length: bytes.len() as u64,
                locator: i,
            }),
        |i, _| Ok(entries[*i].1.to_vec()),
        &|| false,
    )
    .unwrap()
}

const IMAGE: &str = "Takeout/Google Foto/Album/x(1).jpg";
const JSON: &str = "Takeout/Google Foto/Album/x.jpg.supplemental-metadata(1).json";
const SIDE:&[u8]=br#"{"title":"x.jpg","photoTakenTime":{"timestamp":"1609459200"},"creationTime":{"timestamp":"1700000000"},"favorited":true}"#;

#[test]
fn companion_in_another_part_matches_in_any_order_and_container() {
    let a = picture(210);
    let media = file(&sample_zip(IMAGE, &a));
    let side = file(&sample_zip(JSON, SIDE));
    let keep = file(&sample_zip("Takeout/Keep/attachment.jpg", &picture(64)));
    let blogger = file(&sample_zip("Blogger/Blogs/Sample/feed.atom", b"blog"));
    let set = || {
        vec![
            part(1, zip(&keep)),
            part(2, zip(&blogger)),
            part(3, zip(&side)),
            part(4, zip(&media)),
        ]
    };
    let mut forward = ZipSet::scan(set(), &|| false).unwrap();
    let reverse = ZipSet::scan(set().into_iter().rev().collect(), &|| false).unwrap();
    let entries = [(IMAGE, a.as_slice()), (JSON, SIDE)];
    let tgz = TgzSet::scan(vec![part(1, Cursor::new(tgz(&entries)))], &|| false).unwrap();
    let unpacked = loose(&entries);
    let fp = forward.inventory().fingerprint();
    assert_eq!(fp, reverse.inventory().fingerprint());
    assert_eq!(fp, tgz.inventory().fingerprint());
    assert_eq!(fp, unpacked.fingerprint());
    assert_eq!(unpacked.facts().len(), 1);
    let row = unpacked.facts().next().unwrap();
    assert!(row.favorite);
    assert!(
        matches!(&row.capture_time,CaptureTimeEvidence::ExactInstant {instant,..} if instant=="2021-01-01T00:00:00Z")
    );
    let p = forward.preview(fp, 0, &|| false).unwrap();
    assert_eq!(p.original_sha256, format!("{:x}", Sha256::digest(&a)));
    assert!(
        image::load_from_memory(&p.jpeg)
            .unwrap()
            .to_rgb8()
            .get_pixel(0, 0)[0]
            > 200
    );
}

#[test]
fn gap_mixed_snapshot_and_late_crc_failure_cannot_seal() {
    let mut data = sample_zip(IMAGE, &picture(8));
    data[30 + IMAGE.len() + 8] ^= 1;
    let f = file(&data);
    assert!(matches!(
        ZipSet::scan(vec![part(1, zip(&f)), part(3, zip(&f))], &|| false),
        Err(ScanError::Incomplete)
    ));
    let mut changed = part(2, zip(&f));
    changed.series = "other".into();
    assert!(matches!(
        ZipSet::scan(vec![part(1, zip(&f)), changed], &|| false),
        Err(ScanError::Mixed)
    ));
    assert!(ZipSet::scan(vec![part(1, zip(&f))], &|| false).is_err());
    assert!(ZipSet::scan(vec![part(1, zip(&f))], &|| true).is_err());
    for path in [
        "../x",
        "/Google Photos/x",
        "Takeout/Google Photos/../x.jpg",
        "X:/album/x.jpg",
        "a\\b",
    ] {
        assert_eq!(relative(path), Err(ScanError::UnsafePath));
    }
}

#[test]
fn only_selected_unchanged_stills_can_render() {
    let dark = picture(5);
    let light = picture(210);
    let entries = [
        (IMAGE, dark.as_slice()),
        ("Google Fotos/Album/light.jpg", light.as_slice()),
        ("Google Fotos/Album/x.mp4", b"movie"),
        ("Google Fotos/Album/y.heic", b"other"),
    ];
    let index = loose(&entries);
    assert_eq!(index.counts.unsupported, 1);
    assert_eq!(index.counts.undated, 2);
    let fp = index.fingerprint();
    let ordinal = index.items.iter().position(|i| i.locator == 1).unwrap();
    let copy = index
        .preview(
            fp,
            ordinal,
            |i| {
                assert_eq!(*i, 1);
                Ok(light.clone())
            },
            &|| false,
        )
        .unwrap();
    assert!(
        image::load_from_memory(&copy.jpeg)
            .unwrap()
            .to_rgb8()
            .get_pixel(0, 0)[0]
            > 200
    );
    assert!(!jpeg_has_metadata_segments(&copy.jpeg));
    assert!(matches!(
        index.preview(fp, ordinal, |_| Ok(dark.clone()), &|| false),
        Err(ScanError::Changed)
    ));
    assert!(matches!(
        index.preview(fp, ordinal, |_| panic!(), &|| true),
        Err(ScanError::Cancelled)
    ));
    let changed = loose(&entries[..1]);
    assert!(matches!(
        changed.preview(fp, 0, |_| panic!(), &|| false),
        Err(ScanError::Changed)
    ));
}

#[test]
fn sharing_trash_and_conflicts_survive_duplicate_album_copies() {
    let a = picture(42);
    let mut entries = [
        (IMAGE, a.as_slice()),
        (JSON, SIDE),
        ("Google Photos/Year/y.jpg", &a),
        (
            "Google Photos/Year/y.jpg.json",
            br#"{"googlePhotosOrigin":{"fromPartnerSharing":{}}}"#,
        ),
    ];
    let first = loose(&entries);
    entries.reverse();
    assert_eq!(first.fingerprint(), loose(&entries).fingerprint());
    let row = first.facts().next().unwrap();
    assert!(row.favorite && row.shared);
    assert_eq!(first.counts.duplicates, 1);
    entries[0].1 = br#"{"trashed":true}"#;
    let removed = loose(&entries);
    assert_eq!(removed.counts.trashed, 1);
    assert_eq!(removed.facts().len(), 0);
    entries[0].1 = br#"{"photoTakenTime":{"timestamp":"1500000000"}}"#;
    assert_eq!(loose(&entries).counts.ambiguous, 1);
}

#[test]
fn tgz_keeps_are_staged_together_and_invalid_trailers_fail() {
    let a = picture(18);
    let b = picture(215);
    let data = tgz(&[(IMAGE, &a), ("Google Photos/Album/other.jpg", &b)]);
    let mut set = TgzSet::scan(vec![part(1, Cursor::new(&data))], &|| false).unwrap();
    let fp = set.inventory().fingerprint();
    let mut seen = vec![];
    set.stage(fp, &[0, 1], &|| false, |ordinal, _| {
        seen.push(ordinal);
        Ok(())
    })
    .unwrap();
    seen.sort_unstable();
    assert_eq!(seen, [0, 1]);
    let mut bad = data.clone();
    *bad.last_mut().unwrap() ^= 1;
    assert!(TgzSet::scan(vec![part(1, Cursor::new(bad))], &|| false).is_err());
}

#[test]
fn unicode_collision_needs_unique_title_and_an_edit_only_borrows_time() {
    let prefix = "é".repeat(46);
    let base = format!("Google Photos/Year/{prefix}a.jpg");
    let other = format!("Google Photos/Year/{prefix}b.jpg");
    let side = format!("Google Photos/Year/{prefix}.json");
    let a = picture(11);
    let b = picture(12);
    let conflict = loose(&[
        (&base, &a),
        (&other, &b),
        (&side, br#"{"photoTakenTime":{"timestamp":1}}"#),
    ]);
    assert_eq!(conflict.counts.ambiguous, 2);
    assert_eq!(conflict.facts().len(), 0);
    let title=serde_json::json!({"title":format!("{prefix}a.jpg"),"photoTakenTime":{"timestamp":"1609459200"}}).to_string();
    let named = loose(&[(&base, &a), (&other, &b), (&side, title.as_bytes())]);
    assert_eq!(named.counts.undated, 1);
    assert_eq!(named.counts.ambiguous, 0);
    let edit = loose(&[
        ("Fotky Google/Album/x-modifié.jpg", &a),
        ("Fotky Google/Album/x.jpg.supple.json", SIDE),
        ("Fotky Google/Album/x.mp4", b"movie"),
    ]);
    let edited = edit.facts().next().unwrap();
    assert!(edited.edited && !edited.favorite);
    assert_eq!(edit.counts.undated, 0);
}

#[test]
fn upload_time_and_xmp_creation_do_not_supply_a_camera_date() {
    let a = picture(1);
    let missing = loose(&[
        (IMAGE, &a),
        (JSON, br#"{"creationTime":{"timestamp":"1700000000"}}"#),
    ]);
    assert_eq!(missing.counts.undated, 1);
    let time = |provenance| CaptureTimeEvidence::ExactInstant {
        instant: "2021-02-01T00:01:00Z".into(),
        recorded_offset_seconds: Some(-3600),
        precision: solstone_folder_sync::photo_contract::CaptureTimePrecision::Second,
        provenance,
    };
    assert_eq!(
        camera_time(time(CaptureTimeProvenance::EmbeddedXmp)),
        CaptureTimeEvidence::Missing
    );
    let camera = time(CaptureTimeProvenance::EmbeddedExif);
    assert_eq!(camera_time(camera.clone()), camera);
    let side = Companion::parse(SIDE).unwrap().unwrap();
    assert!(
        matches!(side.time(&camera),CaptureTimeEvidence::ExactInstant {instant,recorded_offset_seconds:Some(-3600),..} if instant=="2021-01-01T00:00:00Z")
    );
}

#[test]
fn render_rotates_and_removes_embedded_camera_metadata() {
    let mut jpeg = picture(110);
    // Little-endian TIFF orientation 6 (quarter turn clockwise).
    let mut body =
        b"Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0".to_vec();
    let mut app = vec![0xff, 0xe1];
    app.extend_from_slice(&((body.len() + 2) as u16).to_be_bytes());
    app.append(&mut body);
    jpeg.splice(2..2, app);
    let scan = loose(&[(IMAGE, &jpeg)]);
    let preview = scan
        .preview(scan.fingerprint(), 0, |_| Ok(jpeg.clone()), &|| false)
        .unwrap();
    let upright = image::load_from_memory(&preview.jpeg).unwrap();
    assert_eq!((upright.width(), upright.height()), (16, 32));
    assert!(!jpeg_has_metadata_segments(&preview.jpeg));
}

#[test]
fn limits_refuse_before_read_and_unsupported_stills_never_compete() {
    let mut scan = Scan::<()>::default();
    assert_eq!(
        scan.member(IMAGE, MAX_STILL + 1, (), |_| panic!()),
        Err(ScanError::Limit)
    );
    assert_eq!(
        scan.member(JSON, MAX_JSON + 1, (), |_| panic!()),
        Err(ScanError::Limit)
    );
    assert_eq!(
        scan.member(IMAGE, MAX_TOTAL, (), |_| panic!()),
        Err(ScanError::Limit)
    );
    let bytes = picture(200);
    let mix = loose(&[
        (IMAGE, &bytes),
        ("Google Foto/Album/y.heic", b"unsupported"),
        ("Keep/note.jpg", &bytes),
    ]);
    assert_eq!(mix.facts().len(), 1);
    assert_eq!(mix.counts.unsupported, 1);
    assert_eq!(mix.counts.duplicates, 0);
}
