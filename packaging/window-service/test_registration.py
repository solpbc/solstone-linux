# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import register


class Registration(unittest.TestCase):
    def test_interruption_and_retry_are_account_specific(self):
        with tempfile.TemporaryDirectory() as root, patch.object(register, "STATE", Path(root)), \
                patch.object(register, "UNITS", Path(root)), patch.object(register, "systemctl") as ctl:
            directory = Path(root) / "1001"
            directory.mkdir(mode=0o700)
            record = directory / "account"
            marker = Path(root) / "1001.ready"
            other = Path(root) / "1002.ready"
            other.touch()
            for cutoff in register.sockets("1001"):
                def interrupt(*args):
                    if args == ("is-active", "--quiet", cutoff):
                        raise KeyboardInterrupt
                ctl.side_effect = interrupt
                with self.assertRaises(KeyboardInterrupt):
                    register.publish(directory, record, "owner", False, {})
                self.assertFalse(marker.exists())
                self.assertFalse(record.exists())
            ctl.side_effect = None
            register.publish(directory, record, "owner", False, {})
            self.assertEqual(marker.read_bytes(), b"")
            self.assertEqual(record.stat().st_mode & 0o777, 0o600)
            ctl.side_effect = RuntimeError
            with self.assertRaises(RuntimeError):
                register.publish(directory, record, "owner", True, {})
            self.assertTrue(marker.exists())
            ctl.side_effect = None
            register.remove(directory)
            self.assertFalse(marker.exists())
            self.assertTrue(other.exists())

    def test_local_initiator_only(self):
        row = "owner:x:1001:1002::/home/owner:/bin/bash"
        self.assertEqual(register.owner("1001", row), (1001, 1002, "owner"))
        for uid in ("", "0", "0999", "1002", "1001\n", "1001/other"):
            with self.assertRaises(ValueError):
                register.owner(uid, row)
        for wrong in ("", row + "\n" + row, row.replace("1002", "0"),
                      row.replace("bin/bash", "bin/false")):
            with self.assertRaises(ValueError):
                register.owner("1001", wrong)

    def test_registration_cannot_redirect_another_role(self):
        files = register.units(1001, 1002, 999, 988, 259)
        for name in register.sockets(1001):
            self.assertIn("SocketMode=0600", files[name])
            self.assertIn("SocketUser=1001", files[name])
            self.assertIn("WantedBy=sockets.target", files[name])
        tile = files["solstone-window-1001-tile@.service"]
        journal = files["solstone-window-1001-journal@.service"]
        self.assertIn("PrivateNetwork=yes", tile)
        self.assertNotIn("/home", tile)
        self.assertNotIn("/run/user", tile)
        self.assertIn("BindPaths=/home /run/user/1001", journal)
        for role, text in (("tile", tile), ("journal", journal)):
            self.assertIn(f"activate {role} 1001 1002 999 988", text)
            self.assertIn("NoNewPrivileges=yes", text)
            self.assertNotIn("RuntimeMaxSec", text)


if __name__ == "__main__":
    unittest.main()
