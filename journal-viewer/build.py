#!/usr/bin/env python3
"""Build the GTK journal host against the pinned, private WebKit SDK."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import subprocess
import tempfile

from release import launcher

here = Path(__file__).resolve().parent
args = argparse.ArgumentParser(description=__doc__)
args.add_argument("output", type=Path)
args.add_argument("--launcher", type=Path, help="Generate the installed launcher beside the daemon")
args.add_argument("--sdk", type=Path, default=Path("/opt/solstone-journal-dist"))
options = args.parse_args()
import_bytes = (here / "import-host-contract.json").read_bytes()
if hashlib.sha256(import_bytes).hexdigest() != "f346f9b9dbb09f7390dfa775ea7eeaf70f630080a3fc6149968dae1e8b39686d":
    raise SystemExit("journal import host contract differs from its pin")
import_contract = json.loads(import_bytes)
auth_contract = json.loads((here / "auth-host-contract.json").read_bytes())
if auth_contract["version"] != 2 or auth_contract["capability"] != import_contract["capability"]:
    raise SystemExit("unsupported journal auth host contract")
export_bytes = (here / "export-host-contract.json").read_bytes()
if hashlib.sha256(export_bytes).hexdigest() != "7c4f637d55dc879ba980cde392f4ab5f4e4fe1ab14960f6cae20f0f91b4809fc":
    raise SystemExit("journal export host contract differs from its pin")
export_contract = json.loads(export_bytes)
if export_contract["version"] != 2 or export_contract["capability"] != import_contract["capability"]:
    raise SystemExit("unsupported journal export host contract")
continuity = (here / "continuity-host-contract.json").read_bytes()
if hashlib.sha256(continuity).hexdigest() != "622dc56be0a31a2b2d47d2842216645e83365c0f1ac95acac3d1fae878e091d0":
    raise SystemExit("journal continuity host contract differs from its pin")
words = json.loads(continuity)
window_bytes = (here / "window-host-contract.json").read_bytes()
if hashlib.sha256(window_bytes).hexdigest() != "357a69510dc8895618f1095ceceb8059746e83d2960d7c1b53232186a3686f90":
    raise SystemExit("journal window host contract differs from its pin")
window = json.loads(window_bytes)
if window["version"] != 2 or window["capability"] != import_contract["capability"] or window["messageVersion"] != 1:
    raise SystemExit("unsupported journal window host contract")
contract = json.loads((here / "host-contract.json").read_bytes())
if contract["version"] != 1:
    raise SystemExit("unsupported journal host contract")
product, version = contract["user_agent_product"].split("/")
# The native tool image contains the matching WebKit and Soup headers.
# Only the UI process links WebKit. GStreamer, Mesa and the desktop's GTK
# are resolved on the owner's system and are intentionally outside the SDK.
flags = shlex.split(subprocess.check_output(
    ["pkg-config", "--cflags", "--libs", "gtk4", "gio-unix-2.0"], text=True
))
flags.extend(["-I", str(options.sdk / "include/webkitgtk-6.0"),
              "-I", str(options.sdk / "include/libsoup-3.0"),
              "-L", str(options.sdk / "opt/solstone-webkit/lib"),
              "-L", str(options.sdk / "link"),
              "-Wl,--allow-shlib-undefined", "-l:libwebkitgtk-6.0.so.4", "-l:libjavascriptcoregtk-6.0.so.1", "-l:libsoup-3.0.so.0"])
with tempfile.TemporaryDirectory() as tmp:
    values = {"IMPORT_CONTEXT_LIMIT": import_contract["contextMaxBytes"],
              "IMPORT_PICK": import_contract["pick"], "IMPORT_REPLY": import_contract["reply"], "HOST_PRODUCT": product, "HOST_VERSION": version,
              "HOST_INIT": contract["initialization_script"],
              "IMPORT_CONTRACT": json.dumps(import_contract),
              "AUTH_CONTRACT": json.dumps(auth_contract),
              "AUTH_PREPARE": auth_contract["prepare"],
              "AUTH_PREPARED": auth_contract["prepared"],
              "AUTH_AUTHORIZE": auth_contract["authorize"],
              "AUTH_CANCEL": auth_contract["cancel"],
              "AUTH_RESULT": auth_contract["result"],
              "EXPORT_CONTRACT": json.dumps(export_contract),
              "EXPORT_START": export_contract["start"],
              "EXPORT_STATUS": export_contract["status"],
              "EXPORT_PAUSE": export_contract["pause"],
              "EXPORT_RESUME": export_contract["resume"],
              "EXPORT_CANCEL": export_contract["cancel"],
              "EXPORT_REVEAL": export_contract["reveal"],
              "EXPORT_DEVICE_SPACE": export_contract["deviceSpace"],
              "CONTINUITY": json.dumps(words),
              "CONTINUITY_EVENT": words["event"],
              "WINDOW": json.dumps(window),
              "WINDOW_EVENT": window["event"],
              "WINDOW_MENU": window["menu"], "WINDOW_ESCAPE": window["escape"],
              "WINDOW_MENU_MAX": window["menuMax"],
              "WINDOW_PARAMETER": f'{window["shellParameter"]}={window["shellParameterValue"]}',
              "READY": words["ready"], "SETTLED": words["settled"], "WAKE": words["wake"],
              "IMPORT_SCRIPT": (here / "import-host.js").read_text()}
    (Path(tmp) / "host-contract.h").write_text("".join(
        f"#define {name} {json.dumps(value)}\n" for name, value in values.items()
    ))
    options.output.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([os.environ.get("CC", "cc"), "-O2", "-Wall", "-Wextra", "-Werror",
                    "-Wl,-z,relro,-z,now", "-fstack-protector-strong", "-D_FORTIFY_SOURCE=2",
                    "-I", tmp, str(here / "journal.c"), *flags,
                    "-Wl,--export-dynamic-symbol=xcb_query_extension", "-ldl",
                    "-o", str(options.output)], check=True)

if options.launcher:
    options.launcher.parent.mkdir(parents=True, exist_ok=True)
    options.launcher.write_text(launcher(options.output.parent.parent))
    options.launcher.chmod(0o755)
