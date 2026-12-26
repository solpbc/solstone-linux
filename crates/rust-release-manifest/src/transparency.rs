// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

pub const TRANSPARENCY_ENTRY_SCHEMA: &str =
    "https://solpbc.org/schemas/transparency-ledger-entry/v1.json";
pub const TRANSPARENCY_LATEST_SCHEMA: &str =
    "https://solpbc.org/schemas/transparency-latest/v1.json";
pub const TRANSPARENCY_ENTRY_SCHEMA_SHA256: &str =
    "b4889cc7195e13a32a76041349103c3829b19a363d49f27e0df62cbf65fb9476";
pub const TRANSPARENCY_LATEST_SCHEMA_SHA256: &str =
    "46e655f17170105f73c5f1183e976d2100198bbeb16818d2e666bd6e4630b9a2";
pub const TRANSPARENCY_ENTRY_SCHEMA_BYTES: &[u8] = include_bytes!(
    "../../../vendor/transparency-ledger-entry/transparency-ledger-entry.schema.json"
);
pub const TRANSPARENCY_LATEST_SCHEMA_BYTES: &[u8] =
    include_bytes!("../../../vendor/transparency-latest/transparency-latest.schema.json");
pub const TRANSPARENCY_HEAD_LOG: &str = "transparency-head-log.jsonl";

pub fn publish_transparency(_release_dir: &Path) -> Result<()> {
    Err(retired_publisher())
}

pub fn resign_transparency_pointer() -> Result<()> {
    Err(retired_publisher())
}

fn retired_publisher() -> Error {
    Error::new(
        "the v1 transparency publisher is retired\nrepair: use the external v2 release process described in RELEASING.md",
    )
}

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn create(parent: &Path, prefix: &str) -> Result<Self> {
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = parent.join(format!(".{prefix}-{}-{sequence}", std::process::id()));
        fs::create_dir(&path).map_err(|error| {
            transparency_error(
                "retryable",
                format!("{prefix} temporary directory"),
                "new writable directory",
                error,
                "restore local staging permissions and retry the transparency command",
            )
        })?;
        Ok(Self(path))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) fn transparency_error(
    class: &str,
    thing: impl std::fmt::Display,
    expected: impl std::fmt::Display,
    actual: impl std::fmt::Display,
    repair: impl std::fmt::Display,
) -> Error {
    Error::new(format!(
        "{class}: {thing} mismatch: expected {expected}, actual {actual}\nrepair: {repair}"
    ))
}

fn display_error(error: impl std::fmt::Display) -> Error {
    transparency_error(
        "retryable",
        "transparency operation",
        "successful local or subprocess operation",
        error,
        "restore the configured tools and local staging permissions, then retry the transparency command",
    )
}

pub(crate) fn verify_minisign_bytes(
    root: &Path,
    public_key: &Path,
    message: &[u8],
    signature: &[u8],
    label: &str,
) -> Result<()> {
    let temporary_parent = root.parent().unwrap_or(root);
    let temporary = TemporaryDirectory::create(temporary_parent, "transparency-verify")?;
    let message_path = temporary.path().join("message.json");
    let signature_path = temporary.path().join("message.minisig");
    fs::write(&message_path, message).map_err(display_error)?;
    fs::write(&signature_path, signature).map_err(display_error)?;
    let status = Command::new("minisign")
        .args(["-V", "-q", "-p"])
        .arg(public_key)
        .arg("-m")
        .arg(&message_path)
        .arg("-x")
        .arg(&signature_path)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map_err(display_error)?;
    if !status.success() {
        return Err(transparency_error(
            "terminal",
            label,
            "valid minisign signature",
            "verification failure",
            "restore the object signed by the configured transparency public key",
        ));
    }
    Ok(())
}

pub(crate) fn verify_trusted_comment(signature: &[u8], expected: &str, label: &str) -> Result<()> {
    let text = std::str::from_utf8(signature).map_err(|_| {
        transparency_error(
            "terminal",
            label,
            "UTF-8 minisign signature",
            "invalid bytes",
            "restore the signed transparency object",
        )
    })?;
    let actual = text
        .lines()
        .find_map(|line| line.strip_prefix("trusted comment: "));
    if actual != Some(expected) {
        return Err(transparency_error(
            "terminal",
            label,
            expected,
            actual.unwrap_or("missing"),
            "restore the signature with the exact transparency trusted comment",
        ));
    }
    Ok(())
}

pub(crate) fn observed_version(program: &str, argument: &str) -> Result<String> {
    let output = Command::new(program).arg(argument).output().map_err(|_| {
        transparency_error(
            "retryable",
            "transparency tool",
            program,
            "missing",
            format!("install {program} and retry"),
        )
    })?;
    if !output.status.success() {
        return Err(transparency_error(
            "retryable",
            "transparency tool",
            program,
            "unavailable",
            format!("install {program} and retry"),
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

pub(crate) fn validate_minisign_version(minisign: &str) -> Result<()> {
    if minisign != "minisign 0.11" && minisign != "minisign 0.12" {
        return Err(transparency_error(
            "terminal",
            "minisign version",
            "minisign 0.11 or 0.12",
            minisign,
            "install minisign 0.12 and retry",
        ));
    }
    Ok(())
}
