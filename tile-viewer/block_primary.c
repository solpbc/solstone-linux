// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Process-scoped guard for solstone-linux's dedicated `tile-viewer` GTK4 helper
// process: blocks WebKitGTK's unconditional X11/Wayland PRIMARY selection updates
// (WebEditorClientGtk::updateGlobalSelection pushes script-only DOM selections to
// GdkDisplay's primary clipboard even with javascript-can-access-clipboard=FALSE
// and TextInteraction=FALSE). Leaves explicit CLIPBOARD (Ctrl+C) untouched.
//
// Long-term preferred fix: gate WebEditorClientGtk::updateGlobalSelection on
// UserGestureIndicator::processingUserGesture() inside solstone-linux's bundled
// WebKitGTK build. Link/preload this only inside the dedicated tile helper process.

#define _GNU_SOURCE
#include <dlfcn.h>
#include <gtk/gtk.h>
#include <string.h>
#include <xcb/xcb.h>

typedef gboolean (*gdk_clipboard_set_content_fn)(GdkClipboard *, GdkContentProvider *);

/* The tile helper refuses to show a tile unless this symbol resolves in its
 * process, which proves the guard was preloaded. */
__attribute__((visibility("default"))) const char sol_block_primary_marker[] = "sol-block-primary-1";

gboolean gdk_clipboard_set_content(GdkClipboard *clipboard, GdkContentProvider *provider) {
    static gdk_clipboard_set_content_fn real_fn = NULL;
    if (!real_fn) {
        real_fn = (gdk_clipboard_set_content_fn)dlsym(RTLD_NEXT, "gdk_clipboard_set_content");
    }
    if (!real_fn) return FALSE;
    if (clipboard) {
        GdkDisplay *disp = gdk_clipboard_get_display(clipboard);
        if (disp && clipboard == gdk_display_get_primary_clipboard(disp)) {
            return FALSE;
        }
    }
    return real_fn(clipboard, provider);
}
/* The X server advertises MIT-SHM but cannot see SysV segments in the
 * helper's private IPC namespace. Mesa's software renderer can then leave
 * stale pixels in both tiles and Glow. Intercept the raw XCB query (not
 * just the extension cache) here in the helper. Querying an empty name
 * gives callers a real cookie and a normal extension-absent reply. */
xcb_query_extension_cookie_t xcb_query_extension(xcb_connection_t *c, uint16_t len, const char *name) {
    __typeof__(&xcb_query_extension) next = dlsym(RTLD_NEXT, "xcb_query_extension");
    if (!next) g_error("Cannot resolve xcb_query_extension");
    static const char shm[] = "MIT-SHM";
    if (len == sizeof(shm) - 1 && memcmp(name, shm, len) == 0) {
        return next(c, 0, "");
    }
    return next(c, len, name);
}
