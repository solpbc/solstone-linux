// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use std::io::Write;
use std::process::Stdio;

const ENTRY_VECTOR: &[u8] = include_bytes!("../testdata/transparency/canonical-entry.json");
const POINTER_VECTOR: &[u8] = include_bytes!("../testdata/transparency/canonical-latest.json");
const ENTRY_COMMENT: &str = include_str!("../testdata/transparency/entry-trusted-comment.txt");
const POINTER_COMMENT: &str = include_str!("../testdata/transparency/latest-trusted-comment.txt");

#[test]
fn transparency_schemas_are_digest_and_identity_pinned() {
    for (bytes, expected_len, expected_digest, expected_id) in [
        (
            TRANSPARENCY_ENTRY_SCHEMA_BYTES,
            2805,
            TRANSPARENCY_ENTRY_SCHEMA_SHA256,
            TRANSPARENCY_ENTRY_SCHEMA,
        ),
        (
            TRANSPARENCY_LATEST_SCHEMA_BYTES,
            1140,
            TRANSPARENCY_LATEST_SCHEMA_SHA256,
            TRANSPARENCY_LATEST_SCHEMA,
        ),
    ] {
        assert_eq!(bytes.len(), expected_len);
        assert_eq!(digest(bytes), expected_digest);
        let schema: Value = serde_json::from_slice(bytes).unwrap();
        assert_eq!(
            schema["$schema"],
            "https://json-schema.org/draft/2020-12/schema"
        );
        assert_eq!(schema["$id"], expected_id);
    }
}

#[test]
fn historical_vectors_match_their_digests() {
    assert_eq!(
        digest(ENTRY_VECTOR),
        "30fa37a5d4a1b254e695339b1b0dcaa7a481bb26cca92dfd888f8186f049599f"
    );
    assert_eq!(
        digest(POINTER_VECTOR),
        "598d1e2acd1765b6ab3bf7ebf915efe9077cb869ed6d67d39c4262de512d9061"
    );
}

#[test]
fn minisign_versions_are_pinned() {
    assert!(validate_minisign_version("minisign 0.11").is_ok());
    assert!(validate_minisign_version("minisign 0.12").is_ok());
    assert!(validate_minisign_version("minisign 0.10").is_err());
    assert!(validate_minisign_version("minisign 0.13").is_err());
}

#[test]
fn trusted_comment_rejects_a_changed_max_age() {
    let expected =
        "solpbc-advisory-mirror-v1 synced_commit=abc utc=2026-08-01T00:00:00Z max_age=86400";
    let signature = format!("trusted comment: {expected}\n");
    verify_trusted_comment(signature.as_bytes(), expected, "receipt").unwrap();
    let changed = signature.replace("max_age=86400", "max_age=86401");
    assert!(verify_trusted_comment(changed.as_bytes(), expected, "receipt").is_err());
}

fn run_with_input(command: &mut Command, input: &[u8]) -> std::process::Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.as_mut().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
#[ignore = "dedicated real-minisign host gate"]
fn real_minisign_sign_verify_and_reject_tamper() {
    let temp = tempfile::tempdir().unwrap();
    let public = temp.path().join("test.pub");
    let secret = temp.path().join("test.key");
    let message = temp.path().join("entry.json");
    let signature = temp.path().join("entry.json.minisig");
    fs::write(&message, ENTRY_VECTOR).unwrap();
    let generated = run_with_input(
        Command::new("minisign")
            .args(["-G", "-p"])
            .arg(&public)
            .arg("-s")
            .arg(&secret),
        b"test-passphrase\ntest-passphrase\n",
    );
    assert!(
        generated.status.success(),
        "{}",
        String::from_utf8_lossy(&generated.stderr)
    );
    let signed = run_with_input(
        Command::new("minisign")
            .args(["-S", "-s"])
            .arg(&secret)
            .arg("-m")
            .arg(&message)
            .arg("-x")
            .arg(&signature)
            .args(["-t", ENTRY_COMMENT.trim_end()]),
        b"test-passphrase\n",
    );
    assert!(
        signed.status.success(),
        "{}",
        String::from_utf8_lossy(&signed.stderr)
    );

    let bytes = fs::read(signature).unwrap();
    let verify = |payload: &[u8], signature: &[u8]| {
        verify_minisign_bytes(&message, &public, payload, signature, "test entry")
    };
    verify(ENTRY_VECTOR, &bytes).unwrap();
    verify_trusted_comment(&bytes, ENTRY_COMMENT.trim_end(), "entry").unwrap();
    assert!(verify_trusted_comment(&bytes, POINTER_COMMENT.trim_end(), "entry").is_err());

    let mut tampered = ENTRY_VECTOR.to_vec();
    tampered[0] ^= 1;
    assert!(verify(&tampered, &bytes).is_err());
    assert!(verify(ENTRY_VECTOR, &bytes[..bytes.len() / 2]).is_err());
}
