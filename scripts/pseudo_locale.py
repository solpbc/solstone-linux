#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Dev/test-only `en-XA` pseudo-locale sweep across CLI, pure-Rust models, and GTK4.

Compiles with the non-default `pseudo-locale` feature (or runs prebuilt binaries
with `--skip-build`), launches each surface under `SOLSTONE_PSEUDO_LOCALE=en-XA`
with disposable `HOME`/`XDG_*` directories and a private `Xvfb` + `dbus-run-session`
for GTK4 windows, and fails strictly on:
  - unbalanced `⟦...⟧` brackets
  - unexpected unbracketed alphabetic runs outside an explicit allowlist
  - skipped or failed plural (`i18nCategory`) selector branches
  - scenario count mismatches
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

# Explicit allowlist of tokens legitimately outside `⟦...⟧`:
#   1) fixed product/org marks (never include internal org names)
#   2) Fluent protected `{ "literal" }` tokens shipped in en-US.ftl
#   3) synthetic fixture inputs supplied by pseudo_probe.rs / pseudo_dump.rs / GTK fixtures
#   4) CLI flag/subcommand/identifier syntax & unit suffixes
EXPLICIT_ALLOWLIST = frozenset({
    # Fixed marks & domain identifiers
    "solstone", "sol", "pbc", "vit", "solstone.me", "solstone.app", "support@solstone.app",
    "solpbc.org", "solstone-linux", "solstone-linux-window", "solstone-terminal",
    "solstone-observer", "solstone-tmux", "solstone-logs.txt", "go.solstone.app",
    "trust.solstone.app", "org.freedesktop.portal.Desktop", "org.gnome.Shell",
    "org.kde.StatusNotifierWatcher", "org.solpbc.solstone.Observer1",
    "xdg-desktop-portal", "xdg-open", "gnome-shell-extension-appindicator",
    # Technical/platform literals emitted as Fluent StringLiterals or CLI syntax
    "X11", "Wayland", "wayland", "x11", "DISPLAY", "HOME", "XDG_SESSION_TYPE",
    "SSH", "ssh", "tmux", "ximagesrc", "pipewiresrc", "vp8enc", "webmmux",
    "GStreamer", "PipeWire", "PulseAudio", "Pulse", "GNOME", "KDE", "KWin",
    "wl-clipboard", "xclip", "systemd", "systemd-logind", "user", "status",
    "systemctl", "restart", "linux", "arm64", "x86_64", "aarch64", "amd64",
    "ZIP", "TGZ", "HEIC", "HEIF", "PDF", "JSON", "CLI", "USB", "WiFi", "VPN",
    "URL", "URLs", "HTTPS", "https", "http", "localhost", "API", "AI", "LLM", "MCP",
    "Ctrl", "Shift", "Alt", "Esc", "esc", "Enter", "Tab", "OK", "ok", "warn", "fail",
    "on", "off", "yes", "no", "true", "false", "MB", "GB", "KB", "ms", "min", "hr",
    "Claude", "Code", "Codex", "Obsidian", "Google", "Takeout", "Photos", "Chrome",
    "Edge", "Firefox", "WordPress", "Blogger", "Tumblr", "Day", "One", "Downloads",
    "Pictures", "Screenshots", "Documents", "Notes", "Work", "Mac", "iPhone", "iPad",
    "Android", "iOS", "macOS", "Windows", "Linux",
    # Synthetic fixture values supplied by pseudo_probe / pseudo_dump / GTK fixtures
    "SampleValue", "SampleVault", "sample-error", "PlainValue", "tmp", "solstone-sample",
    "example.invalid", "amber", "river", "bright", "harbor", "abc1234", "email",
    "old_blogs", "location", "Places", "Messages", "Blog", "posts", "blog", "export",
    "connected", "attention", "need", "my", "tile", "Demo", "Tile", "demo", "journal",
    "v2.0.76", "en-XA", "en-US", "UTF-8", "tty", "pipe", "dbus", "session",
    # CLI help/subcommand syntax is matched via CLI_HELP_ALLOWLIST on CLI invocations only.
    "run", "setup", "confirm", "doctor", "settings", "install-service",
    "uninstall-service", "about", "panel-icon", "activity-helpers", "pause", "resume",
    "terminal", "sessions", "desktop-capture", "discard-browser-pages", "interval",
    "mark", "stream-name", "start-over", "minutes", "agent", "state", "import",
    "adopt-tmux", "INTERVAL", "MARK", "STREAM_NAME", "MINUTES", "AGENT", "STATE",
    "COMMAND", "claude-code", "codex", "solstone-linux",
    "y", "n", "N", "V", "h", "v", "d", "B",
    # Technical examples / Fluent protected literals
    "SIGINT", "SIGTERM", "github.com", "solpbc", "blob", "main", "INSTALL.md",
    "journalctl", "support.solstone.app", "open", "init", "GTK",
    "org.freedesktop.impl.portal.PermissionStore.DeletePermission",
    "continue", "cancel", "enable", "solstone-linux.service", "start",
    "chrome", "chromium", "brave", "edge", "firefox", "now", "bramble", "quokka",
    # Doctor check column names (fixed identifiers in doctor.rs table)
    "session", "type", "desktop", "pipewire", "pulse", "gstreamer", "capture",
    "panel", "icon", "sync", "health", "unavailable", "not", "applicable",
    "check", "failed", "warnings", "running", "ok", "n/a",
    # CLI subcommand error/value text from clap or filesystem fixtures
    "config.toml", "solstone-logs.txt", "sync_health.json", "journal",
    "Tile", "Web", "Tiles",
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    "am", "pm",
    "http://", "https://", "solstone://", "pair", "app", "sources", "notifications",
    "tiles", "guide", "dev", "null",
    "org.freedesktop.appearance", "color-scheme",
    "upgrade", "check-only", "dry-run", "json", "quiet",
})

# Clap-generated boilerplate allowed strictly on CLI `--help` output lines.
CLI_HELP_ALLOWLIST = frozenset({
    "Usage", "Commands", "Options", "OPTIONS", "Arguments", "help", "version", "verbose",
    "Print", "this", "message", "or", "the", "of", "given", "subcommand", "subcommands",
    "possible", "values", "more", "information", "short", "long", "see", "summary",
    "with", "For", "try",
})

# Exact multi-word or hyphenated technical tokens split carefully before lookup.
RUN_RE = re.compile(r"[A-Za-z0-9_.@:/+-]*[A-Za-z]{2,}[A-Za-z0-9_.@:/+-]*")
SPLIT_PUNCT_RE = re.compile(r"[:/,()\[\]{}<>;'\"=]+")
BRACKET_SPAN_RE = re.compile(r"⟦[^⟦⟧]*⟧")


def catalog_counts() -> tuple[int, int]:
    text = GENERATED_EN.read_text(encoding="utf-8")
    total = sum(1 for line in text.splitlines() if re.match(r"^m[0-9a-f]+ = ", line))
    plurals = sum(
        1 for line in text.splitlines()
        if re.match(r"^m[0-9a-f]+ = ", line) and "$i18nCategory ->" in line
    )
    return total, plurals


def check_text(
    label: str,
    text: str,
    violations: list[str],
    require_bracket: bool = False,
    allow_cli_help: bool = False,
    strip_prefix: str = "",
) -> None:
    if not text:
        return
    if strip_prefix and strip_prefix in text:
        text = text.replace(strip_prefix, "<tmp>")
    # Exact disposable per-scenario config path shown in hidden settings label.
    if re.fullmatch(r"<tmp>/gtk-[a-z0-9_]+/config/solstone-linux/config\.json", text):
        return
    # Headless systemd --user error string emitted by systemctl itself (passed via {$error}).
    if allow_cli_help is False and label.startswith("cli:doctor:") and "systemctl --user" in text:
        text = text.replace(
            "Failed to connect to user scope bus via local transport: No such file or directory",
            "",
        )
    if "extro" in text.lower():
        violations.append(f"{label}: leaked internal org name in {text!r}")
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
    active_allow = EXPLICIT_ALLOWLIST | CLI_HELP_ALLOWLIST if allow_cli_help else EXPLICIT_ALLOWLIST
    # Remove URLs/paths whose components are synthetic fixture paths or flags (--foo).
    for raw_tok in RUN_RE.findall(stripped):
        # Allow CLI flags like --stream-name or -h once stripped of dashes.
        if raw_tok.startswith("--"):
            flag = raw_tok.lstrip("-")
            if flag in active_allow or all(part in active_allow for part in flag.split("-")):
                continue
        for piece in SPLIT_PUNCT_RE.split(raw_tok):
            piece = piece.strip(".")
            if not piece or not re.search(r"[A-Za-z]{2,}", piece):
                continue
            if piece in active_allow:
                continue
            # Allow hyphenated combinations of allowlisted tokens (e.g. xdg-desktop-portal, install-service).
            if "-" in piece and all(
                not part or not re.search(r"[A-Za-z]{2,}", part) or part in active_allow
                for part in piece.split("-")
            ):
                continue
            # Allow dotted identifiers whose segments are allowlisted (e.g. solstone.app, /app/import).
            if "." in piece and all(
                not part or not re.search(r"[A-Za-z]{2,}", part) or part in active_allow
                for part in piece.split(".")
            ):
                continue
            # Allow synthetic file names like sample-01.png, export-part-1.zip.
            if piece.endswith((".zip", ".tgz", ".png", ".md", ".txt", ".json", ".toml", ".svg", ".xml")):
                stem = piece.rsplit(".", 1)[0]
                if stem in EXPLICIT_ALLOWLIST or re.fullmatch(r"[a-z0-9_-]+", stem) and stem.startswith(("sample", "export", "notes", "shot", "config")):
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
        "words": ["amber", "river"],
    }


def sample_catalog() -> dict:
    return {
        "status": "ok",
        "catalog": {
            "version": 1,
            "syncs": [{
                "slug": "email",
                "name": "email",
                "description": "Messages",
                "icon": "mail",
                "status": "connected",
                "status_label": "connected",
                "href": "/app/sources/email",
                "synonyms": [],
            }],
            "importers": [{
                "slug": "old_blogs",
                "name": "old blogs",
                "description": "Blog posts",
                "icon": "rss",
                "scope_label": "blog export",
                "categories": [],
                "synonyms": [],
                "family": ["WordPress"],
                "popular": True,
                "heavy_desktop": False,
                "has_guide": True,
                "accept": None,
                "href": "/app/import/#guide/old_blogs",
            }],
            "devices": [{
                "client_id": "mac-1",
                "label": "Work Mac",
                "platform": "macos",
                "kind": "desktop",
            }],
            "devices_unavailable": False,
            "device_sources": [{
                "slug": "location",
                "name": "location",
                "description": "Places",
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
        "scope": "demo",
        "pins": [{
            "tile_id": "demo-tile",
            "manifest_cid": "bafkdemo",
            "name": "Demo Tile",
            "origin": {"kind": "owner_file"},
            "icons": [],
        }],
    }


def gtk_scenarios() -> list[dict]:
    mark = sample_mark()
    cat = sample_catalog()
    tiles = sample_tiles_doc()
    return [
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
        {"name": "obsidian_off", "page": "obsidian", "fixture": {"paired": True, "health": "connected", "obsidian_configured": False, "discovery_vaults": ["Notes"], "mark": mark}, "png": False},
        {"name": "screenshots_attention", "page": "screenshots", "fixture": {"paired": True, "health": "connected", "screenshots_configured": True, "screenshots": "needs_attention", "mark": mark}, "png": True},
        {"name": "folders_off", "page": "folders", "fixture": {"paired": True, "health": "connected", "folders_configured": False, "mark": mark}, "png": False},
        {"name": "claude_code_off", "page": "claude_code", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "codex_off", "page": "codex", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "import_mixed", "page": "import", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": True},
        {"name": "add_more_ok", "page": "add_more", "fixture": {"paired": True, "health": "connected", "mark": mark, "catalog": cat}, "png": True},
        {"name": "journal_paired", "page": "journal", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "help", "page": "help", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": False},
        {"name": "glow_guide", "page": "glow_guide", "fixture": {"paired": True, "health": "connected", "mark": mark}, "png": True},
    ]


def cli_invocations() -> list[list[str]]:
    return [
        ["--help"],
        ["run", "--help"],
        ["setup", "--help"],
        ["confirm", "--help"],
        ["doctor", "--help"],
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

    expected_catalog, expected_plurals = catalog_counts()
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
            check_text(f"catalog:{msg_id}", val, violations)
        for item in probe["plural_checks"]:
            check_text(f"plural:{item['id']}[one]", item["one"], violations)
            check_text(f"plural:{item['id']}[other]", item["other"], violations)
            if item["one"] == item["other"]:
                violations.append(f"plural:{item['id']}: [one] and [other] rendered identically: {item['one']!r}")
        for surface, items in probe["surfaces"].items():
            for idx, val in enumerate(items):
                check_text(f"probe.{surface}[{idx}]", val, violations)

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
        for surface, items in win_models["surfaces"].items():
            if not items:
                violations.append(f"win_models.{surface}: empty output")
            for idx, val in enumerate(items):
                check_text(f"win_models.{surface}[{idx}]", val, violations)

        # 3. CLI invocations (doctor exits 1 on headless synthetic env; that is expected).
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
            combined = res.stdout + ("\n" + res.stderr if argv != ["doctor"] else "")
            is_help = "--help" in argv
            for line_no, line in enumerate(combined.splitlines(), 1):
                check_text(
                    f"cli:{' '.join(argv)}:{line_no}",
                    line,
                    violations,
                    allow_cli_help=is_help,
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
