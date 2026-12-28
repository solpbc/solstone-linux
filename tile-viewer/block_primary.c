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
#define SOL_PRIVATE_IPC true
#include "../journal-viewer/private-ipc.h"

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
