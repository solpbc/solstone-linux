#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Run from a Linux checkout with a client repository root as the argument."""

import argparse
import hashlib
from pathlib import Path
import subprocess
import tomllib

CRATE = "solstone-import-transfer"
ROOT = Path(__file__).resolve().parents[1]
LINTS_WORKSPACE = b"[lints]\nworkspace = true\n"
LINTS_STANDALONE = b'[lints.rust]\nunsafe_code = "forbid"\n'


def git(*args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=ROOT)


def _has_workspace_true(node: object) -> bool:
    if isinstance(node, dict):
        if node.get("workspace") is True:
            return True
        return any(_has_workspace_true(value) for value in node.values())
    if isinstance(node, list):
        return any(_has_workspace_true(item) for item in node)
    return False


def rewrite_standalone_manifest(
    manifest: bytes, package: str, parser: argparse.ArgumentParser
) -> bytes:
    """Rewrite a workspace crate Cargo.toml into a standalone manifest and assert zero workspace refs remain."""
    if LINTS_WORKSPACE not in manifest:
        parser.error(f"{package}/Cargo.toml is missing expected `[lints]\\nworkspace = true\\n` block")
    rewritten = manifest.replace(LINTS_WORKSPACE, LINTS_STANDALONE, 1)
    try:
        parsed = tomllib.loads(rewritten.decode("utf-8"))
    except (UnicodeDecodeError, tomllib.TOMLDecodeError) as exc:
        parser.error(f"{package}/Cargo.toml failed TOML validation after rewrite: {exc}")
    lints = parsed.get("lints")
    rust_lints = lints.get("rust") if isinstance(lints, dict) else None
    if not isinstance(rust_lints, dict) or rust_lints.get("unsafe_code") != "forbid":
        parser.error(f"{package}/Cargo.toml missing `[lints.rust] unsafe_code = \"forbid\"` after rewrite")
    if _has_workspace_true(parsed):
        parser.error(f"{package}/Cargo.toml still contains `workspace = true` after standalone rewrite")
    return rewritten


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("desktop", type=Path)
    parser.add_argument("--rev", default="HEAD")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--folder-eligibility", action="store_true")
    parser.add_argument("--notice-presentation", action="store_true")
    args = parser.parse_args()
    if args.folder_eligibility and args.notice_presentation:
        parser.error("choose one export")
    rev = git("rev-parse", "--verify", "--end-of-options", args.rev + "^{commit}").decode().strip()
    if args.notice_presentation:
        package = "solstone-notice-presentation"
        prefix = f"{rev}:crates/{package}"
        try:
            source_names = git("ls-tree", "-r", "--name-only", f"{prefix}/src").decode().splitlines()
            vector_names = git("ls-tree", "-r", "--name-only", f"{prefix}/vectors").decode().splitlines()
            manifest = git("show", f"{prefix}/Cargo.toml")
        except subprocess.CalledProcessError:
            parser.error(f"notice presentation is not in {rev}")
        if "lib.rs" not in source_names or "presentation.tsv" not in vector_names:
            parser.error(f"notice presentation is not in {rev}")
        files = {
            f"src/{name}": git("show", f"{prefix}/src/{name}") for name in source_names
        }
        files.update(
            {
                f"vectors/{name}": git("show", f"{prefix}/vectors/{name}")
                for name in vector_names
            }
        )
        files["LICENSE"] = git("show", f"{rev}:LICENSE")
        manifest = rewrite_standalone_manifest(manifest, package, parser)
        files["Cargo.toml"] = f"# From solpbc/solstone-linux {rev}\n".encode() + manifest
    elif args.folder_eligibility:
        package = "solstone-folder-eligibility"
        names = ["src/eligibility.rs"]
        if (args.desktop / "Rust").is_dir() or (args.desktop / "ImportArchive").is_dir():
            names.append("ffi/folder.h")
        files = {name: git("show", f"{rev}:crates/solstone-folder-sync/{name}") for name in names}
        files["linux.rev"] = f"{rev}\n".encode()
        files["LICENSE"] = git("show", f"{rev}:LICENSE")
    else:
        package = CRATE
        source = f"{rev}:crates/{CRATE}/src"
        files = {
            f"src/{name}": git("show", f"{source}/{name}")
            for name in git("ls-tree", "-r", "--name-only", source).decode().splitlines()
        }
        files["LICENSE"] = git("show", f"{rev}:LICENSE")
        manifest = git("show", f"{rev}:crates/{CRATE}/Cargo.toml")
        # A standalone copy has no Linux workspace. Keep the crate's own unsafe prohibition.
        manifest = rewrite_standalone_manifest(manifest, package, parser)
        files["Cargo.toml"] = f"# From solpbc/solstone-linux {rev}\n".encode() + manifest
    base = args.desktop
    if args.folder_eligibility and (base / "crates/folders-source").is_dir():
        # Windows checks that every source module stays in its workspace member.
        base = base / "crates/folders-source"
        if base.is_symlink() or base.parent.is_symlink():
            parser.error("expected a local folders-source crate")
    dest = base / "vendor" / package
    if not (args.desktop / "Makefile").is_file() or dest.is_symlink() or dest.parent.is_symlink():
        parser.error("expected a desktop checkout with a local vendor directory")
    for entry in dest.rglob("*"):
        if entry.is_symlink() or (entry.is_file() and entry.relative_to(dest).as_posix() not in files):
            parser.error(f"unexpected file, review before updating: {entry}")
    files["../" + package + ".sha256"] = "".join(
        f"{hashlib.sha256(data).hexdigest()}  {dest.relative_to(args.desktop).as_posix()}/{name}\n"
        for name, data in sorted(files.items())
    ).encode()
    for name, data in files.items():
        path = dest / name
        if path.is_symlink():
            parser.error(f"unexpected symlink: {path}")
        if args.check:
            if not path.is_file() or path.read_bytes() != data:
                parser.error(f"{path} differs from {rev}")
        else:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)


if __name__ == "__main__":
    main()
