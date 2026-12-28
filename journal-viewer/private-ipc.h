// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#pragma once
#include <dlfcn.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <xcb/xcb.h>

#ifndef SOL_PRIVATE_IPC
static bool sol_private_ipc;
#define SOL_PRIVATE_IPC sol_private_ipc
#endif

/* The X server advertises MIT-SHM but cannot see SysV segments in the
 * helper's private IPC namespace. Mesa's software renderer can then leave
 * stale pixels in the window. Intercept the raw XCB query (not
 * just the extension cache) here in the helper. Querying an empty name
 * gives callers a real cookie and a normal extension-absent reply. */
xcb_query_extension_cookie_t xcb_query_extension(xcb_connection_t *c, uint16_t len, const char *name) {
    __typeof__(&xcb_query_extension) next = dlsym(RTLD_NEXT, "xcb_query_extension");
    if (!next) abort();
    static const char shm[] = "MIT-SHM";
    if (SOL_PRIVATE_IPC && len == sizeof(shm) - 1 && memcmp(name, shm, len) == 0) {
        return next(c, 0, "");
    }
    return next(c, len, name);
}
