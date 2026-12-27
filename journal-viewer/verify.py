#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Check a staged private engine against the release's reviewed native inventory."""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import platform
import re
import subprocess

from release import CARRIED_FILES, launcher

here = Path(__file__).resolve().parent
tiles = here.parent / "tile-viewer"
spec = importlib.util.spec_from_file_location("tile_release", tiles / "release.py")
tile_release = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tile_release)
TILE_PAYLOAD = {"bin/tile", "tile/libsol_block_primary.so", "tile/nsswitch.conf"}
# Every desktop we support has these, most of them because GTK 4 needs them. Any
# other library has to be bundled or listed in packaging/window-libraries.tsv.
EVERYWHERE = set("""
    ld-linux-x86-64.so.2 ld-linux-aarch64.so.1 libc.so.6 libm.so.6 libgcc_s.so.1 libstdc++.so.6
    libX11.so.6 libcairo.so.2 libdrm.so.2 libepoxy.so.0 libexpat.so.1 libfontconfig.so.1 libfreetype.so.6
    libgbm.so.1 libgcrypt.so.20 libgdk_pixbuf-2.0.so.0 libgio-2.0.so.0 libglib-2.0.so.0 libgmodule-2.0.so.0
    libgobject-2.0.so.0 libgstallocators-1.0.so.0 libgstapp-1.0.so.0 libgstaudio-1.0.so.0 libgstbase-1.0.so.0
    libgstfft-1.0.so.0 libgstpbutils-1.0.so.0 libgstreamer-1.0.so.0 libgsttag-1.0.so.0 libgstvideo-1.0.so.0
    libharfbuzz.so.0 liblcms2.so.2 liblzma.so.5 libpango-1.0.so.0 libpng16.so.16 libpulse.so.0 libseccomp.so.2
    libsqlite3.so.0 libsystemd.so.0 libtasn1.so.6 libwayland-client.so.0 libz.so.1
""".split())


def check_requirements(root):
    """Fail when a bundled program needs something a desktop may lack and nobody listed."""
    files = [path for path in root.rglob("*") if path.is_file() and path.read_bytes()[:4] == b"\x7fELF"]
    needed = set()
    for path in files:
        text = subprocess.check_output(["readelf", "-dW", path], text=True)
        needed |= set(re.findall(r"\(NEEDED\).*\[(.+)\]", text))
    rows = [line.split("\t") for line in (here.parent / "packaging/window-libraries.tsv").read_text().splitlines()
            if not line.startswith("#")]
    listed = {name for name, _, _ in rows}
    unknown = needed - {path.name for path in files} - EVERYWHERE - listed
    if unknown:
        raise SystemExit("a desktop may lack these libraries; bundle them or list them in "
                         "packaging/window-libraries.tsv: " + " ".join(sorted(unknown)))


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("stage", type=Path)
args = parser.parse_args()
pin = json.loads((here / "engine" / (platform.machine() + ".json")).read_bytes())
root = args.stage / "opt/solstone-webkit"
actual = json.loads((root / "runtime.json").read_bytes())
if actual != pin:
    raise SystemExit("private journal runtime version or inventory differs from the release pin")
if any(path.is_symlink() for path in root.rglob("*")):
    raise SystemExit("private journal payload holds a symbolic link")
paths = {str(path.relative_to(root)) for path in root.rglob("*") if not path.is_dir()}
if paths != set(pin["files"]) | {"runtime.json", "bin/journal"} | TILE_PAYLOAD | CARRIED_FILES:
    raise SystemExit("incomplete or unexpected private journal payload")
for name, expected in pin["files"].items():
    path = root / name
    if path.is_symlink() or hashlib.sha256(path.read_bytes()).hexdigest() != expected:
        raise SystemExit("private journal payload digest mismatch: " + name)
if (args.stage / "usr/bin/solstone-linux-journal").read_text() != launcher(root):
    raise SystemExit("journal launcher is not bound to this engine and host")
policy = args.stage / "usr/share/solstone-linux/apparmor/solstone-linux-journal"
if policy.read_bytes() != (here / "apparmor").read_bytes():
    raise SystemExit("journal profile differs from source")
if (root / "tile/nsswitch.conf").read_bytes() != (tiles / "nsswitch.conf").read_bytes():
    raise SystemExit("tile resolver configuration differs from source")
if not tile_release.bound_to((args.stage / "usr/bin/solstone-linux-tile").read_bytes(), root):
    raise SystemExit("tile launcher is not bound to this engine and tile window")
policy = args.stage / "usr/share/solstone-linux/apparmor/solstone-linux-tile"
if policy.read_bytes() != (tiles / "apparmor").read_bytes():
    raise SystemExit("tile profile differs from source")
check_requirements(root)
