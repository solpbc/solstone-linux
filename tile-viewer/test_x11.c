// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Run against the same X server with and without the dedicated helper preload.
#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <xcb/xcb.h>
#ifdef JOURNAL_TEST
#include "../journal-viewer/private-ipc.h"
#endif

static int check(xcb_connection_t *c, const char *name, uint16_t len, int expected) {
    xcb_query_extension_cookie_t cookie = xcb_query_extension(c, len, name);
    xcb_query_extension_reply_t *reply = xcb_query_extension_reply(c, cookie, NULL);
    int ok = reply && reply->present == expected;
    if (!ok) fprintf(stderr, "expected %.*s present=%d, got %d\n", len, name, expected,
                     reply ? reply->present : -1);
    free(reply);
    return ok;
}

int main(int argc, char **argv) {
    int sealed = argc == 2 && strcmp(argv[1], "--preloaded") == 0;
#ifdef JOURNAL_TEST
    sealed = argc == 2 && strcmp(argv[1], "--private-ipc") == 0;
    sol_private_ipc = sealed;
#endif
    xcb_connection_t *c = xcb_connect(NULL, NULL);
    if (xcb_connection_has_error(c)) {
        fprintf(stderr, "test needs an X display with MIT-SHM and RENDER\n");
        return 1;
    }
    // XCB names are counted, not necessarily NUL-terminated.
    int ok = check(c, "MIT-SHM!", 7, !sealed) && check(c, "RENDER", 6, 1);
    xcb_disconnect(c);
    return ok ? 0 : 1;
}
