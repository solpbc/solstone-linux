// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

//! Generate compile-time catalog contract metadata from `i18n/catalog/meta/*.json`.
//!
//! This build script is transitional until a future catalog compiler refresh
//! emits `const` contract descriptors directly in the generated Rust module.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

mod meta_parser {
    include!("src/meta_parser.rs");
}

fn main() {
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"));
    let meta_dir = manifest_dir.join("../../i18n/catalog/meta");
    println!("cargo:rerun-if-changed={}", meta_dir.display());

    let (files, contracts) = meta_parser::load_linux_contracts(&meta_dir).unwrap_or_else(|err| {
        panic!("failed to build solstone-i18n compile-time contracts: {err}")
    });

    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
    }

    let mut out = String::new();
    for (id, args) in &contracts {
        assert!(
            !id.is_empty() && !id.bytes().any(|b| matches!(b, b'\t' | b'\n' | b'\r')),
            "invalid message id for contracts.tsv: {id:?}"
        );
        out.push_str(id);
        if !args.is_empty() {
            out.push('\t');
            for (idx, (arg_name, variant)) in args.iter().enumerate() {
                assert!(
                    !arg_name.is_empty()
                        && !arg_name
                            .bytes()
                            .any(|b| matches!(b, b'\t' | b'\n' | b'\r' | b':' | b',')),
                    "invalid argument name {arg_name:?} in message {id:?}"
                );
                let tag = match *variant {
                    "String" => 's',
                    "Cardinal" => 'c',
                    "Integer" => 'i',
                    "Boolean" => 'b',
                    other => panic!("unsupported ArgKind variant {other:?} in message {id:?}"),
                };
                if idx > 0 {
                    out.push(',');
                }
                let _ = write!(out, "{arg_name}:{tag}");
            }
        }
        out.push('\n');
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set"));
    fs::write(out_dir.join("contracts.tsv"), out).expect("write OUT_DIR/contracts.tsv");
}
