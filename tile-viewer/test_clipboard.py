#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc
"""Exercise a packaged tile launcher in a private X server (Xvfb, xdotool, xclip)."""
import base64
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


PAGE = b"""<!doctype html><meta charset=utf-8>
<button style="position:fixed;inset:20%">Change color</button>
<input value="Selected">
<script type="module">
import {listen, sendData} from '/.well-known/web-tiles/data.js';
const field = document.querySelector("input");
const button = document.querySelector("button");
function report(step, results) {
    const value = field.value;
    const selected = value.slice(field.selectionStart, field.selectionEnd);
    requestAnimationFrame(() => requestAnimationFrame(() =>
        sendData({step, results, value, selected})));
}
function exercise(step) {
    field.focus();
    field.select();
    const results = [];
    for (const command of ["copy", "cut"]) {
        results.push(document.queryCommandSupported(command));
        for (const ui of [false, true])
            results.push(document.execCommand(command, ui));
    }
    report(step, results);
}
await listen();
button.onclick = () => {
    button.style.background = "green";
    exercise("click");
    field.oninput = e => report(e.inputType);
};
field.onkeyup = e => {
    if (e.key === 'c') report('copy');
};
exercise("load");
</script>"""


def encode(data):
    return base64.b64encode(data).decode()


def cid(data):
    return "01551220" + hashlib.sha256(data).hexdigest()


def clipboard(selection, expected):
    got = subprocess.check_output(["xclip", "-selection", selection, "-out"], timeout=5)
    print(selection, got, flush=True)
    if got != expected:
        raise AssertionError(f"{selection} was {got!r}, expected {expected!r}")


def report(child, step, value, selected=None):
    for line in child.stdout:
        if not line.startswith("data "):
            if line.startswith(("failed", "refused", "closed")):
                raise AssertionError(line)
            continue
        _, request, data = line.split()
        result = json.loads(base64.b64decode(data))
        print(result, flush=True)
        print(f"reply {request} ok bnVsbA==", file=child.stdin, flush=True)
        if result["step"] != step or (value is not None and result["value"] != value):
            raise AssertionError((step, result))
        if selected is not None and result["selected"] != selected:
            raise AssertionError(result)
        return result
    raise AssertionError(f"window exited before {step}")


def exercise(launcher):
    # Don't touch any selection outside the X server created by main().
    if not Path(os.environ["XAUTHORITY"]).parent.name.startswith("xvfb-run."):
        raise RuntimeError("expected a private Xvfb display")
    for name in ("primary", "clipboard"):
        subprocess.run(["xclip", "-selection", name, "-in"], input=name.encode(), check=True)
        clipboard(name, name.encode())
    with subprocess.Popen([launcher], text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
        try:
            print(f"title {encode(b'ClipboardTest')} {encode(b'Test')} {cid(b'manifest')}",
                  f"res Lw== dGV4dC9odG1s {cid(PAGE)} - {len(PAGE)}",
                  f"chunk {encode(PAGE)}", "show", sep="\n", file=child.stdin, flush=True)
            initial = report(child, "load", "Selected", "Selected")
            clipboard("primary", b"primary")
            clipboard("clipboard", b"clipboard")
            window = subprocess.check_output(
                ["xdotool", "search", "--onlyvisible", "--name", "^ClipboardTest$"], text=True
            ).strip()
            subprocess.run(["xdotool", "windowfocus", window, "mousemove", "--window", window,
                            "450", "350", "click", "1"], check=True)
            clicked = report(child, "click", None)
            clipboard("primary", b"primary")
            clipboard("clipboard", b"clipboard")
            for result in (initial, clicked):
                if (result["results"] != [False] * 6 or result["value"] != "Selected"
                        or result["selected"] != "Selected"):
                    raise AssertionError(result)
            for key, step, value in [("c", "copy", "Selected"), ("x", "deleteByCut", ""),
                                     ("v", "insertFromPaste", "Selected")]:
                if key == "x":
                    subprocess.run(["xclip", "-selection", "clipboard", "-in"], input=b"before cut", check=True)
                    clipboard("clipboard", b"before cut")
                subprocess.run(["xdotool", "key", "ctrl+" + key], check=True)
                report(child, step, value)
                clipboard("clipboard", b"Selected")
                clipboard("primary", b"primary")
            print("close", file=child.stdin, flush=True)
            if child.wait(timeout=10) != 0:
                raise AssertionError("window did not close cleanly")
        finally:
            if child.poll() is None:
                child.kill()


def check_floor(tile, floor, env):
    generation = Path(__file__).resolve().parents[1] / "journal-viewer/engine/security-generation"
    if floor.is_symlink() or floor.read_bytes() != generation.read_bytes():
        raise AssertionError("first tile did not record the engine generation")
    journal = Path(tile).with_name("solstone-linux-journal")
    subprocess.run([journal, "--verify-runtime"], env=env, check=True)
    for invalid, mode in [(b"2147483648\n", 0o600), (b"1\n2\n", 0o600),
                          (b"invalid\n", 0o600), (b"4\n", 0)]:
        for launcher in (tile, journal):
            for args in (["--check"], []):
                floor.write_bytes(invalid)
                floor.chmod(mode)
                try:
                    status = subprocess.run([launcher, *args], env=env, stdin=subprocess.DEVNULL,
                                            timeout=10).returncode
                finally:
                    floor.chmod(0o600)
                if status != 1 or floor.read_bytes() != invalid:
                    raise AssertionError((launcher, args, mode, "expected refusal with unchanged floor"))


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "--private":
        exercise(sys.argv[2])
    elif len(sys.argv) == 2:
        env = os.environ.copy()
        for key in ("DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "DBUS_SESSION_BUS_ADDRESS"):
            env.pop(key, None)
        with tempfile.TemporaryDirectory() as state:
            env.update(XDG_STATE_HOME=state, GDK_BACKEND="x11", GDK_SCALE="1")
            floor = Path(state) / "solstone-linux/journal-window/minimum-generation"
            subprocess.run([sys.argv[1], "--verify-runtime"], env=env, check=True)
            if floor.exists():
                raise AssertionError("verification changed the account")
            subprocess.run(["xvfb-run", "-n", "32", "-a", "timeout", "60", sys.executable, __file__,
                            "--private", sys.argv[1]], env=env, check=True)
            check_floor(sys.argv[1], floor, env)
    else:
        sys.exit("usage: test_clipboard.py /path/to/solstone-linux-tile")
