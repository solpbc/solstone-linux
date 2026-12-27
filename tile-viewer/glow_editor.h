// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#pragma once
#include <gtk/gtk.h>

/* The editor owns one buffer for its lifetime. GtkTextView registers it
 * for automatic PRIMARY writes on realize. GTK's internal clipboard calls
 * don't pass through the WebKit guard. Leave explicit copy/paste alone. */
static void glow_editor_realized(GtkTextView *view, gpointer data) {
    (void)data;
    gtk_text_buffer_remove_selection_clipboard(gtk_text_view_get_buffer(view),
                                               gtk_widget_get_primary_clipboard(GTK_WIDGET(view)));
}

static void glow_editor_unrealizing(GtkTextView *view, gpointer data) {
    (void)data;
    /* Balance GTK's pending removal. Registration alone publishes nothing. */
    gtk_text_buffer_add_selection_clipboard(gtk_text_view_get_buffer(view),
                                            gtk_widget_get_primary_clipboard(GTK_WIDGET(view)));
}

static GtkWidget *glow_editor_new(void) {
    GtkWidget *view = gtk_text_view_new();
    g_signal_connect_after(view, "realize", G_CALLBACK(glow_editor_realized), NULL);
    g_signal_connect(view, "unrealize", G_CALLBACK(glow_editor_unrealizing), NULL);
    return view;
}
