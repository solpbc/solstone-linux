# SPDX-License-Identifier: AGPL-3.0-only
"""Generate the launcher for a single verified native engine and journal host.

Run with a runtime directory to add the libraries carried beside the engine."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess

HERE = Path(__file__).resolve().parent
# Libraries some stock desktops lack, by the Ubuntu package that holds each. They
# aren't part of the engine, so changing them doesn't rebuild it. The launchers
# use them only where the system has none.
CARRIED = {"libatomic.so.1": "libatomic1", "libenchant-2.so.2": "libenchant-2-2"}
CARRIED_FILES = ({f"fallback/{name}/{name}" for name in CARRIED}
                 | {f"licenses/{package}.copyright" for package in CARRIED.values()}
                 | {"licenses/sources-carried"})


def carry(root):
    """Copy the carried libraries, their notices and their sources into `root`."""
    triplet = subprocess.check_output(["dpkg-architecture", "-qDEB_HOST_MULTIARCH"], text=True).strip()
    copies = {f"fallback/{name}/{name}": Path("/usr/lib") / triplet / name for name in CARRIED}
    copies |= {f"licenses/{package}.copyright": Path("/usr/share/doc") / package / "copyright"
               for package in CARRIED.values()}
    for name, source in copies.items():
        (root / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, root / name)
        (root / name).chmod(0o644)
    versions = subprocess.check_output(
        ["dpkg-query", "-W", "-f=${source:Package} ${source:Version}\n", *sorted(CARRIED.values())], text=True)
    (root / "licenses/sources-carried").write_text(
        "Ubuntu source packages (archive.ubuntu.com or ports.ubuntu.com; apt-get source name=version):\n" + versions)


def launcher(root):
    inventory = json.loads((root / "runtime.json").read_bytes())
    hashes = inventory["files"].copy()
    for name in ("runtime.json", "bin/journal", *CARRIED_FILES):
        hashes[name] = hashlib.sha256((root / name).read_bytes()).hexdigest()
    lines = []
    for name, digest in sorted(hashes.items()):
        if not name.isascii() or any(ch not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._/@" for ch in name):
            raise ValueError("invalid runtime filename")
        lines.append(f"{digest}  {name}")
    epoch = int((HERE / "engine/security-generation").read_text())
    if not 0 < epoch <= 2**31 - 1:
        raise ValueError("invalid security generation")
    template = (HERE / "launch").read_text()
    return template.replace("@JOURNAL_DIGESTS@", "\n".join(lines)).replace("@SECURITY_GENERATION@", str(epoch))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path, help="the staged opt/solstone-webkit")
    carry(parser.parse_args().root)
