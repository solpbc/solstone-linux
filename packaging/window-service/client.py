#!/usr/bin/python3 -IS
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (c) 2026 sol pbc

"""Private WebKit launch adapter for systemd 255. Never run at privilege.
The distribution launcher inside this namespace has already started each
fixed worker. Only IPC, sealed metadata and the engine filter cross over.
"""
import array
import os
import re
import signal
import socket
import stat
import struct
import sys

WEB = "/opt/solstone-webkit/libexec/webkitgtk-6.0/WebKitWebProcess"
PROXY = "/usr/bin/xdg-dbus-proxy"
PROBE = ["--unshare-user", "--ro-bind", "/", "/", "--", "/usr/bin/true"]
RUNTIME = b"/tmp/runtime/webkitgtk/"
HEADER = struct.Struct("24s24s24s")


def require(condition):
    if not condition:
        raise ValueError("unexpected sandbox operation")


def number(value):
    require(re.fullmatch("[1-9][0-9]{0,18}", value))
    return int(value)


def packet(fd, limit):
    data = os.pread(fd, limit + 1, 0)
    require(0 < len(data) <= limit and data.endswith(b"\0"))
    return data[:-1].split(b"\0")


def operation(v):
    if v == PROBE:
        return "probe"
    require(len(v) in (5, 6) and v[0] == "--args" and v[2] == "--")
    number(v[1])
    if len(v) == 5:
        require(v[3] == PROXY and v[4].startswith("--args="))
        number(v[4][7:])
        return "proxy"
    require(v[3] == WEB)
    number(v[4])
    number(v[5])
    return "web"


def endpoint(args, prefix, target):
    paths = [arg for arg in args if arg.startswith(RUNTIME + prefix)]
    if not paths:
        require(RUNTIME + target not in args)
        return b""
    path, = paths
    i = args.index(path)
    require(i > 0 and args[i-1] in (b"--ro-bind", b"--ro-bind-try")
            and args[i+1] == RUNTIME + target)
    name = path.removeprefix(RUNTIME)
    require(re.fullmatch(prefix + b"[a-zA-Z0-9]{6}", name))
    return name


def request(v, proxy):
    args = packet(int(v[1]), 262144)
    for flag in (b"--seccomp", b"--unshare-uts", b"--unshare-pid", b"--new-session", b"/.flatpak-info"):
        require(args.count(flag) == 1)
    code = os.pread(int(args[args.index(b"--seccomp")+1]), 32769, 0)
    require(0 < len(code) <= 32768 and len(code) % 8 == 0)
    idx = args.index(b"/.flatpak-info")
    require(idx >= 2 and args[idx-2] == b"--ro-bind-data")
    info = int(args[idx-1])
    bus = a11y = b""
    if proxy:
        fd = int(v[4][7:])
        params = packet(fd, 8192)
        require(params[0].startswith(b"--fd=") and params[3] == b"--filter")
        ident = params[0][5:]
        sync = number(ident.decode("ascii"))
        require(stat.S_ISFIFO(os.fstat(sync).st_mode))
        fds = [sync, info, fd]
    else:
        require(args.count(b"--unshare-net") == 1)
        ident = v[4].encode("ascii")
        bus = endpoint(args, b"bus-proxy-", b"bus")
        a11y = endpoint(args, b"a11y-proxy-", b"at-spi-bus")
        fds = [int(v[5]), info]
    require(len(set(fds)) == len(fds) and min(fds) > 2)
    return HEADER.pack(ident, bus, a11y), code, array.array("i", fds)


def receive(conn, expected):
    payload, ancillary, flags, _ = conn.recvmsg(len(expected), 128)
    require(not flags and payload == expected)
    (level, kind, raw), = ancillary
    require(level == socket.SOL_SOCKET and kind == socket.SCM_CREDENTIALS)
    pid, uid, gid = struct.unpack("3i", raw)
    require(pid > 1 and uid == os.getuid() and gid == os.getgid())
    return pid


def main(v):
    signal.alarm(6)
    require(os.getuid() == os.geteuid() >= 1000 and not os.getgroups())
    role = operation(v)
    with socket.socket(socket.AF_UNIX, socket.SOCK_SEQPACKET) as conn:
        conn.setsockopt(socket.SOL_SOCKET, socket.SO_PASSCRED, 1)
        if role == "probe":
            conn.connect("/run/probe")
            receive(conn, b"passed")
            return
        header, code, fds = request(v, role == "proxy")
        if role == "proxy":
            conn.connect("/run/proxy")
        elif os.path.exists("/run/renderer"):
            conn.connect("/run/renderer")
        else:
            conn.connect("\0solstone-renderer")
        pid = receive(conn, b"ready")
        sent = conn.sendmsg([header, code], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, fds)])
        require(sent == len(header) + len(code))
        require(receive(conn, code) == pid)
        conn.sendall(b"\0")


if __name__ == "__main__":
    main(sys.argv[1:])
