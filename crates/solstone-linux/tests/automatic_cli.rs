// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#![cfg(feature = "full-tests")]

use std::process::Command;

#[test]
fn refuse_unowned_updates_without_startup_or_private_output() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_solstone-linux"))
            .env_clear()
            .env("HOME", dir.path())
            .arg("update")
            .args(args)
            .output()
            .unwrap()
    };
    let help = run(&["--help"]);
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("--automatic"));
    for name in [
        "--restore",
        "--fresh",
        "--unattended",
        "--verify-",
        "--commit-offer",
    ] {
        assert!(!help.contains(name));
    }
    for action in ["on", "off", "status"] {
        let result = run(&["--automatic", action, "--json"]);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stderr.is_empty());
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap(),
            serde_json::json!({"success":false,"status":"unavailable"})
        );
    }
    for args in [
        &[
            "--verify-trust",
            "--trust",
            "/private",
            "--state-dir",
            "/other",
        ][..],
        &["--unattended"],
        &["--verify-target", "--file", "/private"],
        &[
            "--verify-minisig",
            "--pubkey",
            "invalid",
            "--file",
            "/private",
            "--sig",
            "s",
        ],
    ] {
        let result = run(args);
        assert!(!result.status.success());
        assert!(result.stderr.is_empty() && result.stdout.is_empty());
    }
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}
