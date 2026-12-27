# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
"""Generate the tile window launcher, bound to one verified engine and helper."""
import argparse
import hashlib
import importlib.util
import json
import os
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("journal_release", HERE.parent / "journal-viewer/release.py")
journal_release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(journal_release)
TILE_FILES = ("runtime.json", "bin/tile", "tile/libsol_block_primary.so", "tile/nsswitch.conf",
              *journal_release.CARRIED_FILES)
NAME_CHARS = set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._/@")

# Wayland sessions open tiles only once the primary-selection measurement on
# Wayland shows no leak through the PRIMARY guard. X11 is unaffected.
WAYLAND_QUALIFIED = 0


def binding(root):
    """The text the launcher is built around: the engine's security
    generation, the Wayland switch and every runtime file's digest."""
    inventory = json.loads((root / "runtime.json").read_bytes())
    hashes = inventory["files"].copy()
    for name in TILE_FILES:
        hashes[name] = hashlib.sha256((root / name).read_bytes()).hexdigest()
    lines = []
    for name, digest in sorted(hashes.items()):
        if (not name.isascii() or any(ch not in NAME_CHARS for ch in name)
                or name.startswith("/") or ".." in name.split("/")):
            raise ValueError("invalid runtime filename")
        lines.append(f"{digest}  {name}\n")
    epoch = int((HERE.parent / "journal-viewer/engine/security-generation").read_text())
    if not 0 < epoch <= 2**31 - 1:
        raise ValueError("invalid security generation")
    return f"generation={epoch}\nwayland={WAYLAND_QUALIFIED}\n" + "".join(lines)


def launcher(root):
    """Compile the launcher bound to `root`'s files. Returns the program."""
    text = binding(root)
    define = " \\\n".join(
        '"' + line.replace("\n", "\\n") + '"' for line in text.splitlines(keepends=True)
    )
    cc = os.environ.get("CC", "cc")
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        (tmp / "launch_binding.h").write_text("#define SOLSTONE_TILE_BINDING \\\n" + define + "\n")
        out = tmp / "solstone-linux-tile"
        subprocess.run(
            [cc, "-O2", "-Wall", "-Wextra", "-Werror", "-fstack-protector-strong",
             "-D_FORTIFY_SOURCE=2", "-fPIE", "-pie", "-Wl,-z,relro,-z,now",
             "-I", str(tmp), str(HERE / "launch.c"), "-o", str(out)],
            check=True,
        )
        program = out.read_bytes()
    if text.encode() not in program:
        raise ValueError("the launcher does not carry its binding")
    return program


def bound_to(program, root):
    """Whether `program` is a launcher built for `root`'s files."""
    return program[:4] == b"\x7fELF" and binding(root).encode() in program


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path, help="the package root holding opt/solstone-webkit")
    stage = parser.parse_args().stage
    out = stage / "usr/bin/solstone-linux-tile"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_bytes(launcher(stage / "opt/solstone-webkit"))
    out.chmod(0o755)
