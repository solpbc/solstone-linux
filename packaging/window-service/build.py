#!/usr/bin/python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Build and check the service package without installing or running it."""
import io
import os
from pathlib import Path
import re
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
BASE = Path("usr/lib/solstone-windows/v1")
ARCHES = {"x86_64": ("amd64", 62), "aarch64": ("arm64", 183)}
LIMIT = 16 * 1024 * 1024
# Increment for a changed service recut at the same desktop version. Neither
# the authentication protocol nor the engine generation is a package version.
REVISION = 1


def native(path, machine):
    data = path.read_bytes()
    if (len(data) < 64 or data[:7] != b"\x7fELF\x02\x01\x01"
            or int.from_bytes(data[16:18], "little") != 3
            or int.from_bytes(data[18:20], "little") != machine):
        raise ValueError(f"wrong service executable format: {path}")
    return data


def inventory(binary, worker, target, version):
    arch, machine = ARCHES[target]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version):
        raise ValueError("invalid desktop version")
    # Use the desktop package's published contact. The Ubuntu builder uses
    # Python 3.10, so require its single literal maintainer field.
    manifest = HERE.parents[1] / "crates/solstone-linux/Cargo.toml"
    maintainer, = re.findall(r'^maintainer = "([^"\r\n]+)"$', manifest.read_text(), re.M)
    control = f"""Package: solstone-window-service
Version: {version}-{REVISION}
Architecture: {arch}
Maintainer: {maintainer}
Section: utils
Priority: optional
Depends: systemd, python3, util-linux, bubblewrap, xdg-dbus-proxy
Description: start isolated solstone windows for registered linux accounts
"""
    meta = {Path("control"): (0o644, control.encode())}
    for script in ("postinst", "prerm", "postrm"):
        meta[Path(script)] = (0o755, (HERE / script).read_bytes())
    data = {
        BASE / "service": (0o755, native(binary, machine)),
        BASE / "worker": (0o755, native(worker, machine)),
        BASE / "client": (0o755, (HERE / "client.py").read_bytes()),
    }
    if data[BASE / "service"] == data[BASE / "worker"]:
        raise ValueError("service and worker must be distinct")
    for file in ("register.py", "legacy.py", "template", "template255", "socket", "sysusers.conf"):
        data[BASE / file] = (0o644, (HERE / file).read_bytes())
    for kind in ("root", "journal"):
        target = BASE / kind
        for directory in ("opt/solstone-webkit", "run", "tmp", "dev", "proc",
                          "sys", "etc/fonts", "var", "usr", "home", "root"):
            data[target / directory] = (0o755, None)
        for leaf in ("passwd", "group", "nsswitch.conf", "ld.so.cache"):
            data[target / "etc" / leaf] = (0o644, b"")
        if kind == "journal":
            data[target / "etc/ssl"] = (0o755, None)
            for leaf in ("hosts", "resolv.conf", "machine-id"):
                data[target / "etc" / leaf] = (0o644, b"")
        for name in ("lib", "bin", "sbin", "lib64"):
            if name != "lib64" or arch == "amd64":
                data[target / name] = (0o777, "usr/" + name)
        data[target / "var/run"] = (0o777, "/run")
        data[target / "var/tmp"] = (0o777, "/tmp")
    for items in (meta, data):
        for item in list(items):
            for parent in item.parents:
                items.setdefault(parent, (0o755, None))
    return meta, data


def verify(raw, expected):
    remaining = expected.copy()
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:") as archive:
        for member in archive:
            name = Path(member.name)
            if name not in remaining:
                raise ValueError(f"extra or repeated member {name}")
            mode, value = remaining.pop(name)
            if member.mode != mode or member.uid or member.gid:
                raise ValueError(f"incorrect permissions on {name}")
            if value is None:
                valid = member.isdir()
            elif isinstance(value, str):
                valid = member.issym() and member.linkname == value
            else:
                valid = member.isfile() and archive.extractfile(member).read() == value
            if not valid:
                raise ValueError(f"incorrect member {name}")
    if remaining:
        raise ValueError(f"missing members: {list(remaining)}")


def build(binary, worker, output, target, version):
    if ARCHES[target][0] != subprocess.check_output(["dpkg", "--print-architecture"], text=True).strip():
        raise ValueError("native builds only")
    meta, data = inventory(binary, worker, target, version)
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        for parent, items in ((root, data), (root / "DEBIAN", meta)):
            for name, (mode, value) in sorted(items.items()):
                path = parent / name
                if value is None:
                    path.mkdir(exist_ok=True)
                elif isinstance(value, str):
                    path.symlink_to(value)
                    continue
                else:
                    path.write_bytes(value)
                path.chmod(mode)
        output.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["dpkg-deb", "--root-owner-group", "-Zxz", "--build", root, output],
                       env=dict(os.environ, SOURCE_DATE_EPOCH="0"), check=True)
        output.chmod(0o644)
        if not 0 < output.stat().st_size <= LIMIT:
            raise ValueError("service package exceeds setup limit")
        for flag, items in (("--ctrl-tarfile", meta), ("--fsys-tarfile", data)):
            verify(subprocess.check_output(["dpkg-deb", flag, output]), items)


if __name__ == "__main__":
    build(*map(Path, sys.argv[1:4]), *sys.argv[4:])
