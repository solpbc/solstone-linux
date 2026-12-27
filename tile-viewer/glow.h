// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#include "glow_editor.h"
#include "glow_guide.h"
#include "glow_notice.h"

/* Compiled into the sealed helper only for builds with private input.
 * The native editor is a sibling of the page. It never has a web origin. */
static GtkWidget *editor, *mode_button, *mic_notice, *sheet, *close_button;
static gboolean at_corner, reading;
static GtkWidget *guide_card, *accept_button, *save_error;
static GgGuide *guide_state;

static void reveal_action(GObject *object, GParamSpec *spec, gpointer data) {
    (void)object; (void)spec; (void)data;
    gtk_widget_set_opacity(close_button, at_corner || gtk_widget_has_focus(close_button) ? 1 : 0);
    gtk_widget_set_opacity(mode_button, gtk_widget_has_focus(mode_button) ? 1 : 0);
}
static gboolean active, revealed, typing;
static guint timeout_id;

static gboolean dismiss_notice(gpointer data) {
    (void)data;
    timeout_id = 0;
    gtk_widget_set_visible(mic_notice, FALSE);
    return G_SOURCE_REMOVE;
}

static void show_mic_notice(const char *reason) {
    if (timeout_id) g_source_remove(timeout_id);
    const char *raw = text_for(reason);
    g_autofree char *formatted = glow_format_notice(raw);
    gtk_label_set_text(GTK_LABEL(mic_notice), formatted);
    gtk_accessible_update_property(GTK_ACCESSIBLE(mic_notice), GTK_ACCESSIBLE_PROPERTY_LABEL, raw, -1);
    gtk_widget_set_visible(mic_notice, TRUE);
    timeout_id = g_timeout_add_seconds(6, dismiss_notice, NULL);
}

static void glow_pointer(int x, int y, gboolean inside, gboolean tap) {
    if (!active || !app.host) return;
    g_autofree char *signal = g_strdup_printf(
        "{\"type\":\"glow.pointer\",\"x\":%d,\"y\":%d,\"active\":%s,\"tap\":%s}",
        x, y, inside ? "true" : "false", tap ? "true" : "false");
    sol_tile_host_send_json(app.host, signal);
}

static void hover(GtkEventControllerMotion *motion, double x, double y, gpointer data) {
    (void)motion; (void)data;
    at_corner = y < 90 && x > gtk_widget_get_width(app.frame) - 90;
    reveal_action(NULL, NULL, NULL);
    glow_pointer((int)x, (int)y, TRUE, FALSE);
}

static void leave(GtkEventControllerMotion *motion, gpointer data) {
    (void)motion; (void)data;
    at_corner = FALSE;
    reveal_action(NULL, NULL, NULL);
    glow_pointer(0, 0, FALSE, FALSE);
}

static void toggle_mode(GtkButton *button, gpointer data) {
    (void)button; (void)data;
    if (!active) return;
    send_line(typing ? "voice" : "typing");
}

static void tap_scene(GtkGestureClick *gesture, int count, double x, double y, gpointer data) {
    (void)gesture; (void)count; (void)data;
    if (!active) return;
    int w = gtk_widget_get_width(app.frame);
    int h = gtk_widget_get_height(app.frame);
    int edge = CLAMP((int)(MIN(w, h) * .16 + .5), 48, 96);
    gboolean band = x < edge || x > w-edge || y < edge || y > h-edge;
    glow_pointer((int)x, (int)y, TRUE, TRUE);
    if (typing == band) toggle_mode(NULL, NULL);
}

static gboolean caret_signal(gpointer data) {
    if (!active || !app.host || !typing || app.closing) return G_SOURCE_REMOVE;
    GtkTextView *view = GTK_TEXT_VIEW(editor);
    GtkTextBuffer *buffer = gtk_text_view_get_buffer(view);
    GtkTextIter caret;
    GdkRectangle r;
    gtk_text_buffer_get_iter_at_mark(buffer, &caret, gtk_text_buffer_get_insert(buffer));
    gtk_text_view_get_iter_location(view, &caret, &r);
    int x, y;
    gtk_text_view_buffer_to_window_coords(view, GTK_TEXT_WINDOW_WIDGET, r.x, r.y+r.height/2, &x, &y);
    graphene_rect_t bounds;
    if (!gtk_widget_compute_bounds(editor, GTK_WIDGET(app.window), &bounds)) return G_SOURCE_REMOVE;
    int left = (int)bounds.origin.x, top = (int)bounds.origin.y;
    g_autofree char *signal = g_strdup_printf(
        "{\"type\":\"glow.typing\",\"event\":\"%s\",\"caret\":{\"x\":%d,\"y\":%d,\"valid\":true},"
        "\"zone\":{\"left\":%d,\"top\":%d,\"right\":%d,\"bottom\":%d,\"hasText\":%s}}",
        data ? "key" : "caret", left+x, top+y, left, top, left+(int)bounds.size.width,
        top+(int)bounds.size.height, gtk_text_buffer_get_char_count(buffer) ? "true" : "false");
    sol_tile_host_send_json(app.host, signal);
    return G_SOURCE_REMOVE;
}

static void caret_moved(GObject *buffer, GParamSpec *pspec, gpointer data) {
    (void)buffer; (void)pspec; (void)data;
    g_idle_add(caret_signal, NULL);
}

static void changed(GtkTextBuffer *buffer, gpointer data) {
    (void)data;
    if (!active || app.closing) return;
    gtk_widget_set_visible(mic_notice, FALSE);
    send_line("edit");
    GtkTextIter start, end;
    gtk_text_buffer_get_bounds(buffer, &start, &end);
    g_autofree char *text = gtk_text_buffer_get_text(buffer, &start, &end, TRUE);
    size_t len = strlen(text);
    for (size_t pos = 0; pos < len; pos += 49152) {
        g_autofree char *chunk = g_base64_encode((const guchar *)text+pos, MIN(len-pos,49152));
        g_autofree char *line = g_strconcat("bytes ", chunk, NULL);
        send_line(line);
    }
    send_line("end");
    g_idle_add(caret_signal, GINT_TO_POINTER(1));
}

static void mode_set(gboolean night) {
    typing = night;
    if (night) gtk_widget_add_css_class(GTK_WIDGET(app.window), "night");
    else gtk_widget_remove_css_class(GTK_WIDGET(app.window), "night");
    gtk_widget_set_opacity(sheet, night ? 1.0 : 0.0);
    gtk_widget_set_can_target(sheet, night);
    gtk_widget_set_visible(mic_notice, FALSE);
    gtk_button_set_icon_name(GTK_BUTTON(mode_button), night ? "audio-input-microphone-symbolic" : "input-keyboard-symbolic");
    label_widget(mode_button, text_for(night ? "voice" : "typing"));
    gtk_widget_grab_focus(editor);
    if (night) g_idle_add(caret_signal, NULL);
}

static gboolean key_pressed(GtkEventControllerKey *keys, guint keyval, guint code,
                            GdkModifierType state, gpointer data) {
    (void)keys; (void)code; (void)state; (void)data;
    if (state & GDK_CONTROL_MASK) {
        if (keyval == GDK_KEY_w) { finish(0); return TRUE; }
        if ((state & GDK_SHIFT_MASK) && keyval == GDK_KEY_M) {
            if (typing) toggle_mode(NULL, NULL);
            return TRUE;
        }
    }
    if (keyval == GDK_KEY_F11) return TRUE;
    if (keyval == GDK_KEY_Escape) { finish(0); return TRUE; }
    return FALSE;
}

static void start_input(void) {
    if (app.closing || !gtk_window_is_active(app.window) || active) return;
    active = TRUE;
    gtk_text_view_set_editable(GTK_TEXT_VIEW(editor), TRUE);
    gtk_widget_grab_focus(editor);
    send_line("active");
}

static void accept_guide(GtkButton *button, gpointer data) {
    (void)data;
    if (!reading || app.closing || !gtk_window_is_active(app.window) ||
        !gtk_widget_get_sensitive(GTK_WIDGET(button))) return;
    gtk_widget_set_sensitive(GTK_WIDGET(button), FALSE);
    send_line("accept");
}

static void guide_reply(gboolean saved) {
    if (!reading || app.closing) return;
    if (!saved) {
        gtk_widget_set_visible(save_error, TRUE);
        gtk_widget_set_sensitive(accept_button, TRUE);
        gtk_widget_grab_focus(accept_button);
        return;
    }
    reading = FALSE;
    gg_guide_dismiss(guide_state);
    gtk_window_set_default_widget(app.window, NULL);
    gtk_widget_set_visible(guide_card, FALSE);
    gtk_widget_set_visible(mode_button, TRUE);
    gtk_widget_set_visible(sheet, TRUE);
    start_input();
}

static void focus_change(GtkWindow *w, GParamSpec *pspec, gpointer data) {
    (void)pspec; (void)data;
    if (app.closing) return;
    if (!gtk_window_is_active(w)) {
        if (active || reading) finish(0);
    } else if (revealed && !active && !reading) {
        if (guide_card) {
            reading = TRUE;
            gtk_widget_grab_focus(accept_button);
            send_line("reading");
        } else start_input();
    }
}

static void close_glow(GtkWidget *widget, gpointer data) {
    (void)widget; (void)data;
    gg_guide_dismiss(guide_state);
    if (!app.closing) finish(0);
}

static GtkWidget *action_button(GtkWidget *overlay, const char *icon, const char *key,
                                GtkAlign align, GCallback action) {
    GtkWidget *button = gtk_button_new_from_icon_name(icon);
    label_widget(button, text_for(key));
    gtk_widget_set_size_request(button, 44, 44);
    gtk_widget_set_halign(button, GTK_ALIGN_END);
    gtk_widget_set_valign(button, align);
    gtk_widget_set_margin_top(button, 16);
    gtk_widget_set_margin_bottom(button, 16);
    gtk_widget_set_margin_end(button, 16);
    g_signal_connect(button, "clicked", action, NULL);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), button);
    return button;
}

static void glow_window(void) {
    app.window = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(app.window, text_for("name"));
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(app.window));
    GdkSeat *seat = gdk_display_get_default_seat(display);
    GdkDevice *pointer = seat ? gdk_seat_get_pointer(seat) : NULL;
    GdkSurface *surface = pointer ? gdk_device_get_surface_at_position(pointer, NULL, NULL) : NULL;
    GdkMonitor *monitor = surface ? gdk_display_get_monitor_at_surface(display, surface) : NULL;
    if (monitor) {
        gtk_window_fullscreen_on_monitor(app.window, monitor);
    } else {
        // On Wayland the compositor knows the active output. A single display
        // also has an unambiguous initial size without a window manager.
        GListModel *monitors = gdk_display_get_monitors(display);
        if (g_list_model_get_n_items(monitors) == 1) {
            g_autoptr(GdkMonitor) only = g_list_model_get_item(monitors, 0);
            GdkRectangle rect;
            gdk_monitor_get_geometry(only, &rect);
            gtk_window_set_default_size(app.window, rect.width, rect.height);
        }
        gtk_window_fullscreen(app.window);
    }
    gtk_window_set_decorated(app.window, FALSE);
    gtk_window_set_resizable(app.window, TRUE);
    GtkWidget *overlay = gtk_overlay_new();
    gtk_window_set_child(app.window, overlay);
    app.frame = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_overlay_set_child(GTK_OVERLAY(overlay), app.frame);

    sheet = gtk_scrolled_window_new();
    gtk_widget_set_size_request(sheet, 300, 220);
    gtk_widget_set_halign(sheet, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(sheet, GTK_ALIGN_CENTER);
    gtk_scrolled_window_set_policy(GTK_SCROLLED_WINDOW(sheet), GTK_POLICY_NEVER, GTK_POLICY_AUTOMATIC);
    gtk_scrolled_window_set_min_content_width(GTK_SCROLLED_WINDOW(sheet), 300);
    gtk_scrolled_window_set_min_content_height(GTK_SCROLLED_WINDOW(sheet), 220);
    editor = glow_editor_new();
    gtk_text_view_set_left_margin(GTK_TEXT_VIEW(editor), 8);
    gtk_text_view_set_right_margin(GTK_TEXT_VIEW(editor), 8);
    gtk_text_view_set_top_margin(GTK_TEXT_VIEW(editor), 8);
    gtk_text_view_set_wrap_mode(GTK_TEXT_VIEW(editor), GTK_WRAP_WORD_CHAR);
    gtk_text_view_set_accepts_tab(GTK_TEXT_VIEW(editor), FALSE);
    gtk_text_view_set_input_hints(GTK_TEXT_VIEW(editor), GTK_INPUT_HINT_PRIVATE | GTK_INPUT_HINT_NO_SPELLCHECK);
    gtk_text_view_set_editable(GTK_TEXT_VIEW(editor), FALSE);
    gtk_accessible_update_property(GTK_ACCESSIBLE(editor), GTK_ACCESSIBLE_PROPERTY_LABEL, text_for("editor"), -1);
    GtkTextBuffer *buffer = gtk_text_view_get_buffer(GTK_TEXT_VIEW(editor));
    gtk_text_buffer_set_enable_undo(buffer, FALSE);
    g_signal_connect(buffer, "changed", G_CALLBACK(changed), NULL);
    g_signal_connect(buffer, "notify::cursor-position", G_CALLBACK(caret_moved), NULL);
    gtk_scrolled_window_set_child(GTK_SCROLLED_WINDOW(sheet), editor);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), sheet);
    GtkCssProvider *css = gtk_css_provider_new();
    G_GNUC_BEGIN_IGNORE_DEPRECATIONS
    gtk_css_provider_load_from_data(css,
        "textview, textview text { background: transparent; color: #fefcf7; font-size: 20px; caret-color: white; }"
        "button { background: #FEFCF7; background-image: none; color: #1A1A1A; padding: 0; border-radius: 50%; border: none; box-shadow: none; }"
        "button:hover, button:active { background-image: none; box-shadow: none; }"
        "button:focus { outline: none; box-shadow: none; }"
        "button:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }"
        ".night button { background: #181E2A; color: #FCF3E4; }"
        ".night button:focus-visible { outline-color: #F2A451; }"
        ".card { background: #1E1916; color: #FCF3E4; border: 1px solid #484038; border-radius: 16px; padding: 8px 14px; }"
        ".guide { background: #FEFCF8; color: #1A1A1A; border: 1px solid #DFD2B8; padding: 22px 24px 20px; border-radius: 18px; box-shadow: none; }"
        ".guide.dark { background: #2B231C; color: #FCF3E4; border-color: #514840; }"
        ".guide scrolledwindow.guide-scroll, .guide scrolledwindow.guide-scroll viewport { background: transparent; border: none; }"
        ".guide .guide-header { margin-bottom: 6px; }"
        ".guide .guide-title { font-size: 20px; font-weight: 700; line-height: 1.2; letter-spacing: -0.2px; color: #1A1A1A; }"
        ".guide.dark .guide-title { color: #FCF3E4; }"
        ".guide .guide-lead { font-size: 13.5px; font-weight: 400; line-height: 1.42; color: #5B5246; margin-bottom: 11px; }"
        ".guide.dark .guide-lead { color: #D0C6B8; }"
        ".guide .guide-footer { font-size: 12px; font-weight: 400; line-height: 1.38; color: #6E6453; margin-top: 10px; }"
        ".guide.dark .guide-footer { color: #B0A699; }"
        ".guide .error { font-size: 12.5px; color: #9F2D2D; margin-top: 10px; }"
        ".guide.dark .error { color: #D7998C; }"
        ".guide button.guide-pause, .night .guide button.guide-pause,"
        ".guide button.guide-pause:hover, .night .guide button.guide-pause:hover,"
        ".guide button.guide-pause:active, .night .guide button.guide-pause:active,"
        ".guide.dark button.guide-pause, .night .guide.dark button.guide-pause,"
        ".guide.dark button.guide-pause:hover, .night .guide.dark button.guide-pause:hover,"
        ".guide.dark button.guide-pause:active, .night .guide.dark button.guide-pause:active {"
        "  background: transparent; background-image: none; border: none; border-radius: 999px;"
        "  box-shadow: none; padding: 0; margin: -8px -8px -8px 0; min-width: 44px; min-height: 44px; color: #5B5246;"
        "}"
        ".guide .guide-pause-disc { background: #F4EBD9; border: 1px solid #DFD2B8; border-radius: 999px; min-width: 26px; min-height: 26px; }"
        ".guide.dark .guide-pause-disc { background: #221C19; border-color: #514840; }"
        ".guide button.guide-pause:hover .guide-pause-disc { border-color: #B06A1A; }"
        ".guide.dark button.guide-pause:hover .guide-pause-disc { border-color: #F2A451; }"
        ".guide button.guide-pause:focus-visible, .night .guide button.guide-pause:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }"
        ".guide.dark button.guide-pause:focus-visible, .night .guide.dark button.guide-pause:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }"
        ".guide button.guide-tile, .night .guide button.guide-tile,"
        ".guide button.guide-tile:active, .night .guide button.guide-tile:active {"
        "  background: #F4EBD9; background-image: none; color: #1A1A1A;"
        "  border: 1.5px solid #ECE3D0; border-radius: 14px; box-shadow: none;"
        "  padding: 6px 8px 9px; min-height: 44px;"
        "}"
        ".guide button.guide-tile:hover, .night .guide button.guide-tile:hover,"
        ".guide button.guide-tile.active, .night .guide button.guide-tile.active {"
        "  background: #F4EBD9; background-image: none; color: #1A1A1A;"
        "  border: 1.5px solid #B06A1A; border-radius: 14px; box-shadow: none;"
        "  padding: 6px 8px 9px; min-height: 44px;"
        "}"
        ".guide.dark button.guide-tile, .night .guide.dark button.guide-tile,"
        ".guide.dark button.guide-tile:active, .night .guide.dark button.guide-tile:active {"
        "  background: #221C19; background-image: none; color: #FCF3E4;"
        "  border: 1.5px solid #403830; border-radius: 14px; box-shadow: none;"
        "  padding: 6px 8px 9px; min-height: 44px;"
        "}"
        ".guide.dark button.guide-tile:hover, .night .guide.dark button.guide-tile:hover,"
        ".guide.dark button.guide-tile.active, .night .guide.dark button.guide-tile.active {"
        "  background: #221C19; background-image: none; color: #FCF3E4;"
        "  border: 1.5px solid #F2A451; border-radius: 14px; box-shadow: none;"
        "  padding: 6px 8px 9px; min-height: 44px;"
        "}"
        ".guide button.guide-tile:focus-visible, .night .guide button.guide-tile:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }"
        ".guide.dark button.guide-tile:focus-visible, .night .guide.dark button.guide-tile:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }"
        ".guide .guide-tile-title { font-size: 13px; font-weight: 600; line-height: 1.2; color: #1A1A1A; }"
        ".guide.dark .guide-tile-title { color: #FCF3E4; }"
        ".guide .guide-tile-caption { font-size: 12px; font-weight: 400; line-height: 1.28; color: #5B5246; }"
        ".guide.dark .guide-tile-caption { color: #D0C6B8; }"
        ".guide button.accept, .night .guide button.accept,"
        ".guide.dark button.accept, .night .guide.dark button.accept {"
        "  background: #E8913A; background-image: none; color: #1A1A1A;"
        "  border: none; border-radius: 999px; box-shadow: none;"
        "  padding: 10px 24px; margin-top: 16px; min-width: 120px; min-height: 44px;"
        "  font-size: 15.5px; font-weight: 600;"
        "}"
        ".guide button.accept:hover, .night .guide button.accept:hover,"
        ".guide button.accept:active, .night .guide button.accept:active,"
        ".guide.dark button.accept:hover, .night .guide.dark button.accept:hover,"
        ".guide.dark button.accept:active, .night .guide.dark button.accept:active {"
        "  background: #DB8330; background-image: none; color: #1A1A1A;"
        "}"
        ".guide button.accept:focus-visible, .night .guide button.accept:focus-visible { outline: 2px solid #B06A1A; outline-offset: 2px; }"
        ".guide.dark button.accept:focus-visible, .night .guide.dark button.accept:focus-visible { outline: 2px solid #F2A451; outline-offset: 2px; }", -1);
    G_GNUC_END_IGNORE_DEPRECATIONS
    gtk_style_context_add_provider_for_display(gtk_widget_get_display(editor), GTK_STYLE_PROVIDER(css), GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    gtk_widget_add_css_class(editor, "glow-editor");
    g_object_unref(css);

    close_button = action_button(overlay, "window-close-symbolic", "close", GTK_ALIGN_START, G_CALLBACK(close_glow));
    mode_button = action_button(overlay, "input-keyboard-symbolic", "typing", GTK_ALIGN_END, G_CALLBACK(toggle_mode));
    gtk_widget_set_can_target(mode_button, FALSE);
    g_signal_connect(mode_button, "notify::has-focus", G_CALLBACK(reveal_action), NULL);
    g_signal_connect(close_button, "notify::has-focus", G_CALLBACK(reveal_action), NULL);
    reveal_action(NULL, NULL, NULL);
    const char *initial_notice = text_for("lost");
    g_autofree char *formatted_notice = glow_format_notice(initial_notice);
    mic_notice = gtk_label_new(formatted_notice);
    gtk_accessible_update_property(GTK_ACCESSIBLE(mic_notice), GTK_ACCESSIBLE_PROPERTY_LABEL, initial_notice, -1);
    gtk_widget_set_halign(mic_notice, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(mic_notice, GTK_ALIGN_START);
    gtk_widget_set_margin_top(mic_notice, 24);
    gtk_widget_set_margin_start(mic_notice, 76);
    gtk_widget_set_margin_end(mic_notice, 76);
    gtk_label_set_justify(GTK_LABEL(mic_notice), GTK_JUSTIFY_CENTER);
    gtk_label_set_wrap(GTK_LABEL(mic_notice), TRUE);
    gtk_label_set_wrap_mode(GTK_LABEL(mic_notice), PANGO_WRAP_WORD_CHAR);
    gtk_widget_add_css_class(mic_notice, "card");
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), mic_notice);
    mode_set(TRUE);
    if (*text_for(GG_GUIDE_WIRE_KEYS[GG_KEY_GUIDE])) {
        gtk_widget_set_visible(sheet, FALSE);
        gtk_widget_set_visible(mode_button, FALSE);
        // Use the resolved foreground, including theme overrides in the
        // isolated helper where the desktop portal is unavailable.
        GdkRGBA ink;
        G_GNUC_BEGIN_IGNORE_DEPRECATIONS
        gtk_style_context_get_color(gtk_widget_get_style_context(GTK_WIDGET(app.window)), &ink);
        G_GNUC_END_IGNORE_DEPRECATIONS
        gboolean dark = (ink.red + ink.green + ink.blue) > 1.5;
        int seed_w = 0, seed_h = 0;
        if (monitor) {
            GdkRectangle rect;
            gdk_monitor_get_geometry(monitor, &rect);
            seed_w = rect.width;
            seed_h = rect.height;
        } else {
            GListModel *monitors = gdk_display_get_monitors(display);
            if (monitors && g_list_model_get_n_items(monitors) > 0) {
                g_autoptr(GdkMonitor) first = g_list_model_get_item(monitors, 0);
                GdkRectangle rect;
                gdk_monitor_get_geometry(first, &rect);
                seed_w = rect.width;
                seed_h = rect.height;
            }
        }
        guide_state = gg_guide_new(
            text_for, dark, 1, seed_w, seed_h, G_CALLBACK(accept_guide), &guide_state);
        guide_card = guide_state->card;
        accept_button = guide_state->accept_button;
        save_error = guide_state->save_error;
        gtk_overlay_add_overlay(GTK_OVERLAY(overlay), guide_card);
        gtk_window_set_default_widget(app.window, accept_button);
    }

    GtkEventController *motion = gtk_event_controller_motion_new();
    gtk_event_controller_set_propagation_phase(motion, GTK_PHASE_CAPTURE);
    g_signal_connect(motion, "motion", G_CALLBACK(hover), NULL);
    g_signal_connect(motion, "leave", G_CALLBACK(leave), NULL);
    gtk_widget_add_controller(overlay, motion);
    GtkGesture *click = gtk_gesture_click_new();
    g_signal_connect(click, "pressed", G_CALLBACK(tap_scene), NULL);
    gtk_widget_add_controller(app.frame, GTK_EVENT_CONTROLLER(click));
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(key_pressed), NULL);
    gtk_widget_add_controller(overlay, keys);
    g_signal_connect(app.window, "close-request", G_CALLBACK(on_close_request), NULL);
    g_signal_connect(app.window, "unmap", G_CALLBACK(close_glow), NULL);
    g_signal_connect(app.window, "notify::is-active", G_CALLBACK(focus_change), NULL);
}
