#!/usr/bin/env python3
"""Build the tile-viewer library, the tile window helper, PRIMARY preload, and unit test.

Default link mode uses webkit6_abi.h plus the host libsoup and
``--allow-shlib-undefined`` against an extracted release's WebKit lib dir.
``--sdk`` switches to the journal SDK headers (``SOLSTONE_HAVE_WEBKIT_HEADERS``).
"""

import argparse
import os
import shlex
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_WEBKIT_LIB = Path("/opt/solstone-journal-dist/opt/solstone-webkit/lib")
HOST_SOUP = Path("/lib64/libsoup-3.0.so.0")


def pkg_config(*args):
    output = subprocess.check_output(["pkg-config", *args], text=True)
    return shlex.split(output)


def run(argv):
    print("+", " ".join(argv), flush=True)
    subprocess.run(argv, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--webkit-lib-dir", type=Path, default=None)
    parser.add_argument("--sdk", type=Path, default=None)
    parser.add_argument("--out", type=Path, default=HERE / "out")
    parser.add_argument("--glow", action="store_true")
    options = parser.parse_args()

    out = options.out
    out.mkdir(parents=True, exist_ok=True)
    cc = os.environ.get("CC", "cc")
    cflags = [
        "-O2",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-fstack-protector-strong",
        "-D_FORTIFY_SOURCE=2",
        "-fPIE",
    ]
    gtk_cflags = pkg_config("--cflags", "gtk4", "gio-2.0", "gio-unix-2.0")
    gtk_libs = pkg_config("--libs", "gtk4", "gio-2.0", "gio-unix-2.0")
    includes = ["-I", str(HERE)]
    soup_link = []

    lib_dir = options.webkit_lib_dir
    if options.sdk is not None:
        sdk = options.sdk
        if lib_dir is None:
            lib_dir = sdk / "opt/solstone-webkit/lib"
        includes.extend(
            [
                "-DSOLSTONE_HAVE_WEBKIT_HEADERS",
                "-I",
                str(sdk / "include/webkitgtk-6.0"),
                "-I",
                str(sdk / "include/libsoup-3.0"),
            ]
        )
        soup_link.extend(["-L", str(sdk / "link"), "-l:libsoup-3.0.so.0"])
    else:
        if lib_dir is None:
            lib_dir = DEFAULT_WEBKIT_LIB
        if not HOST_SOUP.is_file():
            raise SystemExit(f"host libsoup not found: {HOST_SOUP}")
        soup_link.append(str(HOST_SOUP))

    if not lib_dir.is_dir():
        raise SystemExit(f"webkit lib dir not found: {lib_dir}")
    webkit = lib_dir / "libwebkitgtk-6.0.so.4"
    jsc = lib_dir / "libjavascriptcoregtk-6.0.so.1"
    if not webkit.is_file() or not jsc.is_file():
        raise SystemExit(f"bundled WebKitGTK sonames missing under {lib_dir}")

    host_obj = out / "solstone_tile_host.o"
    run(
        [
            cc,
            *cflags,
            "-c",
            str(HERE / "solstone_tile_host.c"),
            "-o",
            str(host_obj),
            *includes,
            *gtk_cflags,
        ]
    )
    seal_obj = out / "tile_seal.o"
    run(
        [
            cc,
            *cflags,
            "-c",
            str(HERE / "tile_seal.c"),
            "-o",
            str(seal_obj),
            *includes,
            *gtk_cflags,
        ]
    )
    archive = out / "libsolstone_tile_host.a"
    run(["ar", "rcs", str(archive), str(host_obj), str(seal_obj)])

    block_obj = out / "block_primary.o"
    run(
        [
            cc,
            *cflags,
            "-fPIC",
            "-c",
            str(HERE / "block_primary.c"),
            "-o",
            str(block_obj),
            *gtk_cflags,
        ]
    )
    preload = out / "libsol_block_primary.so"
    run(
        [
            cc,
            "-shared",
            "-o",
            str(preload),
            str(block_obj),
            *gtk_libs,
            "-ldl",
            "-Wl,-z,relro,-z,now",
        ]
    )

    webkit_link = [
        "-L",
        str(lib_dir),
        "-Wl,--allow-shlib-undefined",
        "-Wl,-z,relro,-z,now",
        "-l:libwebkitgtk-6.0.so.4",
        "-l:libjavascriptcoregtk-6.0.so.1",
        *soup_link,
        *gtk_libs,
        "-ldl",
        "-lm",
    ]

    # The shipped helper finds WebKit through the launcher's LD_LIBRARY_PATH,
    # so it carries no rpath.
    tile_bin = out / "tile"
    run(
        [
            cc,
            *cflags,
            "-pie",
            *(["-DSOLSTONE_GLOW"] if options.glow else []),
            str(HERE / "tile_window.c"),
            str(archive),
            "-o",
            str(tile_bin),
            *includes,
            *gtk_cflags,
            *webkit_link,
        ]
    )

    test_bin = out / "test_tile_host"
    run(
        [
            cc,
            *cflags,
            str(HERE / "test_tile_host.c"),
            str(archive),
            "-o",
            str(test_bin),
            *includes,
            *gtk_cflags,
            "-Wl,--disable-new-dtags",
            f"-Wl,-rpath,{lib_dir}",
            *webkit_link,
        ]
    )
    print(f"built {archive}")
    print(f"built {preload}")
    print(f"built {tile_bin}")
    print(f"built {test_bin}")


if __name__ == "__main__":
    main()
