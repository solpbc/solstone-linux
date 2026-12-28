# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Ubuntu 24.04 lacks systemd PrivatePIDs. Use the distribution Bubblewrap
for both layers. Only the children handle WebKit messages, after dropping
all privileges. This supervisor sees only its own children's exit status.
"""
from collections import deque
import os
from pathlib import Path
import socket
import subprocess
import sys
import time

BASE = "/usr/lib/solstone-windows/v1"
ROOT = "/opt/solstone-webkit"
FILTERS = "/run/solstone-filters"
TILE = "\0solstone-renderer"
DISPLAY = "/tmp/.X11-unix/X"


def layout(program):
    args = [program, "--clearenv", "--new-session", "--unshare-uts",
            "--unshare-ipc", "--unshare-pid", "--symlink", "usr/lib", "/lib",
            "--dev", "/dev", "--proc", "/proc", "--perms", "1777", "--tmpfs",
            "/tmp", "--perms", "0755", "--tmpfs", "/run"]
    if os.path.isdir("/usr/lib64"):
        args += ["--symlink", "usr/lib64", "/lib64"]
    for directory in ("/usr", "/tmp/.X11-unix", "/etc", "/opt", ROOT):
        args += ["--perms", "0755", "--dir", directory]
    return args


def readonly(args, *paths):
    for path in paths:
        args += ["--ro-bind", path, path]


def outer(role, screen, uid):
    args = layout("/usr/bin/bwrap")
    args += ["--symlink", "usr/bin", "/bin", "--symlink", "usr/sbin", "/sbin", "--ro-bind", "/usr", "/usr",
             "--ro-bind", "/usr/bin/bwrap", "/real-bwrap",
             "--ro-bind", BASE + "/client", "/usr/bin/bwrap",
             "--ro-bind", "/run/solstone-window-stage/tree", ROOT]
    readonly(args, "/etc/passwd", "/etc/group", "/etc/fonts", "/etc/ld.so.cache",
             DISPLAY + screen)
    if role == "journal":
        readonly(args, "/etc/nsswitch.conf", "/etc/hosts", "/etc/ssl",
                 "/etc/resolv.conf", "/etc/machine-id")
        runtime = "/run/user/" + uid
        args += ["--perms", "0755", "--dir", "/run/user", "--bind", runtime, runtime,
                 "--bind", "/home", "/home"]
    else:
        args += ["--unshare-net", "--ro-bind",
                 "/run/solstone-window-stage/tree/tile/nsswitch.conf", "/etc/nsswitch.conf"]
    return args


def inner(kind, journal, screen, uid):
    args = layout("/real-bwrap")
    args += ["--die-with-parent", "--unshare-net", "--ro-bind", BASE + "/worker", "/worker",
             "--symlink", "/proc/self/fd/61", "/.flatpak-info"]
    readonly(args, "/usr/lib", "/usr/share", "/etc/fonts", "/etc/ld.so.cache",
             "/etc/nsswitch.conf", "/etc/passwd", "/etc/group")
    if os.path.isdir("/usr/lib64"):
        readonly(args, "/usr/lib64")
    if kind == "probe":
        args += ["--ro-bind", "/usr/bin/true", "/check"]
    elif kind == "proxy" and journal:
        args += ["--ro-bind", "/usr/bin/xdg-dbus-proxy", "/proxy",
                 "--perms", "0755", "--dir", "/run/user",
                 "--perms", "0755", "--dir", "/tmp/runtime",
                 "--bind", FILTERS, "/tmp/runtime/webkitgtk"]
        readonly(args, "/run/user/" + uid)
    elif kind == "web":
        readonly(args, DISPLAY + screen, ROOT + "/lib", ROOT + "/share",
                 ROOT + "/libexec", ROOT + "/fallback")
        if journal:
            args += ["--ro-bind", FILTERS, "/proxies"]
    else:
        raise ValueError()
    return args


def listen(name, uid, gid):
    listener = socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    listener.bind(name)
    if name != TILE:
        os.chmod(name, 0o600)
        os.chown(name, int(uid), int(gid))
    listener.listen(4)
    return listener


def supervise(fields):
    screen, role, uid, gid, _, _ = fields
    journal = role == "journal"
    if Path("/proc/1/comm").read_text() != "bwrap\n":
        raise ValueError()
    sockets = {"web": listen("/run/renderer" if journal else TILE, uid, gid)}
    if journal:
        os.mkdir(FILTERS, 0o700)
        os.chown(FILTERS, int(uid), int(gid))
        for kind in ("probe", "proxy"):
            sockets[kind] = listen("/run/" + kind, uid, gid)

    children = {}
    def start(kind):
        args = inner(kind, journal, screen, uid)
        args += ["--", "/worker", kind, *fields]
        child = subprocess.Popen(args, stdin=sockets[kind], stderr=subprocess.DEVNULL, env={})
        children[child.pid] = kind, child

    for kind in sockets:
        start(kind)
    start("web")  # A navigation may start a new web process before the old one exits.
    if journal:
        # WebKit needs the new filtered endpoints before releasing the old proxy.
        start("proxy")
    host = subprocess.Popen([BASE + "/worker", "host", *fields], env={})
    os.close(0)
    recent = deque()
    while True:
        pid, status = os.wait()
        result = os.waitstatus_to_exitcode(status)
        if pid == host.pid:
            host.returncode = result
            return result if result >= 0 else 1
        kind, child = children.pop(pid)
        child.returncode = result
        # Never restart the single startup check. The web and proxy roles
        # may be replaced after a crash or a navigation to a new origin.
        if kind == "probe":
            sockets[kind].close()
            continue
        now = time.monotonic()
        while recent and now - recent[0] >= 10:
            recent.popleft()
        if len(recent) >= 12:
            return 1
        recent.append(now)
        start(kind)


def main(action, *fields):
    screen, role, uid, gid, verifier, group = fields
    if (role not in ("tile", "journal") or os.getuid() or os.geteuid()
            or not all(s.isascii() and s.isdecimal() for s in (screen, uid, gid, verifier, group))
            or int(screen) >= 100 or int(uid) < 1000 or not int(gid)):
        raise ValueError()
    if action == "outer":
        args = outer(role, screen, uid)
        args += ["--", "/usr/bin/python3", "-IS", BASE + "/legacy.py", "inner", *fields]
        os.execve(args[0], args, {})
    if action != "inner":
        raise ValueError()
    return supervise(fields)


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
