#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-only
"""Exercise the installed journal host, on a display, without pairing an owner."""
import argparse
import contextlib
import http.server
import os
import queue
import selectors
import socketserver
import subprocess
import sys
import threading
import time

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("viewer")
parser.add_argument("--user-links", action="store_true",
                    help="Exercise real link activation on a test X11 display (xdotool required)")
parser.add_argument("--private-link-bus", action="store_true", help=argparse.SUPPRESS)
args = parser.parse_args()
if not args.private_link_bus:
    raise SystemExit(subprocess.call(["dbus-run-session", "--", sys.executable, __file__,
                                      *sys.argv[1:], "--private-link-bus"]))
outside_actions = queue.Queue()
test_links = ["https://services.solstone.app/", "https://solstone.app/guide/"]
painted = threading.Event()
frame_loaded = threading.Event()
outside_connection = threading.Event()
reject_with_503 = threading.Event()
request_lock = threading.Lock()
request_count = 0
tiles_events = queue.Queue()
tile_open_calls = queue.Queue()
tile_locked_event = threading.Event()


def escape_ere(text):
    special = set(r"\.^$*+?()[]{}|")
    return "".join(("\\" + ch) if ch in special else ch for ch in text)


def test_bus_services(with_portal):
    # Private test bus captures Observer1 tile calls (and OpenURI when --user-links is set).
    from gi.repository import Gio, GLib
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    if with_portal:
        result = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                               "RequestName", GLib.Variant("(su)", ("org.freedesktop.portal.Desktop", 4)),
                               None, Gio.DBusCallFlags.NONE, 2000, None)
        assert result.unpack() == (1,)
        interface = Gio.DBusNodeInfo.new_for_xml("""<node><interface name="org.freedesktop.portal.OpenURI">
            <method name="OpenURI"><arg type="s" direction="in"/><arg type="s" direction="in"/>
            <arg type="a{sv}" direction="in"/><arg type="o" direction="out"/></method></interface></node>""")
        def opened(_bus, _sender, _path, _interface, _method, parameters, invocation):
            outside_actions.put(parameters.unpack()[1])
            invocation.return_value(GLib.Variant("(o)", ("/org/freedesktop/portal/desktop/request/smoke",)))
        bus.register_object("/org/freedesktop/portal/desktop", interface.interfaces[0], opened, None, None)

    obs_result = bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                               "RequestName", GLib.Variant("(su)", ("org.solpbc.solstone.Observer1", 4)),
                               None, Gio.DBusCallFlags.NONE, 2000, None)
    assert obs_result.unpack() == (1,)
    obs_iface = Gio.DBusNodeInfo.new_for_xml("""<node><interface name="org.solpbc.solstone.Observer1">
        <method name="TileOpen"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
        <method name="TileLocked"></method>
        <method name="AuthCancel"><arg type="s" direction="in"/><arg type="s" direction="out"/></method>
        <method name="ImportReconcile"><arg type="s" direction="out"/></method>
    </interface></node>""")
    def obs_call(_bus, _sender, _path, _interface, method, parameters, invocation):
        if method == "TileOpen":
            tile_id = parameters.unpack()[0]
            tile_open_calls.put(tile_id)
            invocation.return_value(GLib.Variant("(s)", ('{"status":"opened"}',)))
        elif method == "TileLocked":
            tile_locked_event.set()
            invocation.return_value(None)
        else:
            invocation.return_value(GLib.Variant("(s)", ('{}',)))
    bus.register_object("/org/solpbc/solstone/Observer1", obs_iface.interfaces[0], obs_call, None, None)
    loop = GLib.MainLoop()
    threading.Thread(target=loop.run, daemon=True).start()
    return bus, loop


class OutsideSite(socketserver.BaseRequestHandler):
    def handle(self):
        outside_connection.set()


class Page(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        global request_count
        with request_lock:
            request_count += 1
        if reject_with_503.is_set():
            self.send_error(503)
            return
        if self.path.startswith("/_bridge/bootstrap?"):
            self.send_response(303)
            if self.path.endswith("tiles"):
                dest = "/tiles-live"
            elif self.path.endswith("ok"):
                dest = "/page"
            elif self.path.endswith("missing"):
                dest = "/missing"
            else:
                dest = "/unavailable"
            self.send_header("Location", dest)
            self.end_headers()
        elif self.path == "/tiles-live":
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(b"""<!doctype html><title>tiles live</title><script>
              const tileId = 'tl_0123456789abcdef01234567';
              const syncHasTile = Boolean(window.solstoneJournalHost && window.solstoneJournalHost.types.includes('tile.open'));
              let leakedToken = null;
              const origDispatch = window.dispatchEvent.bind(window);
              window.dispatchEvent = function(ev) {
                if (ev && typeof ev.type === 'string' && ev.type.startsWith('solstone-tiles-') && ev.detail && ev.detail.token) {
                  leakedToken = ev.detail.token;
                }
                return origDispatch(ev);
              };
              async function report(phase) {
                const host = window.solstoneJournalHost;
                const hasTile = Boolean(host && host.types.includes('tile.open'));
                const reply = host ? await host.send({type:'tile.open', id:'id-' + phase, tileId}) : null;
                let forged = 'none';
                if (leakedToken) {
                  try {
                    await window.webkit.messageHandlers.journalImport.postMessage(JSON.stringify({
                      nonce: leakedToken,
                      message: null
                    }));
                    forged = 'accepted';
                  } catch (err) {
                    const msg = String(err && err.message ? err.message : err);
                    forged = msg.includes('unavailable') && !msg.includes('invalid message')
                      ? 'rejected'
                      : 'unexpected:' + msg;
                  }
                }
                let cguard = 'none';
                if (phase === 'off' && leakedToken) {
                  origDispatch(new CustomEvent('solstone-tiles-' + leakedToken, {
                    detail: { token: leakedToken, tiles: true }
                  }));
                  const guardReply = await host.send({type:'tile.open', id:'c-guard-id', tileId});
                  cguard = (guardReply && guardReply.type === 'unsupported' && guardReply.id === 'c-guard-id')
                    ? 'blocked'
                    : 'unexpected:' + JSON.stringify(guardReply);
                }
                if (phase === 'on') {
                  window.dispatchEvent(new CustomEvent('sol-dashboard-lock-engaged'));
                }
                await fetch('/tiles-report?phase=' + encodeURIComponent(phase)
                  + '&has=' + (hasTile ? '1' : '0')
                  + '&sync=' + (syncHasTile ? '1' : '0')
                  + '&type=' + encodeURIComponent(reply ? reply.type : '')
                  + '&status=' + encodeURIComponent(reply && reply.status ? reply.status : '')
                  + '&forged=' + encodeURIComponent(forged)
                  + '&cguard=' + encodeURIComponent(cguard));
              }
              window.addEventListener('DOMContentLoaded', async () => {
                await report('init');
                if (syncHasTile) return;
                let step = 0;
                const iv = setInterval(async () => {
                  const has = window.solstoneJournalHost.types.includes('tile.open');
                  if (step === 0 && has) {
                    step = 1;
                    await report('on');
                  } else if (step === 1 && !has) {
                    step = 2;
                    clearInterval(iv);
                    await report('off');
                  }
                }, 40);
              });
            </script>""")
        elif self.path.startswith("/tiles-report?"):
            tiles_events.put(self.path)
            self.send_response(204)
            self.end_headers()
        elif self.path == "/page":
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            page = """<!doctype html><title>journal fixture</title>
              <a id="outside" href="https://127.0.0.1:PORT/fixture">outside</a>
              <a id="services" href="SERVICES">services</a><a id="help" href="GUIDE">guide</a>
              <iframe src="/embedded-check"></iframe>
              <script>requestAnimationFrame(async () => {
                const host = window.solstoneJournalHost;
                if (!host || host.version !== 2) return;
                const unknown = await host.send({type:'smoke.future', id:'smoke-id', extra:true});
                if (unknown.type !== 'unsupported' || unknown.id !== 'smoke-id') return;
                document.getElementById('outside').click();
                document.getElementById('services').focus();
                setTimeout(() => fetch('/painted?host=' + String(window.solstoneJournalExternalNavigation)), 400);
              });</script>"""
            self.wfile.write(page.replace("PORT", str(outside.server_address[1]))
                             .replace("SERVICES", test_links[0]).replace("GUIDE", test_links[1]).encode())
        elif self.path == "/embedded-check":
            frame_loaded.set()
            self.send_response(200)
            self.send_header("Content-Type", "text/html")
            self.end_headers()
            self.wfile.write(b"<!doctype html><title>frame fixture</title>")
        elif self.path == "/painted?host=1":
            if "SolstoneJournalExternal/1" in self.headers.get("User-Agent", ""):
                painted.set()
            self.send_response(204)
            self.end_headers()
        else:
            self.send_error(503 if self.path == "/unavailable" else 404)


with contextlib.ExitStack() as cleanup:
    bus, event_loop = test_bus_services(with_portal=args.user_links)
    cleanup.callback(event_loop.quit)
    outside = cleanup.enter_context(socketserver.TCPServer(("127.0.0.1", 0), OutsideSite))
    threading.Thread(target=outside.serve_forever, daemon=True).start()
    cleanup.callback(outside.shutdown)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Page)
    cleanup.callback(server.server_close)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    cleanup.callback(server.shutdown)
    # Pre-load "present" and pre-load "tiles 1" (before any bootstrap URL) must fail closed with EOF.
    for cmd in (b"present\n", b"tiles 1\n"):
        preload_child = subprocess.Popen([args.viewer], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        cleanup.callback(preload_child.wait)
        cleanup.callback(preload_child.kill)
        with selectors.DefaultSelector() as preload_selector:
            preload_selector.register(preload_child.stdout, selectors.EVENT_READ)
            preload_child.stdin.write(cmd)
            preload_child.stdin.flush()
            if not preload_selector.select(8) or os.read(preload_child.stdout.fileno(), 1) != b"":
                raise SystemExit(f"pre-load {cmd!r} did not fail closed with EOF")
        if preload_child.wait(timeout=8) != 0:
            raise SystemExit(f"pre-load {cmd!r} child exited non-zero")

    # Live tiles flip check: SOLSTONE_JOURNAL_TILES unset -> tiles 1 (live, no reload) -> tiles 0 -> tiles 1 + reload.
    tiles_env = dict(os.environ)
    tiles_env.pop("SOLSTONE_JOURNAL_TILES", None)
    tiles_child = subprocess.Popen([args.viewer], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=tiles_env)
    cleanup.callback(tiles_child.wait)
    cleanup.callback(tiles_child.kill)
    base = f"http://127.0.0.1:{server.server_port}"
    with selectors.DefaultSelector() as selector:
        selector.register(tiles_child.stdout, selectors.EVENT_READ)
        tiles_child.stdin.write(f"{base}/_bridge/bootstrap?token=tiles\n".encode())
        tiles_child.stdin.flush()
        if not selector.select(8) or os.read(tiles_child.stdout.fileno(), 1) != b"+":
            raise SystemExit("tiles viewer failed to open")
        init_report = tiles_events.get(timeout=8)
        if "phase=init&has=0&sync=0&type=unsupported" not in init_report:
            raise SystemExit(f"expected tiles off on initial load, got {init_report}")
        tiles_child.stdin.write(b"tiles 1\n")
        tiles_child.stdin.flush()
        if not selector.select(8) or os.read(tiles_child.stdout.fileno(), 1) != b"+":
            raise SystemExit("tiles viewer failed to ack tiles 1")
        on_report = tiles_events.get(timeout=8)
        if "phase=on&has=1&sync=0&type=tile.result&status=opened&forged=rejected" not in on_report:
            raise SystemExit(f"expected live tiles on + rejected forged nonce, got {on_report}")
        if tile_open_calls.get(timeout=5) != "tl_0123456789abcdef01234567":
            raise SystemExit("TileOpen did not reach Observer1 on test bus")
        if not tile_locked_event.wait(5):
            raise SystemExit("sol-dashboard-lock-engaged did not invoke TileLocked on test bus")
        tiles_child.stdin.write(b"tiles 0\n")
        tiles_child.stdin.flush()
        if not selector.select(8) or os.read(tiles_child.stdout.fileno(), 1) != b"+":
            raise SystemExit("tiles viewer failed to ack tiles 0")
        off_report = tiles_events.get(timeout=8)
        if "phase=off&has=0&sync=0&type=unsupported" not in off_report or "&cguard=blocked" not in off_report:
            raise SystemExit(f"expected live tiles off + C-side guard block, got {off_report}")
        if not tile_open_calls.empty():
            raise SystemExit("forged tiles-on event crossed C-side guard into TileOpen")
        # Flip back ON and navigate/reload to verify updated user script advertises tile.open synchronously at document start.
        tiles_child.stdin.write(b"tiles 1\n")
        tiles_child.stdin.flush()
        if not selector.select(8) or os.read(tiles_child.stdout.fileno(), 1) != b"+":
            raise SystemExit("tiles viewer failed to ack second tiles 1")
        tiles_child.stdin.write(f"{base}/_bridge/bootstrap?token=tiles\n".encode())
        tiles_child.stdin.flush()
        if not selector.select(8) or os.read(tiles_child.stdout.fileno(), 1) != b"+":
            raise SystemExit("tiles viewer failed to reload after tiles 1")
        reload_report = tiles_events.get(timeout=8)
        if "phase=init&has=1&sync=1&type=tile.result&status=opened" not in reload_report:
            raise SystemExit(f"expected reload after tiles 1 to start synchronously with tile.open, got {reload_report}")
        if tile_open_calls.get(timeout=5) != "tl_0123456789abcdef01234567":
            raise SystemExit("reload TileOpen did not reach Observer1 on test bus")
    tiles_child.stdin.close()
    tiles_child.wait(timeout=8)

    child = subprocess.Popen([args.viewer], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    cleanup.callback(child.wait)
    cleanup.callback(child.kill)
    base = f"http://127.0.0.1:{server.server_port}"
    present_checked = False
    with selectors.DefaultSelector() as selector:
        selector.register(child.stdout, selectors.EVENT_READ)
        for target, reply in (("ok", b"+"), ("ok", b"+"), ("missing", b"+"), ("unavailable", b"-")):
            child.stdin.write(f"{base}/_bridge/bootstrap?token={target}\n".encode())
            child.stdin.flush()
            if not selector.select(8) or os.read(child.stdout.fileno(), 1) != reply:
                raise SystemExit("viewer failed to acknowledge " + target)
            if target == "ok" and not painted.wait(5):
                raise SystemExit("journal script or host identification failed")
            if target == "ok" and not present_checked:
                present_checked = True
                with request_lock:
                    count_before = request_count
                reject_with_503.set()
                try:
                    child.stdin.write(b"present\n")
                    child.stdin.flush()
                    if not selector.select(8) or os.read(child.stdout.fileno(), 1) != b"+":
                        raise SystemExit("viewer failed to acknowledge present")
                    time.sleep(0.2)
                    with request_lock:
                        count_after = request_count
                    if count_after != count_before:
                        raise SystemExit(
                            f"present triggered unexpected HTTP requests: {count_before} -> {count_after}"
                        )
                finally:
                    reject_with_503.clear()
            if target == "ok" and args.user_links:
                expected_title = os.environ.get("SOLSTONE_JOURNAL_TITLE") or "your journal"
                window = subprocess.check_output(
                    ["xdotool", "search", "--onlyvisible", "--name", f"^{escape_ere(expected_title)}$"],
                    text=True,
                ).splitlines()[-1]
                subprocess.run(["xdotool", "windowfocus", "--sync", window], check=True)
                for index, url in enumerate(test_links):
                    if index:
                        subprocess.run(["xdotool", "key", "Tab"], check=True)
                    subprocess.run(["xdotool", "key", "Return"], check=True)
                    if outside_actions.get(timeout=5) != url:
                        raise SystemExit("outside link did not reach the system handler")
            painted.clear()
    if frame_loaded.is_set():
        raise SystemExit("journal viewer admitted an embedded document")
    if outside_connection.is_set():
        raise SystemExit("an untrusted outside navigation connected to a different origin")
    print("outside connection blocked, first open, same-window reopen, host identification and failed navigation passed")
