# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
"""Generate the tile window launcher, bound to one verified engine and helper."""
import argparse
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
TILE_FILES = ("runtime.json", "bin/tile", "tile/libsol_block_primary.so", "tile/nsswitch.conf")
NAME_CHARS = set("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._/@")

# Wayland sessions open tiles only once the primary-selection measurement on
# Wayland shows no leak through the PRIMARY guard. X11 is unaffected.
WAYLAND_QUALIFIED = 0


def launcher(root):
    inventory = json.loads((root / "runtime.json").read_bytes())
    hashes = inventory["files"].copy()
    for name in TILE_FILES:
        hashes[name] = hashlib.sha256((root / name).read_bytes()).hexdigest()
    lines = []
    for name, digest in sorted(hashes.items()):
        if not name.isascii() or any(ch not in NAME_CHARS for ch in name):
            raise ValueError("invalid runtime filename")
        lines.append(f"{digest}  {name}")
    epoch = int((HERE.parent / "journal-viewer/engine/security-generation").read_text())
    if not 0 < epoch <= 2**31 - 1:
        raise ValueError("invalid security generation")
    template = (HERE / "launch").read_text()
    return (
        template.replace("@TILE_DIGESTS@", "\n".join(lines))
        .replace("@SECURITY_GENERATION@", str(epoch))
        .replace("@WAYLAND_QUALIFIED@", str(WAYLAND_QUALIFIED))
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage", type=Path, help="the package root holding opt/solstone-webkit")
    stage = parser.parse_args().stage
    out = stage / "usr/bin/solstone-linux-tile"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(launcher(stage / "opt/solstone-webkit"))
    out.chmod(0o755)
