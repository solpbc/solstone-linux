# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

import io
from pathlib import Path
import tarfile
import unittest
from unittest.mock import Mock

import build


def fixture(entries):
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w") as tar:
        for path, (mode, data) in entries:
            info = tarfile.TarInfo(str(path))
            info.mode = mode
            if isinstance(data, str):
                info.type = tarfile.SYMTYPE
                info.linkname = data
            elif data is None:
                info.type = tarfile.DIRTYPE
            else:
                info.size = len(data)
            tar.addfile(info, io.BytesIO(data) if isinstance(data, bytes) else None)
    return out.getvalue()


class ServicePackage(unittest.TestCase):
    def test_control_and_native_payload(self):
        def binary(machine, name):
            header = bytes.fromhex("7f454c46020101") + bytes(9) + bytes([3, 0, machine, 0])
            result = Mock()
            result.read_bytes.return_value = header.ljust(64, bytes(1)) + name
            return result

        for target, (arch, machine) in build.ARCHES.items():
            service = binary(machine, b"service")
            worker = binary(machine, b"worker")
            meta, inventory = build.inventory(service, worker, target, "2.0.123")
            control = meta[Path("control")][1]
            self.assertIn(f"Version: 2.0.123-1\nArchitecture: {arch}\n".encode(), control)
            self.assertEqual(set(meta), set(map(Path, [".", "control", "postinst", "prerm", "postrm"])))
            for kind in ("journal", "root"):
                self.assertEqual(build.BASE / kind / "lib64" in inventory, arch == "amd64")
            with self.assertRaises(ValueError):
                build.inventory(service, binary(0, b"other"), target, "2.0.123")
            with self.assertRaises(ValueError):
                build.inventory(service, worker, target, "2.0.123\nField: value")
            for items in (meta, inventory):
                build.verify(fixture(items.items()), items)
                entries = list(items.items())
                for bad in (entries[1:], entries + [entries[-1]], entries + [(Path("extra"), (0o755, b""))]):
                    with self.assertRaises(ValueError):
                        build.verify(fixture(bad), items)
            changes = {
                "service": inventory[build.BASE / "worker"],
                "worker": inventory[build.BASE / "service"],
                "journal/bin": (0o777, "/other"),
                "template": (0o666, inventory[build.BASE / "template"][1]),
            }
            for name, item in changes.items():
                with self.assertRaises(ValueError):
                    build.verify(fixture((inventory | {build.BASE / name: item}).items()), inventory)


if __name__ == "__main__":
    unittest.main()
