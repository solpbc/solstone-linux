#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Dev/test-only `en-XA` pseudo-locale sweep across CLI, pure-Rust models, and GTK4.

Compiles with the non-default `pseudo-locale` feature (or runs prebuilt binaries
with `--skip-build`), launches each surface under `SOLSTONE_PSEUDO_LOCALE=en-XA`
with disposable `HOME`/`XDG_*` directories and a private `Xvfb` + `dbus-run-session`
for GTK4 windows, and fails strictly on:
  - unbalanced `⟦...⟧` brackets
  - unexpected unbracketed alphabetic runs outside narrow, surface-scoped allowlists
  - skipped or failed plural (`i18nCategory`) selector branches
  - empty probe/model surfaces or scenario count mismatches
  - missing PNGs when `--render-pngs` is passed
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
GENERATED_EN = ROOT / "crates/solstone-i18n/src/generated/en-US.ftl"

# Exact multi-word protected literals shipped in `en-US.ftl` (longest-first).
# Matched only as whole phrases so individual English words like `status`, `open`,
# `start`, `enable`, `on`, `off`, `confirm` are never globally allowlisted on GTK4 UI.
FLUENT_PROTECTED_PHRASES: tuple[str, ...] = (
    "gdbus call --session --dest org.freedesktop.impl.portal.PermissionStore --object-path "
    "/org/freedesktop/impl/portal/PermissionStore --method "
    "org.freedesktop.impl.portal.PermissionStore.DeletePermission webextensions "
    "app.solstone.browser snap.firefox",
    "https://github.com/solpbc/solstone-linux/blob/main/INSTALL.md",
    "https://github.com/solpbc/solstone-linux",
    "systemctl --user enable --now solstone-linux.service",
    "systemctl --user start solstone-linux.service",
    "systemctl --user status solstone-linux",
    "journalctl --user -u solstone-linux -f",
    "solstone journal open /init",
    "solstone journal setup",
    "solstone-linux panel-icon",
    "solstone-linux confirm",
    "solstone-linux status",
    "systemctl --user",
    "sol pbc",
)

# Narrow global allowlist of tokens legitimately outside `⟦...⟧` across surfaces:
#   1) fixed product/org/platform marks & technical identifiers
#   2) distinctive synthetic `Fixture*` inputs supplied by pseudo_probe / pseudo_dump / GTK fixtures
# Never add common English UI words (`status`, `running`, `unavailable`, `cancel`, `continue`,
# `ok`, `on`, `off`, `yes`, `no`, `settings`, `about`, `confirm`, `connected`, `attention`, etc.).
EXPLICIT_ALLOWLIST = frozenset({
    # Fixed product/org marks & technical identifiers
    "solstone", "vit", "solstone.me", "solstone.app", "support@solstone.app",
    "support.solstone.app", "solpbc.org", "go.solstone.app", "trust.solstone.app",
    "solstone-linux", "solstone-linux-window", "solstone-terminal",
    "solstone-observer", "solstone-tmux", "solstone-logs.txt", "solstone-linux.service",
    "org.freedesktop.portal.Desktop", "org.gnome.Shell", "org.kde.StatusNotifierWatcher",
    "org.solpbc.solstone.Observer1",
    "org.freedesktop.appearance", "color-scheme", "xdg-desktop-portal", "xdg-open",
    "gnome-shell-extension-appindicator", "systemd-logind", "systemd", "wl-clipboard", "xclip",
    # Platform/protocol/third-party literals
    "X11", "Wayland", "DISPLAY", "HOME", "XDG_SESSION_TYPE", "SSH", "tmux",
    "ximagesrc", "pipewiresrc", "vp8enc", "webmmux", "GStreamer", "PipeWire", "PulseAudio",
    "GNOME", "KDE", "KWin", "GTK", "Obsidian", "Claude", "Code", "Codex",
    "Chrome", "Edge", "Firefox", "chrome", "chromium", "brave", "edge", "firefox",
    "Google", "Takeout", "Photos",
    "ZIP", "TGZ", "HEIC", "HEIF", "PDF", "JSON", "CLI", "USB", "WiFi", "VPN",
    "URL", "URLs", "HTTPS", "https", "http", "localhost", "API", "AI", "LLM", "MCP",
    "Ctrl", "Shift", "Alt", "Esc", "MB", "GB", "KB", "ms",
    "SIGINT", "SIGTERM", "Linux", "linux", "macOS", "Windows", "iOS", "Android", "iPhone", "iPad",
    "arm64", "x86_64", "aarch64", "amd64", "UTF-8", "en-XA", "en-US",
    "v2.0.76",
    # Distinctive synthetic fixture tokens supplied by pseudo_probe / pseudo_dump / GTK fixtures
    "FixtureValue", "FixtureVault", "FixtureFolder", "FixtureDevice", "FixtureMember",
    "FixtureErr", "FixtureMarkA", "FixtureMarkB", "FixtureTile", "FixtureSync",
    "FixtureDesc", "FixtureStatus", "FixtureImporter", "FixtureImpDesc", "FixtureScope",
    "FixtureDevSrc", "FixtureDevDesc", "FixtureFamily", "FixtureDetail", "FixtureBuild",
    "FixtureJournalAbout", "tmp", "solstone-sample", "example.invalid",
})

# Clap-generated boilerplate and CLI subcommand/flag names allowed strictly on `cli:* --help` lines.
CLI_HELP_ALLOWLIST = frozenset({
    "Usage", "Commands", "Options", "OPTIONS", "Arguments", "help", "version", "verbose",
    "Print", "this", "message", "or", "the", "of", "given", "subcommand", "subcommands",
    "possible", "values", "more", "information", "short", "long", "see", "summary",
    "with", "For", "try",
    "run", "setup", "confirm", "doctor", "settings", "install-service", "start-at-login",
    "uninstall-service", "about", "panel-icon", "activity-helpers", "pause", "resume",
    "terminal", "sessions", "desktop-capture", "discard-browser-pages", "interval",
    "mark", "stream-name", "start-over", "minutes", "agent", "state", "import",
    "adopt-tmux", "upgrade", "check-only", "dry-run", "json", "quiet",
    "INTERVAL", "MARK", "STREAM_NAME", "MINUTES", "AGENT", "STATE", "COMMAND",
    "claude-code", "codex", "on", "off", "status",
})

# Fixed doctor check row labels and status columns allowed strictly on `cli:doctor:` and `probe.doctor[`.
DOCTOR_PHRASES: tuple[str, ...] = (
    "session type",
    "desktop session",
    "pipewire (pulse)",
    "x11 capture",
    "panel icon",
    "sync health",
    "Failed to connect to user scope bus via local transport: No such file or directory",
)
DOCTOR_ALLOWLIST = frozenset({
    "gstreamer", "ok", "warn", "fail", "n/a", "tty", "pipe", "wayland", "x11",
})

RUN_RE = re.compile(r"[A-Za-z0-9_.@:/+-]*[A-Za-z]{2,}[A-Za-z0-9_.@:/+-]*")
SPLIT_PUNCT_RE = re.compile(r"[:/,()\[\]{}<>;'\"=·]+")
BRACKET_SPAN_RE = re.compile(r"⟦[^⟦⟧]*⟧")
FLUENT_LIT_RE = re.compile(r'\{\s*"((?:[^"\\]|\\.)+)"\s*\}')


def _unescape_fluent_lit(raw: str) -> str:
    return raw.replace('\\"', '"').replace("\\\\", "\\")


def load_catalog_metadata() -> tuple[int, int, dict[str, tuple[str, ...]]]:
    text = GENERATED_EN.read_text(encoding="utf-8")
    total = 0
    plurals = 0
    per_msg_literals: dict[str, tuple[str, ...]] = {}
    current_id: str | None = None
    current_lits: list[str] = []

    def flush() -> None:
        if current_id is not None and current_lits:
            unique = sorted(set(current_lits), key=len, reverse=True)
            per_msg_literals[current_id] = tuple(unique)

    for line in text.splitlines():
        m = re.match(r"^(m[0-9a-f]+) = (.*)$", line)
        if m:
            flush()
            total += 1
            hex_key, rest = m.group(1), m.group(2)
            if "$i18nCategory ->" in rest:
                plurals += 1
            current_id = bytes.fromhex(hex_key[1:]).decode("utf-8")
            current_lits = [
                _unescape_fluent_lit(lit)
                for lit in FLUENT_LIT_RE.findall(rest)
                if re.search(r"[A-Za-z]", lit)
            ]
        elif current_id is not None and line.startswith(" "):
            current_lits.extend(
                _unescape_fluent_lit(lit)
                for lit in FLUENT_LIT_RE.findall(line)
                if re.search(r"[A-Za-z]", lit)
            )
    flush()
    return total, plurals, per_msg_literals


def check_text(
    label: str,
    text: str,
    violations: list[str],
    require_bracket: bool = False,
    allow_cli_help: bool = False,
    allow_doctor: bool = False,
    extra_phrases: tuple[str, ...] = (),
    strip_prefix: str = "",
) -> None:
    if not text:
        return
    if strip_prefix and strip_prefix in text:
        text = text.replace(strip_prefix, "<tmp>")
    # Exact disposable per-scenario config path shown in hidden settings label.
    if re.fullmatch(r"<tmp>/gtk-[a-z0-9_]+/config/solstone-linux/config\.json", text):
        return
    opens = text.count("⟦")
    closes = text.count("⟧")
    if opens != closes:
        violations.append(f"{label}: unbalanced brackets ({opens} vs {closes}) in {text!r}")
        return
    if "⟦⟦" in text or "⟧⟧" in text:
        violations.append(f"{label}: nested brackets in {text!r}")
        return
    if require_bracket and opens == 0:
        violations.append(f"{label}: expected pseudo-locale brackets in {text!r}")
        return
    stripped = BRACKET_SPAN_RE.sub(" ", text)
    if "⟦" in stripped or "⟧" in stripped:
        violations.append(f"{label}: malformed bracket span in {text!r}")
        return

    for phrase in extra_phrases:
        if phrase in stripped:
            stripped = stripped.replace(phrase, " ")
    for phrase in FLUENT_PROTECTED_PHRASES:
        if phrase in stripped:
            stripped = stripped.replace(phrase, " ")
    if allow_doctor:
        # The development binary has no packaged window launchers beside it.
        # Match only the complete technical line, never its individual words.
        if text.strip() == "--check [launch=NotFound]":
            return
        # systemctl --user is-system-running supplies this value verbatim.
        if "systemctl --user" in text:
            stripped = re.sub(r"\boffline\b", " ", stripped, count=1)
        for phrase in DOCTOR_PHRASES:
            if phrase in stripped:
                stripped = stripped.replace(phrase, " ")

    active_allow = set(EXPLICIT_ALLOWLIST)
    if allow_cli_help:
        active_allow |= CLI_HELP_ALLOWLIST
        # Keep "update" in ordinary help prose subject to the translation check.
        if label.startswith("cli:--help:stdout:"):
            stripped = re.sub(r"^  update(?=  )", "", stripped)
        elif label.startswith("cli:update --help:stdout:"):
            stripped = stripped.replace("solstone-linux update ", "solstone-linux ")
            stripped = stripped.replace("--automatic <AUTOMATIC>", " ")
    if allow_doctor:
        active_allow |= DOCTOR_ALLOWLIST

    for raw_tok in RUN_RE.findall(stripped):
        if allow_cli_help and raw_tok.startswith("--"):
            flag = raw_tok.lstrip("-")
            if flag in active_allow or all(part in active_allow for part in flag.split("-")):
                continue
        for piece in SPLIT_PUNCT_RE.split(raw_tok):
            piece = piece.strip(".")
            if not piece or not re.search(r"[A-Za-z]{2,}", piece):
                continue
            if piece in active_allow:
                continue
            if "-" in piece and all(
                not part or not re.search(r"[A-Za-z]{2,}", part) or part in active_allow
                for part in piece.split("-")
            ):
                continue
            if "." in piece and all(
                not part or not re.search(r"[A-Za-z]{2,}", part) or part in active_allow
                for part in piece.split(".")
            ):
                continue
            violations.append(f"{label}: unbracketed token {piece!r} in {text!r}")


def isolated_env(tmp_dir: Path, extra: dict[str, str] | None = None) -> dict[str, str]:
    home = tmp_dir / "home"
    cfg = tmp_dir / "config"
    data = tmp_dir / "data"
    cache = tmp_dir / "cache"
    runtime = tmp_dir / "runtime"
    for d in (home, cfg, data, cache, runtime):
        d.mkdir(parents=True, exist_ok=True)
    os.chmod(runtime, 0o700)
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": str(home),
        "XDG_CONFIG_HOME": str(cfg),
        "XDG_DATA_HOME": str(data),
        "XDG_CACHE_HOME": str(cache),
        "XDG_RUNTIME_DIR": str(runtime),
        "LANG": "en_US.UTF-8",
        "LC_ALL": "en_US.UTF-8",
        "SOLSTONE_PSEUDO_LOCALE": "en-XA",
        "GDK_BACKEND": "x11",
        "NO_AT_BRIDGE": "1",
        "GTK_A11Y": "none",
        "GSK_RENDERER": os.environ.get("GSK_RENDERER", "cairo"),
    }
    if extra:
        env.update(extra)
    return env


def start_xvfb() -> tuple[subprocess.Popen[bytes], str]:
    r_fd, w_fd = os.pipe()
    proc = subprocess.Popen(
        [
            "/usr/bin/Xvfb",
            "-displayfd",
            str(w_fd),
            "-screen",
            "0",
            "1280x900x24",
            "-nolisten",
            "tcp",
            "-noreset",
        ],
        pass_fds=(w_fd,),
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    os.close(w_fd)
    chunks: list[bytes] = []
    deadline = time.monotonic() + 10.0
    while time.monotonic() < deadline:
        data = os.read(r_fd, 64)
        if not data:
            break
        chunks.append(data)
        if b"\n" in data:
            break
    os.close(r_fd)
    raw = b"".join(chunks).decode("ascii", errors="replace").strip()
    if not raw.isdigit():
        err = proc.stderr.read().decode("utf-8", errors="replace") if proc.stderr else ""
        proc.kill()
        raise RuntimeError(f"Xvfb failed to start (displayfd={raw!r}): {err}")
    return proc, f":{raw}"


def sample_mark() -> dict:
    return {
        "icon1": {"name": "sun", "svg": "<path d='M2 2h20'/>", "color": {"name": "amber", "hex": "#f59e0b"}, "rot": 0},
        "icon2": {"name": "circle", "svg": "<circle cx='12' cy='12' r='8'/>", "color": {"name": "blue", "hex": "#3b82f6"}, "rot": 45},
        "words": ["FixtureMarkA", "FixtureMarkB"],
    }


def sample_catalog() -> dict:
    return {
        "status": "ok",
        "catalog": {
            "version": 1,
            "syncs": [{
                "slug": "fixture_sync",
                "name": "FixtureSync",
                "description": "FixtureDesc",
                "icon": "mail",
                "status": "connected",
                "status_label": "FixtureStatus",
                "href": "/app/sources/fixture_sync",
                "synonyms": [],
            }],
            "importers": [{
                "slug": "fixture_importer",
                "name": "FixtureImporter",
                "description": "FixtureImpDesc",
                "icon": "rss",
                "scope_label": "FixtureScope",
                "categories": [],
                "synonyms": [],
                "family": ["FixtureFamily"],
                "popular": True,
                "heavy_desktop": False,
                "has_guide": True,
                "accept": None,
                "href": "/app/import/#guide/fixture_importer",
            }],
            "devices": [{
                "client_id": "mac-1",
                "label": "FixtureDevice",
                "platform": "macos",
                "kind": "desktop",
            }],
            "devices_unavailable": False,
            "device_sources": [{
                "slug": "fixture_dev_src",
                "name": "FixtureDevSrc",
                "description": "FixtureDevDesc",
                "icon": "map-pin",
                "platforms": ["ios"],
                "scope_label": "iOS",
                "synonyms": [],
                "active_on": ["mac-1"],
            }],
        },
    }


def sample_tiles_doc() -> dict:
    return {
        "v": 1,
        "availability": {"state": "on", "rev": "r1"},
        "scope": "fixture",
        "pins": [{
            "tile_id": "fixture-tile",
            "manifest_cid": "bafkfixture",
            "name": "FixtureTile",
            "origin": {"kind": "owner_file"},
            "icons": [],
        }],
    }


def gtk_scenarios() -> list[dict]:
    mark = sample_mark()
    cat = sample_catalog()
    tiles = sample_tiles_doc()
    scenarios = [
        {"name": "welcome", "page": "welcome", "fixture": None, "png": True},
        {"name": "connect", "page": "connect", "fixture": None, "png": True},
        {"name": "create_journal", "page": "create_journal", "fixture": None, "png": False},
        {"name": "home_unpaired_empty", "page": "home", "fixture": {"paired": False}, "png": True},
        {"name": "home_unpaired_waiting", "page": "home", "fixture": {"paired": False, "offline_waiting": 3, "waiting_sources": ["screen"]}, "png": False},
        {"name": "home_paired_connected", "page": "home", "fixture": {"paired": True, "health": "connected", "screen_on": True, "screen": "on", "mark": mark}, "png": True},
        {"name": "home_paired_offline_waiting", "page": "home", "fixture": {"paired": True, "offline": True, "offline_waiting": 5, "waiting_sources": ["screen", "audio"], "mark": mark}, "png": False},
        {"name": "home_paired_attention", "page": "home", "fixture": {"paired": True, "health": "connected", "screen": "needs_attention", "browsers": "needs_attention", "obsidian": "needs_attention", "mark": mark}, "png": True},
        {"name": "home_paired_technical_expanded", "page": "home", "fixture": {"paired": True, "health": "connected", "technical_expanded": True, "held_segments": [{"segment_key": "seg-1", "source": "screen", "created_at_ms": 1700000000000, "bytes": 4096, "reason": "refused"}], "mark": mark}, "png": False},
        {"name": "home_tiles_arranged", "page": "home_tiles", "fixture": {"paired": True, "health": "connected", "mark": mark, "tiles": tiles}, "png": True},
        {"name": "home_tiles_card_menu", "page": "home_tiles", "fixture": {"paired": True, "health": "connected", "mark": mark, "tiles": tiles, "card_menu": "source:screen"}, "png": False},
        {"name": "screen_on", "page": "screen", "fixture": {"paired": True, "health": "connected", "screen_on": True, "screen": "on", "mark": mark}, "png": False},
        {"name": "audio_on", "page": "audio", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "terminal_on", "page": "terminal", "fixture": {"paired": True, "health": "connected", "terminal_on": True, "terminal": "on", "mark": mark}, "png": False},
        {"name": "browsers_attention", "page": "browsers", "fixture": {"paired": True, "health": "connected", "browsers_active": True, "browsers": "needs_attention", "mark": mark}, "png": False},
        {"name": "obsidian_off", "page": "obsidian", "fixture": {"paired": True, "health": "connected", "obsidian_configured": False, "discovery_vaults": ["FixtureVault"], "mark": mark}, "png": False},
        {"name": "screenshots_attention", "page": "screenshots", "fixture": {"paired": True, "health": "connected", "screenshots_configured": True, "screenshots": "needs_attention", "mark": mark}, "png": True},
        {"name": "folders_off", "page": "folders", "fixture": {"paired": True, "health": "connected", "folders_configured": False, "mark": mark}, "png": False},
        {"name": "claude_code_off", "page": "claude_code", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "codex_off", "page": "codex", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "import_mixed", "page": "import", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": True},
        {"name": "add_more_ok", "page": "add_more", "fixture": {"paired": True, "health": "connected", "mark": mark, "catalog": cat}, "png": True},
        {"name": "journal_paired", "page": "journal", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "help", "page": "help", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "glow_page", "page": "glow", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": True},
        {"name": "glow_guide", "page": "glow_guide", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": True},
    ]
    # The other frames are a journal that already has something; this one isn't.
    for scenario in scenarios:
        if (fixture := scenario["fixture"]) and fixture.get("paired"):
            fixture["delivered"] = True
    first = {"paired": True, "health": "connected", "mark": mark}
    scenarios.append({"name": "home_paired_first_connection", "page": "home", "fixture": first, "png": True})
    return scenarios


def cli_invocations() -> list[list[str]]:
    return [
        ["--help"],
        ["run", "--help"],
        ["setup", "--help"],
        ["confirm", "--help"],
        ["doctor", "--help"],
        ["update", "--help"],
        ["settings", "--help"],
        ["pause", "--help"],
        ["resume", "--help"],
        ["terminal", "--help"],
        ["sessions", "--help"],
        ["desktop-capture", "--help"],
        ["discard-browser-pages", "--help"],
        ["doctor"],
    ]


def build_binaries() -> None:
    cmd = [
        "cargo", "build", "--locked",
        "--features", "pseudo-locale",
        "-p", "solstone-linux", "--bin", "solstone-linux", "--example", "pseudo_probe",
        "-p", "solstone-linux-window", "--bin", "solstone-linux-window",
    ]
    res = subprocess.run(cmd, cwd=ROOT)
    if res.returncode != 0:
        raise SystemExit(res.returncode)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--strict", action="store_true", help="Fail on any violation or count mismatch.")
    parser.add_argument("--skip-build", action="store_true", help="Reuse prebuilt target/debug pseudo-locale binaries.")
    parser.add_argument("--render-pngs", type=Path, help="Save PNG captures of key GTK4 scenarios to this directory.")
    parser.add_argument("--skip-gtk", action="store_true", help="Run only CLI and pure-Rust probes (no Xvfb).")
    args = parser.parse_args()

    if not args.skip_build:
        build_binaries()

    target_dir = Path(os.environ.get("CARGO_TARGET_DIR", str(ROOT / "target"))) / "debug"
    cli_bin = target_dir / "solstone-linux"
    probe_bin = target_dir / "examples" / "pseudo_probe"
    win_bin = target_dir / "solstone-linux-window"
    for binary in (cli_bin, probe_bin, win_bin):
        if not binary.is_file():
            print(f"error: missing prebuilt pseudo-locale binary: {binary}", file=sys.stderr)
            return 1

    expected_catalog, expected_plurals, per_msg_literals = load_catalog_metadata()
    violations: list[str] = []
    clip_warnings: list[str] = []

    with tempfile.TemporaryDirectory(prefix="solstone-pseudo-") as tmp_root_raw:
        tmp_root = Path(tmp_root_raw)

        # 1. Pure-Rust daemon/catalog probe.
        probe_res = subprocess.run(
            [str(probe_bin)],
            env=isolated_env(tmp_root / "probe"),
            capture_output=True,
            text=True,
        )
        if probe_res.returncode != 0:
            print(f"error: pseudo_probe exited {probe_res.returncode}: {probe_res.stderr}", file=sys.stderr)
            return 1
        probe = json.loads(probe_res.stdout)
        if probe["meta"]["locale"] != "en-XA":
            violations.append(f"pseudo_probe locale={probe['meta']['locale']!r}")
        if probe["meta"]["catalog_count"] != expected_catalog:
            violations.append(
                f"catalog count mismatch: probe={probe['meta']['catalog_count']} vs en-US.ftl={expected_catalog}"
            )
        if probe["meta"]["plural_checked"] != expected_plurals:
            violations.append(
                f"plural count mismatch: probe={probe['meta']['plural_checked']} vs en-US.ftl={expected_plurals}"
            )
        for msg_id, val in probe["catalog_all"].items():
            check_text(
                f"catalog:{msg_id}",
                val,
                violations,
                extra_phrases=per_msg_literals.get(msg_id, ()),
            )
        for item in probe["plural_checks"]:
            extra = per_msg_literals.get(item["id"], ())
            check_text(f"plural:{item['id']}[one]", item["one"], violations, extra_phrases=extra)
            check_text(f"plural:{item['id']}[other]", item["other"], violations, extra_phrases=extra)
            if item["one"] == item["other"]:
                violations.append(f"plural:{item['id']}: [one] and [other] rendered identically: {item['one']!r}")
        if not probe["surfaces"]:
            violations.append("pseudo_probe: surfaces map is empty")
        for surface, items in probe["surfaces"].items():
            if not items:
                violations.append(f"probe.{surface}: empty output")
            for idx, val in enumerate(items):
                check_text(
                    f"probe.{surface}[{idx}]",
                    val,
                    violations,
                    allow_doctor=(surface == "doctor"),
                )

        # 2. Pure-Rust window models probe.
        win_models_res = subprocess.run(
            [str(win_bin), "--pseudo-models"],
            env=isolated_env(tmp_root / "win_models"),
            capture_output=True,
            text=True,
        )
        if win_models_res.returncode != 0:
            print(f"error: --pseudo-models exited {win_models_res.returncode}: {win_models_res.stderr}", file=sys.stderr)
            return 1
        win_models = json.loads(win_models_res.stdout)
        if win_models["meta"]["locale"] != "en-XA":
            violations.append(f"win_models locale={win_models['meta']['locale']!r}")
        if not win_models["surfaces"]:
            violations.append("win_models: surfaces map is empty")
        for surface, items in win_models["surfaces"].items():
            if not items:
                violations.append(f"win_models.{surface}: empty output")
            for idx, val in enumerate(items):
                check_text(f"win_models.{surface}[{idx}]", val, violations)

        # 3. CLI invocations (doctor exits 1 on headless synthetic env; check both stdout & stderr).
        cli_cmds = cli_invocations()
        cli_ran = 0
        for idx, argv in enumerate(cli_cmds):
            res = subprocess.run(
                [str(cli_bin), *argv],
                env=isolated_env(tmp_root / f"cli-{idx}"),
                capture_output=True,
                text=True,
                timeout=30,
            )
            allowed_codes = (0, 1) if argv == ["doctor"] else (0,)
            if res.returncode not in allowed_codes:
                violations.append(f"cli {argv}: unexpected exit {res.returncode}: {res.stderr.strip()}")
                continue
            cli_ran += 1
            is_help = "--help" in argv
            is_doctor = argv == ["doctor"]
            for stream_name, chunk in (("stdout", res.stdout), ("stderr", res.stderr)):
                for line_no, line in enumerate(chunk.splitlines(), 1):
                    check_text(
                        f"cli:{' '.join(argv)}:{stream_name}:{line_no}",
                        line,
                        violations,
                        allow_cli_help=is_help,
                        allow_doctor=is_doctor,
                        strip_prefix=str(tmp_root),
                    )
        if cli_ran != len(cli_cmds):
            violations.append(f"cli count mismatch: ran {cli_ran} of {len(cli_cmds)}")

        # 4. GTK4 isolated scenarios under private Xvfb + dbus-run-session.
        scenarios = gtk_scenarios()
        gtk_ran = 0
        png_count = 0
        if not args.skip_gtk:
            if args.render_pngs:
                args.render_pngs.mkdir(parents=True, exist_ok=True)
            xvfb, display = start_xvfb()
            try:
                for sc in scenarios:
                    sc_dir = tmp_root / f"gtk-{sc['name']}"
                    sc_dir.mkdir(parents=True, exist_ok=True)
                    dump_path = sc_dir / "widgets.json"
                    extra = {
                        "DISPLAY": display,
                        "SOLSTONE_PSEUDO_PAGE": sc["page"],
                        "SOLSTONE_WIDGET_DUMP": str(dump_path),
                        "SOLSTONE_PSEUDO_QUIT": "1",
                        "SOLSTONE_FRAME_AFTER_MS": "2000",
                    }
                    if sc["fixture"] is not None:
                        fx_path = sc_dir / "fixture.json"
                        fx_path.write_text(json.dumps(sc["fixture"]), encoding="utf-8")
                        extra["SOLSTONE_DECK_FIXTURE"] = str(fx_path)
                    png_path = None
                    if args.render_pngs and sc["png"]:
                        png_path = args.render_pngs / f"{sc['name']}.png"
                        extra["SOLSTONE_FRAME_PNG"] = str(png_path)

                    res = subprocess.run(
                        ["dbus-run-session", "--", str(win_bin)],
                        env=isolated_env(sc_dir, extra),
                        capture_output=True,
                        text=True,
                        timeout=30,
                    )
                    if res.returncode != 0:
                        violations.append(
                            f"gtk:{sc['name']}: exited {res.returncode}: {res.stderr.strip()}"
                        )
                        continue
                    if not dump_path.is_file():
                        violations.append(f"gtk:{sc['name']}: missing widget dump")
                        continue
                    dump = json.loads(dump_path.read_text(encoding="utf-8"))
                    if dump["locale"] != "en-XA":
                        violations.append(f"gtk:{sc['name']}: locale={dump['locale']!r}")
                    if not dump["windows"]:
                        violations.append(f"gtk:{sc['name']}: zero windows dumped")
                    gtk_ran += 1
                    for w_idx, win in enumerate(dump["windows"]):
                        if win.get("title"):
                            check_text(
                                f"gtk:{sc['name']}:win[{w_idx}].title",
                                win["title"],
                                violations,
                                require_bracket=True,
                                strip_prefix=str(tmp_root),
                            )
                        for i, widget in enumerate(win["widgets"]):
                            prefix = f"gtk:{sc['name']}:w[{w_idx}][{i}]({widget['kind']})"
                            if widget.get("text"):
                                check_text(prefix + ".text", widget["text"], violations, strip_prefix=str(tmp_root))
                            if widget.get("placeholder"):
                                check_text(prefix + ".placeholder", widget["placeholder"], violations, require_bracket=True, strip_prefix=str(tmp_root))
                            if widget.get("tooltip"):
                                check_text(prefix + ".tooltip", widget["tooltip"], violations, strip_prefix=str(tmp_root))
                            for item_idx, item_text in enumerate(widget.get("items") or []):
                                check_text(f"{prefix}.items[{item_idx}]", item_text, violations, strip_prefix=str(tmp_root))
                            if widget.get("visible") and widget.get("mapped") and widget.get("text"):
                                if widget.get("w", 0) == 0 or widget.get("h", 0) == 0:
                                    clip_warnings.append(
                                        f"{prefix}: zero alloc ({widget.get('w')}x{widget.get('h')}) text={widget['text']!r}"
                                    )
                    if png_path is not None:
                        if not png_path.is_file() or png_path.stat().st_size == 0:
                            violations.append(f"gtk:{sc['name']}: PNG capture missing or empty: {png_path}")
                        else:
                            png_count += 1
            finally:
                xvfb.terminate()
                try:
                    xvfb.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    xvfb.kill()
            if gtk_ran != len(scenarios):
                violations.append(f"gtk count mismatch: ran {gtk_ran} of {len(scenarios)}")

    print(
        f"pseudo-locale summary: catalog={expected_catalog} plurals={expected_plurals} "
        f"cli={cli_ran}/{len(cli_cmds)} gtk={gtk_ran}/{0 if args.skip_gtk else len(scenarios)} "
        f"pngs={png_count} violations={len(violations)} zero_alloc_warnings={len(clip_warnings)}"
    )
    for w in clip_warnings[:20]:
        print(f"WARN: {w}")
    if violations:
        for v in violations[:100]:
            print(f"FAIL: {v}", file=sys.stderr)
        if len(violations) > 100:
            print(f"... and {len(violations) - 100} more violations", file=sys.stderr)
        return 1 if args.strict else 0
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
