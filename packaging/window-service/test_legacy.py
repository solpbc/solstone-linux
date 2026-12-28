# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

import unittest

import client
import legacy
import register


class FixedRoles(unittest.TestCase):
    def test_systemd_selects_an_immutable_layout(self):
        def files(version):
            return register.units(1001, 1002, 999, 988, version)

        for version in (254, 256):
            with self.assertRaises(ValueError):
                files(version)
        for role in ("tile", "journal"):
            name = f"solstone-window-1001-{role}@.service"
            self.assertIn("PrivatePIDs=yes", files(259)[name])
            unit = files(255)[name]
            self.assertNotIn("PrivatePIDs", unit)
            self.assertIn(f"activate255 {role} 1001 1002 999 988", unit)
            self.assertIn("NoNewPrivileges=yes", unit)
            self.assertIn("PrivateTmp=yes", unit)
            self.assertIn("RestrictSUIDSGID=yes", unit)
            self.assertEqual("PrivateNetwork=yes" in unit, role == "tile")
            self.assertEqual("ReadWritePaths=/home /run/user/1001" in unit, role == "journal")

    def test_private_mounts_for_each_role(self):
        for role in ("tile", "journal"):
            journal = role == "journal"
            outer = legacy.outer(role, "42", "1001")
            self.assertEqual(outer[0], "/usr/bin/bwrap")
            self.assertIn("/tmp/.X11-unix/X42", outer)
            self.assertIn("/sbin", outer)
            self.assertEqual("--unshare-net" in outer, not journal)
            for path in ("/home", "/run/user/1001", "/etc/resolv.conf"):
                self.assertEqual(path in outer, journal)
            for kind in ("web", "probe", "proxy"):
                if not journal and kind == "proxy":
                    with self.assertRaises(ValueError):
                        legacy.inner(kind, False, "42", "1001")
                    continue
                args = legacy.inner(kind, journal, "42", "1001")
                self.assertEqual(args[0], "/real-bwrap")
                for ns in ("pid", "ipc", "uts", "net"):
                    self.assertIn("--unshare-" + ns, args)
                self.assertNotIn("/home", args)
                self.assertNotIn("/etc/resolv.conf", args)
                self.assertEqual("/run/user/1001" in args, kind == "proxy")
                self.assertEqual("--bind" in args, kind == "proxy")
                if kind == "web" and journal:
                    i = args.index("/proxies")
                    self.assertEqual(args[i-2:i], ["--ro-bind", legacy.FILTERS])

    def test_unknown_or_extended_commands_are_refused(self):
        head = ["--args", "12", "--"]
        web = head + [client.WEB, "7", "15"]
        proxy = head + [client.PROXY, "--args=16"]
        self.assertEqual(client.operation(client.PROBE), "probe")
        self.assertEqual(client.operation(web), "web")
        self.assertEqual(client.operation(proxy), "proxy")
        for args in ([], web + ["more"], client.PROBE[:-1], proxy + ["extra"],
                     head + [client.WEB, "7", "-1"], head + [client.WEB, "1/2", "7"],
                     head + ["/tmp/viewer", "1", "7"], head + [client.PROXY, "--args="]):
            with self.assertRaises(ValueError):
                client.operation(args)

    def test_only_the_named_proxy_endpoint(self):
        def parse(args):
            return client.endpoint(args, b"bus-proxy-", b"bus")
        name = b"bus-proxy-A12BC4"
        path = client.RUNTIME + name
        dest = client.RUNTIME + b"bus"
        self.assertEqual(parse([]), b"")
        self.assertEqual(parse([b"--ro-bind", path, dest]), name)
        for args in ([dest], [b"--bind", path, dest], [b"--ro-bind", path, b"/other"],
                     [b"--ro-bind", path, dest, path], [b"--ro-bind", path+b"/more", dest]):
            with self.assertRaises(ValueError):
                parse(args)


if __name__ == "__main__":
    unittest.main()
