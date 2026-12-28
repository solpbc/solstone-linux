// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

use super::*;
use minisign::KeyPair;
use serde_json::{Value, json};
use std::io::Cursor;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

const VERSION: &str = "2.0.90";

struct Fixture {
    root: TempDir,
    pair: KeyPair,
    catalog: Value,
    wrapper: PathBuf,
    proof: PathBuf,
}

impl Fixture {
    fn new(marker: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let version = format!("{VERSION}-aaaaaaaaaaaa");
        let name = format!("solstone-linux-{VERSION}-linux-{ARCH}");
        let wrapper = root.path().join(&version).join(&name);
        let mut entries = vec![];
        let mut add = |path: &str, data: &[u8]| {
            let dest = wrapper.join(path);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(dest, data).unwrap();
            entries.push(
                json!({"path":format!("{name}/{path}"),"kind":"file","size":data.len(),
                "sha256":format!("{:x}", Sha256::digest(data))}),
            );
        };
        add(
            LAUNCHER,
            format!("#!/bin/sh\n{marker}\nexit 0\n").as_bytes(),
        );
        for name in EXECUTABLES.iter().chain(REQUIRED).rev() {
            add(&format!("{RUNTIME}{name}"), name.as_bytes());
        }
        add(
            &format!("{RUNTIME}share/locale/sr@latin/example"),
            b"sample",
        );
        add("bin/solstone-linux", b"not staged");
        add(setup::PACKAGE, b"original package");
        let tree = json!({"native_target":format!("linux-{ARCH}"),"sha256":"a".repeat(64),"archive_inventory":entries});
        let catalog = json!({"schema_version":2,"lane":"release","version":"2.0.124-r1",
            "components":{"desktop":{"version":VERSION,"arches":{(ARCH):{"tree":tree}}}}});
        let proof = root.path().join(format!(".{version}.windows"));
        let f = Self {
            root,
            pair: KeyPair::generate_unencrypted_keypair().unwrap(),
            catalog,
            wrapper,
            proof,
        };
        f.sign();
        f
    }

    fn sign(&self) {
        let mut bytes = serde_json::to_vec(&self.catalog).unwrap();
        bytes.extend(b"\n");
        let signature = minisign::sign(
            Some(&self.pair.pk),
            &self.pair.sk,
            Cursor::new(&bytes),
            None,
            None,
        )
        .unwrap()
        .to_string();
        let mut proof = format!("{}\n{signature}", signature.len()).into_bytes();
        proof.extend(bytes);
        fs::write(&self.proof, proof).unwrap();
    }

    fn transfer(&self) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        transmit(&self.wrapper, &mut bytes, &self.pair.pk)?;
        Ok(bytes)
    }
}

fn marker() -> String {
    format!("# solstone-window-service=1 generation={}", FLOOR.trim())
}

struct Short<'a>(&'a [u8]);
impl Read for Short<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = buf.len().min(7);
        self.0.read(&mut buf[..len])
    }
}

#[test]
fn verified_copy_survives_replacement_and_is_removed_on_drop() {
    let mut f = Fixture::new(&marker());
    let parent = tempfile::tempdir().unwrap();
    symlink("old-version", f.root.path().join("current")).unwrap();
    let first = f.transfer().unwrap();
    f.catalog["version"] = json!("2.0.124-r2");
    f.sign();
    let second = f.transfer().unwrap();
    assert_ne!(first, second);
    fs::write(f.wrapper.join(RUNTIME).join("bin/journal"), b"changed!!!!").unwrap();
    for bytes in [second, first] {
        let staged = stage(&mut Short(&bytes), parent.path(), &f.pair.pk).unwrap();
        assert_eq!(staged.generation.to_string(), FLOOR.trim());
        assert_eq!(staged.version_dir, format!("{VERSION}-aaaaaaaaaaaa"));
        assert_eq!(
            staged.path().metadata().unwrap().permissions().mode() & 0o777,
            0o755
        );
        for file in EXECUTABLES.iter().chain(REQUIRED) {
            let path = staged.path().join(file);
            assert_eq!(fs::read(&path).unwrap(), file.as_bytes());
            let mode = if EXECUTABLES.contains(file) {
                0o555
            } else {
                0o444
            };
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, mode);
        }
        assert!(!staged.path().join("bin/solstone-linux").exists());
        assert!(!staged.path().join(LAUNCHER).exists());
        drop(staged);
        assert_eq!(parent.path().read_dir().unwrap().count(), 0);
    }
}

#[test]
fn authentication_truncation_and_extra_data_fail_closed() {
    let f = Fixture::new(&marker());
    let parent = tempfile::tempdir().unwrap();
    let bytes = f.transfer().unwrap();
    assert!(receive(&mut bytes.as_slice(), parent.path()).is_err());
    let check = |mut data: &[u8]| {
        assert!(stage(&mut data, parent.path(), &f.pair.pk).is_err());
        assert_eq!(parent.path().read_dir().unwrap().count(), 0);
    };
    for cut in [0, 3, 4, 7, bytes.len() - 1] {
        check(&bytes[..cut]);
    }
    for at in [
        0,
        3,
        4,
        90,
        fs::metadata(&f.proof).unwrap().len() as usize,
        bytes.len() - 1,
    ] {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        check(&changed);
    }
    let mut extra = bytes;
    extra.push(0);
    check(&extra);
    fs::write(f.wrapper.join(RUNTIME).join("bin/tile"), b"changed!").unwrap();
    check(&f.transfer().unwrap());
    for frame in [
        b"0\n".as_slice(),
        b"012\n",
        b"123456\n",
        b"16385\n",
        b"+1\na",
        b"1\na",
    ] {
        assert!(inventory(frame, &f.pair.pk).is_err());
    }
}

#[test]
fn old_or_ambiguous_launchers_are_ineligible() {
    for bad in [
        "",
        "# solstone-window-service=2 generation=9",
        "# solstone-window-service=1 generation=2",
        "# solstone-window-service=1 generation=2147483648",
        &format!("{}\n{}", marker(), marker()),
    ] {
        let f = Fixture::new(bad);
        let parent = tempfile::tempdir().unwrap();
        assert!(
            stage(
                &mut f.transfer().unwrap().as_slice(),
                parent.path(),
                &f.pair.pk
            )
            .is_err()
        );
        assert_eq!(parent.path().read_dir().unwrap().count(), 0);
    }
}

#[test]
fn reject_unexpected_signed_layouts() {
    let mut f = Fixture::new(&marker());
    let original = f.catalog.clone();
    for case in 0..14 {
        f.catalog = original.clone();
        let tree = &mut f.catalog["components"]["desktop"]["arches"][ARCH]["tree"];
        let entries = tree["archive_inventory"].as_array_mut().unwrap();
        match case {
            0 => entries[1]["kind"] = json!("link"),
            1 => entries[1]["size"] = json!(MAX_RUNTIME + 1),
            2 => entries.push(entries[1].clone()),
            3 => entries[1]["sha256"] = json!("bogus"),
            4 => {
                entries[1]["path"] = json!(format!(
                    "solstone-linux-{VERSION}-linux-{ARCH}/{RUNTIME}../bad"
                ))
            }
            5 => {
                entries.remove(1);
            }
            6 => tree["native_target"] = json!("other"),
            7 => tree["sha256"] = json!("b".repeat(64)),
            8 => f.catalog["lane"] = json!("test"),
            9 => {
                let mut dir = entries[1].clone();
                dir["kind"] = json!("dir");
                dir["size"] = json!(0);
                dir["sha256"] = Value::Null;
                entries.push(dir);
            }
            10 => {
                let mut file = entries[1].clone();
                file["path"] = json!(format!(
                    "solstone-linux-{VERSION}-linux-{ARCH}/{RUNTIME}bin"
                ));
                entries.push(file);
            }
            11 => entries[0]["size"] = json!(1024 * 1024 + 1),
            12 => {
                for i in 0..MAX_FILES {
                    let mut file = entries[1].clone();
                    file["path"] = json!(format!(
                        "solstone-linux-{VERSION}-linux-{ARCH}/{RUNTIME}share/{i}"
                    ));
                    entries.push(file);
                }
            }
            _ => f.catalog["schema_version"] = json!(1),
        }
        f.sign();
        assert!(f.transfer().is_err(), "case {case}");
    }
}

#[test]
fn sender_refuses_links_in_the_tree_or_proof() {
    let f = Fixture::new(&marker());
    let lib = f.wrapper.join(RUNTIME).join("lib");
    fs::rename(&lib, lib.with_extension("other")).unwrap();
    symlink("lib.other", &lib).unwrap();
    assert!(f.transfer().is_err());
    fs::remove_file(&lib).unwrap();
    fs::rename(lib.with_extension("other"), lib).unwrap();
    assert!(f.transfer().is_ok());
    let moved = f.root.path().join("moved");
    fs::rename(&f.proof, &moved).unwrap();
    symlink(moved, &f.proof).unwrap();
    assert!(f.transfer().is_err());
}

#[test]
fn sender_reports_a_disconnected_peer() {
    let f = Fixture::new(&marker());
    let mut short = vec![0; f.transfer().unwrap().len() - 1];
    let err = transmit(&f.wrapper, &mut short.as_mut_slice(), &f.pair.pk).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::WriteZero);
}

#[test]
fn prepared_input_is_immutable_and_independent_of_the_window_runtime() {
    let f = Fixture::new(&marker());
    let prepare = || setup::Setup::from_tree(&f.wrapper, &f.pair.pk, 1001);
    let mut ready = prepare().unwrap();
    let path = f.wrapper.join(setup::PACKAGE);
    let before = f.transfer().unwrap();
    fs::write(&path, b"replaced package").unwrap();
    assert!(prepare().is_err());
    assert!(ready.package.write_all(b"other").is_err());
    assert!(ready.package.set_len(0).is_err());
    assert!(ready.package.set_len(100).is_err());
    let mut data = Vec::new();
    ready.package.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"original package");
    fs::write(&path, b"original package!").unwrap();
    assert!(prepare().is_err());
    let moved = f.root.path().join("copy");
    fs::write(&moved, b"original package").unwrap();
    fs::remove_file(&path).unwrap();
    assert!(prepare().is_err());
    let after = f.transfer().unwrap();
    assert_eq!(before, after);
    let staged = stage(&mut after.as_slice(), f.root.path(), &f.pair.pk).unwrap();
    assert!(!staged.path().join(setup::PACKAGE).exists());
    symlink(moved, path).unwrap();
    assert!(prepare().is_err());
}

#[test]
fn only_one_complete_authenticated_setup_file_is_eligible() {
    let mut f = Fixture::new(&marker());
    assert!(setup::Setup::prepare(&f.wrapper).is_err());
    let original = f.catalog.clone();
    for case in 0..6 {
        f.catalog = original.clone();
        let entries =
            f.catalog["components"]["desktop"]["arches"][ARCH]["tree"]["archive_inventory"]
                .as_array_mut()
                .unwrap();
        let item = entries.last().unwrap().clone();
        match case {
            0 => {
                entries.pop();
            }
            1 => entries.push(item),
            2 => entries.last_mut().unwrap()["kind"] = json!("dir"),
            3 => entries.last_mut().unwrap()["size"] = json!(16 * 1024 * 1024 + 1),
            4 => entries.last_mut().unwrap()["sha256"] = json!("a".repeat(64)),
            _ => entries.last_mut().unwrap()["size"] = json!(0),
        }
        f.sign();
        assert!(setup::Setup::from_tree(&f.wrapper, &f.pair.pk, 1001).is_err());
    }
    let f = Fixture::new("old launcher");
    assert!(setup::Setup::from_tree(&f.wrapper, &f.pair.pk, 1001).is_err());
    let f = Fixture::new(&marker());
    fs::write(f.wrapper.join(LAUNCHER), b"#!").unwrap();
    assert!(setup::Setup::from_tree(&f.wrapper, &f.pair.pk, 1001).is_err());
    fs::write(&f.proof, b"broken").unwrap();
    assert!(setup::Setup::from_tree(&f.wrapper, &f.pair.pk, 1001).is_err());
}
