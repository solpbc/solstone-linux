// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#include "glow_editor.h"
#include <X11/Xlib.h>
#include <X11/Xatom.h>

/* A second X client owns both selections. Even a transient handoff sends
 * SelectionClear, including while GTK is tearing the editor down. */
static void check_owner(Display *display, Window owner, Atom clipboard, gboolean control) {
    XEvent event;
    XSync(display, False);
    g_assert_cmpuint(XGetSelectionOwner(display, clipboard), ==, owner);
    g_assert_cmpint(XGetSelectionOwner(display, XA_PRIMARY) != owner, ==, control);
    g_assert_cmpint(XCheckTypedEvent(display, SelectionClear, &event), ==, control);
    if (control) g_assert_cmpuint(event.xselectionclear.selection, ==, XA_PRIMARY);
}

static void select_text(GtkTextBuffer *buffer, int end) {
    GtkTextIter a, b;
    gtk_text_buffer_get_iter_at_offset(buffer, &a, 1);
    gtk_text_buffer_get_iter_at_offset(buffer, &b, end);
    gtk_text_buffer_select_range(buffer, &a, &b);
    g_assert_true(gtk_text_buffer_get_selection_bounds(buffer, &a, &b));
    g_autofree char *selected = gtk_text_buffer_get_text(buffer, &a, &b, TRUE);
    g_assert_cmpstr(selected, ==, end == 2 ? "b" : "bc");
    gdk_display_sync(gdk_display_get_default());
}

static void exercise(Display *display, gboolean control) {
    Window owner = XCreateSimpleWindow(display, DefaultRootWindow(display), 0, 0, 1, 1, 0, 0, 0);
    Atom clipboard = XInternAtom(display, "CLIPBOARD", False);
    XSetSelectionOwner(display, XA_PRIMARY, owner, CurrentTime);
    XSetSelectionOwner(display, clipboard, owner, CurrentTime);
    check_owner(display, owner, clipboard, FALSE);

    GtkWidget *window = gtk_window_new();
    GtkWidget *view = control ? gtk_text_view_new() : glow_editor_new();
    GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(view));
    gtk_window_set_child(GTK_WINDOW(window), view);
    gtk_window_present(GTK_WINDOW(window));
    g_assert_true(gtk_widget_get_realized(view));
    gtk_text_buffer_set_text(buffer, "abcd", -1);
    select_text(buffer, 2);
    check_owner(display, owner, clipboard, control);
    if (!control) {
        g_object_ref(view);
        gtk_window_set_child(GTK_WINDOW(window), NULL);
        g_assert_false(gtk_widget_get_realized(view));
        gtk_window_set_child(GTK_WINDOW(window), view);
        g_object_unref(view);
        g_assert_true(gtk_widget_get_realized(view));
        select_text(buffer, 3);
        check_owner(display, owner, clipboard, FALSE);
    }
    gtk_window_destroy(GTK_WINDOW(window));
    gdk_display_sync(gdk_display_get_default());
    if (!control) check_owner(display, owner, clipboard, FALSE);
    XDestroyWindow(display, owner);
}

int main(void) {
    gtk_init();
    Display *display = XOpenDisplay(NULL);
    g_assert_nonnull(display);
    exercise(display, TRUE);
    exercise(display, FALSE);
    exercise(display, FALSE);
    XCloseDisplay(display);
}
