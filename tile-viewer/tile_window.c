// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// The tile window: one GtkWindow whose header bar is drawn by this process
// (the trusted bar) around one locked tile view. It runs only inside the seal
// the `solstone-linux-tile` launcher builds, checks that seal itself before any
// WebView exists, and talks only to the app that started it, over stdin and
// stdout, one line per message:
//
//   app -> window                      window -> app
//   title <b64 name> <b64 origin> <manifest cid hex>   (the window appears, loading)
//                                      sealed | refused <reason>
//   text <key> <b64 text>              opened | failed <reason>
//   res <b64 path> <b64 mime> <cid hex> <b64 csp|-> <size>
//   chunk <b64 bytes>                  data <id> <b64 json>
//   show | present                     bar manage | bar unpin | reload | input
//   ready <b64 json>                   closed <navs> <downloads> <popups> <prints> <notifications>
//   reply <id> ok <b64 json> | reply <id> err <code>
//   notice <b64 text>
//   close
//
// Strings arrive from the app, already localised. Nothing from the tile's page
// reaches the bar: the title is the package name and the subtitle its origin.

#include "solstone_tile_host.h"
#include "tile_seal.h"

#include <gio/gunixinputstream.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "../journal-viewer/service-probe.h"

#define MAX_LINE (192u * 1024u)
#define MAX_RESOURCES 256u
#define MAX_ASSET (8u * 1024u * 1024u)
#define MAX_TOTAL (32u * 1024u * 1024u)
#define MAX_TEXT 1024u

typedef struct {
    char *path;
    char *mime;
    char *csp;
    uint8_t cid[36];
    gsize size;
    GByteArray *bytes;
} Resource;

typedef struct {
    GMainLoop *loop;
    GDataInputStream *in;
    GPtrArray *resources; /* Resource* */
    gsize total;
    gboolean shown;
    SolTilePackage *pkg;
    SolTileHost *host;
    GtkWindow *window;
    GtkWidget *frame; /* the box holding the tile view or the notice */
    GtkWidget *popover;
    char *name;
    char *origin;
    uint8_t manifest_cid[36];
    GHashTable *texts; /* key -> text */
    char *ready_json;
    gboolean tile_listening;
    gboolean ended; /* a notice replaced the tile: its session is closed */
    gboolean closing;
    int exit_code;
} App;

static App app;
#ifdef SOLSTONE_GLOW
static gboolean glow;
#endif

/* The channel to the app. Moved off stdin and stdout at start, close-on-exec,
 * so WebKit's own processes never inherit it and can't speak for the bar. */
static int channel_in = STDIN_FILENO;
static int channel_out = STDOUT_FILENO;

static gboolean take_channel(void) {
    int in = fcntl(STDIN_FILENO, F_DUPFD_CLOEXEC, 3);
    int out = fcntl(STDOUT_FILENO, F_DUPFD_CLOEXEC, 3);
    int null = open("/dev/null", O_RDWR | O_CLOEXEC);
    if (in < 0 || out < 0 || null < 0) return FALSE;
    if (dup2(null, STDIN_FILENO) < 0 || dup2(null, STDOUT_FILENO) < 0) return FALSE;
    close(null);
    channel_in = in;
    channel_out = out;
    return TRUE;
}

static void send_line(const char *line) {
    /* One write per line; a short write retries. A dead app ends us. */
    g_autofree char *full = g_strconcat(line, "\n", NULL);
    gsize left = strlen(full);
    const char *p = full;
    while (left > 0) {
        ssize_t n = write(channel_out, p, left);
        if (n <= 0) _exit(0);
        p += n;
        left -= (gsize)n;
    }
}

static char *decode_text(const char *b64) {
    gsize len = 0;
    g_autofree guchar *raw = g_base64_decode(b64, &len);
    if (!raw || len > MAX_TEXT * 4 || memchr(raw, '\0', len)) return NULL;
    char *text = g_strndup((const char *)raw, len);
    if (!g_utf8_validate(text, -1, NULL)) {
        g_free(text);
        return NULL;
    }
    return text;
}

static const char *text_for(const char *key) {
    const char *t = g_hash_table_lookup(app.texts, key);
    return t ? t : "";
}

static void resource_free(gpointer p) {
    Resource *r = p;
    g_free(r->path);
    g_free(r->mime);
    g_free(r->csp);
    if (r->bytes) g_byte_array_unref(r->bytes);
    g_free(r);
}

static gboolean parse_cid_hex(const char *hex, uint8_t out[36]) {
    if (!hex || strlen(hex) != 72) return FALSE;
    for (int i = 0; i < 36; i++) {
        int hi = g_ascii_xdigit_value(hex[2 * i]);
        int lo = g_ascii_xdigit_value(hex[2 * i + 1]);
        if (hi < 0 || lo < 0) return FALSE;
        out[i] = (uint8_t)((hi << 4) | lo);
    }
    return TRUE;
}

static void finish(int code) {
    if (app.closing) return;
    app.closing = TRUE;
    app.exit_code = code;
    if (app.host) {
        g_autofree char *line = g_strdup_printf("closed %u %u %u %u %u",
            sol_tile_host_canceled_navs(app.host), sol_tile_host_canceled_downloads(app.host),
            sol_tile_host_denied_popups(app.host), sol_tile_host_denied_prints(app.host),
            sol_tile_host_denied_notifications(app.host));
        sol_tile_host_close(app.host);
        send_line(line);
    } else {
        send_line("closed 0 0 0 0 0");
    }
    g_main_loop_quit(app.loop);
}

/* ---- the tile view ---- */

static void on_read(SolTileHost *host, guint64 id, const char *json, gpointer user_data) {
    (void)host; (void)user_data;
    g_autofree char *b64 = g_base64_encode((const guchar *)json, strlen(json));
    g_autofree char *line = g_strdup_printf("data %" G_GUINT64_FORMAT " %s", id, b64);
    send_line(line);
}

static void on_ready(SolTileHost *host, gpointer user_data) {
    (void)user_data;
    app.tile_listening = TRUE;
    if (app.ready_json) sol_tile_host_send_json(host, app.ready_json);
}

static void drop_host(void) {
    if (!app.host) return;
    GtkWidget *view = sol_tile_host_widget(app.host);
    sol_tile_host_close(app.host);
    if (view && gtk_widget_get_parent(view)) gtk_box_remove(GTK_BOX(app.frame), view);
    sol_tile_host_free(app.host);
    app.host = NULL;
    app.tile_listening = FALSE;
}

/* The page's web process died: say so in the tile's place, never a blank frame. */
static void on_web_gone(GtkWidget *view, int reason, gpointer d) {
    (void)view; (void)reason; (void)d;
    if (!app.closing && !app.ended) send_line("failed host");
}

/* No context menu: its actions are all refused anyway, and nothing the
 * page draws may sit over the bar. */
static gboolean on_context_menu(GtkWidget *view, gpointer menu, gpointer hit, gpointer d) {
    (void)view; (void)menu; (void)hit; (void)d;
    return TRUE;
}

/* No tooltips from the page: a tooltip can open above the view, over the bar. */
static gboolean on_query_tooltip(GtkWidget *view, int x, int y, gboolean kb, gpointer tip, gpointer d) {
    (void)x; (void)y; (void)kb; (void)tip; (void)d;
    g_signal_stop_emission_by_name(view, "query-tooltip");
    return FALSE;
}

/* A <select> list and the color chooser open as their own surfaces, which
 * can sit over the bar: neither opens. A select still changes from the
 * keyboard. */
static gboolean on_option_menu(WebKitWebView *view, WebKitOptionMenu *menu, gpointer rect, gpointer d) {
    (void)view; (void)rect; (void)d;
    webkit_option_menu_close(menu);
    return TRUE;
}

static gboolean on_color_chooser(WebKitWebView *view, WebKitColorChooserRequest *request, gpointer d) {
    (void)view; (void)d;
    webkit_color_chooser_request_cancel(request);
    return TRUE;
}

static gboolean build_host(void) {
    g_autofree char *err = NULL;
    app.host = sol_tile_host_new(app.pkg, NULL, on_read, on_ready, NULL, NULL, TRUE, &err);
    if (!app.host) return FALSE;
    GtkWidget *view = sol_tile_host_widget(app.host);
    g_signal_connect(view, "web-process-terminated", G_CALLBACK(on_web_gone), NULL);
    g_signal_connect(view, "context-menu", G_CALLBACK(on_context_menu), NULL);
    g_signal_connect(view, "query-tooltip", G_CALLBACK(on_query_tooltip), NULL);
    g_signal_connect(view, "show-option-menu", G_CALLBACK(on_option_menu), NULL);
    g_signal_connect(view, "run-color-chooser", G_CALLBACK(on_color_chooser), NULL);
    gtk_widget_set_hexpand(view, TRUE);
    gtk_widget_set_vexpand(view, TRUE);
#ifdef SOLSTONE_GLOW
    if (glow) {
        gtk_widget_set_can_target(view, FALSE);
        gtk_widget_set_sensitive(view, FALSE);
        gtk_widget_set_focusable(view, FALSE);
    }
#endif
    gtk_box_append(GTK_BOX(app.frame), view);
    return TRUE;
}

static void clear_frame(void) {
    drop_host();
    GtkWidget *child;
    while ((child = gtk_widget_get_first_child(app.frame)) != NULL) gtk_box_remove(GTK_BOX(app.frame), child);
}

static void show_notice(const char *text) {
    clear_frame();
    GtkWidget *label = gtk_label_new(text);
    gtk_label_set_wrap(GTK_LABEL(label), TRUE);
    gtk_label_set_justify(GTK_LABEL(label), GTK_JUSTIFY_CENTER);
    gtk_widget_set_hexpand(label, TRUE);
    gtk_widget_set_vexpand(label, TRUE);
    gtk_widget_set_margin_start(label, 32);
    gtk_widget_set_margin_end(label, 32);
    gtk_box_append(GTK_BOX(app.frame), label);
}

static void reload_tile(void) {
    if (!app.pkg || app.closing || app.ended) return;
    /* Every read sent so far was the old host's: the daemon drops the ones
       it hasn't started. */
    send_line("reload");
    clear_frame();
    if (!build_host()) {
        app.ended = TRUE;
        send_line("failed host"); /* the app sends a notice back */
    }
}

/* ---- the trusted bar ---- */

static void on_reload(GtkButton *b, gpointer d) {
    (void)b; (void)d;
    if (app.popover) gtk_popover_popdown(GTK_POPOVER(app.popover));
    reload_tile();
}

static void on_manage(GtkButton *b, gpointer d) {
    (void)b; (void)d;
    gtk_popover_popdown(GTK_POPOVER(app.popover));
    send_line("bar manage");
}

static void on_unpin(GtkButton *b, gpointer d) {
    (void)b; (void)d;
    gtk_popover_popdown(GTK_POPOVER(app.popover));
    send_line("bar unpin");
}

static gboolean on_close_request(GtkWindow *w, gpointer d) {
    (void)w; (void)d;
    finish(0);
    return FALSE;
}

static void label_widget(GtkWidget *w, const char *label) {
    gtk_widget_set_tooltip_text(w, label);
    gtk_accessible_update_property(GTK_ACCESSIBLE(w), GTK_ACCESSIBLE_PROPERTY_LABEL, label, -1);
}

static GtkWidget *menu_item(const char *label, GCallback cb) {
    GtkWidget *b = gtk_button_new_with_label(label);
    gtk_button_set_has_frame(GTK_BUTTON(b), FALSE);
    gtk_widget_set_halign(gtk_button_get_child(GTK_BUTTON(b)), GTK_ALIGN_START);
    g_signal_connect(b, "clicked", cb, NULL);
    return b;
}

static void default_size(int *w, int *h) {
    *w = 900;
    *h = 700;
    GdkDisplay *display = gdk_display_get_default();
    if (!display) return;
    GListModel *monitors = gdk_display_get_monitors(display);
    if (!monitors || g_list_model_get_n_items(monitors) == 0) return;
    g_autoptr(GdkMonitor) monitor = g_list_model_get_item(monitors, 0);
    GdkRectangle geo;
    gdk_monitor_get_geometry(monitor, &geo);
    if (geo.width > 0 && *w > geo.width - 48) *w = MAX(320, geo.width - 48);
    if (geo.height > 0 && *h > geo.height - 96) *h = MAX(240, geo.height - 96);
}

/* The owner pressed a key, clicked, scrolled or touched in this window. Only
 * the desktop makes these events, never the page. At most twice a second. */
static gboolean on_any_event(GtkEventControllerLegacy *c, GdkEvent *event, gpointer d) {
    (void)c; (void)d;
    static gint64 last;
    switch (gdk_event_get_event_type(event)) {
    case GDK_BUTTON_PRESS:
    case GDK_KEY_PRESS:
    case GDK_SCROLL:
    case GDK_TOUCH_BEGIN:
    case GDK_TOUCHPAD_SWIPE:
    case GDK_TOUCHPAD_PINCH: {
        gint64 now = g_get_monotonic_time();
        if (now - last >= 500000) {
            last = now;
            send_line("input");
        }
        break;
    }
    default:
        break;
    }
    return FALSE;
}

static void build_window(void) {
    app.window = GTK_WINDOW(gtk_window_new());
    gtk_window_set_title(app.window, app.name);
    int w, h;
    default_size(&w, &h);
    gtk_window_set_default_size(app.window, w, h);

    GtkWidget *bar = gtk_header_bar_new();
    GtkWidget *titles = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_widget_set_valign(titles, GTK_ALIGN_CENTER);
    GtkWidget *title = gtk_label_new(app.name);
    gtk_label_set_ellipsize(GTK_LABEL(title), PANGO_ELLIPSIZE_END);
    gtk_widget_add_css_class(title, "title");
    gtk_box_append(GTK_BOX(titles), title);
    if (app.origin && app.origin[0]) {
        GtkWidget *subtitle = gtk_label_new(app.origin);
        gtk_label_set_ellipsize(GTK_LABEL(subtitle), PANGO_ELLIPSIZE_END);
        gtk_widget_add_css_class(subtitle, "subtitle");
        gtk_widget_add_css_class(subtitle, "dim-label");
        gtk_box_append(GTK_BOX(titles), subtitle);
    }
    gtk_header_bar_set_title_widget(GTK_HEADER_BAR(bar), titles);

    GtkWidget *reload = gtk_button_new_from_icon_name("view-refresh-symbolic");
    label_widget(reload, text_for("reload"));
    g_signal_connect(reload, "clicked", G_CALLBACK(on_reload), NULL);
    gtk_header_bar_pack_start(GTK_HEADER_BAR(bar), reload);

    GtkWidget *menu = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_box_append(GTK_BOX(menu), menu_item(text_for("reload_tile"), G_CALLBACK(on_reload)));
    gtk_box_append(GTK_BOX(menu), menu_item(text_for("manage"), G_CALLBACK(on_manage)));
    gtk_box_append(GTK_BOX(menu), menu_item(text_for("unpin"), G_CALLBACK(on_unpin)));
    app.popover = gtk_popover_new();
    gtk_popover_set_child(GTK_POPOVER(app.popover), menu);
    GtkWidget *more = gtk_menu_button_new();
    gtk_menu_button_set_icon_name(GTK_MENU_BUTTON(more), "view-more-symbolic");
    gtk_menu_button_set_popover(GTK_MENU_BUTTON(more), app.popover);
    label_widget(more, text_for("more"));
    gtk_header_bar_pack_end(GTK_HEADER_BAR(bar), more);

    gtk_window_set_titlebar(app.window, bar);
    app.frame = gtk_box_new(GTK_ORIENTATION_VERTICAL, 0);
    gtk_window_set_child(app.window, app.frame);
    g_signal_connect(app.window, "close-request", G_CALLBACK(on_close_request), NULL);
    GtkEventController *events = gtk_event_controller_legacy_new();
    gtk_event_controller_set_propagation_phase(events, GTK_PHASE_CAPTURE);
    g_signal_connect(events, "event", G_CALLBACK(on_any_event), NULL);
    gtk_widget_add_controller(GTK_WIDGET(app.window), events);
}

static gboolean show_tile(void) {
    if (app.resources->len == 0 || !app.name) return FALSE;
    GArray *inputs = g_array_new(FALSE, TRUE, sizeof(SolTileAssetInput));
    for (guint i = 0; i < app.resources->len; i++) {
        Resource *r = app.resources->pdata[i];
        if (r->bytes->len != r->size) {
            g_array_unref(inputs);
            return FALSE;
        }
        SolTileAssetInput in = {
            .path = r->path, .mime = r->mime, .cid_v1_raw = r->cid,
            .bytes = r->bytes->data, .len = r->bytes->len, .extra_csp = r->csp,
        };
        g_array_append_val(inputs, in);
    }
    /* Every resource is checked against its own CID inside sol_tile_package_new. */
    g_autofree char *err = NULL;
    app.pkg = sol_tile_package_new((SolTileAssetInput *)inputs->data, inputs->len, app.manifest_cid, &err);
    g_array_unref(inputs);
    g_ptr_array_set_size(app.resources, 0);
    if (!app.pkg || !app.window) return FALSE;
    clear_frame();
    return build_host();
}

/* The window comes up on `title`, loading, so the owner sees the tile is
 * coming and a second open can bring it forward. No text: nothing to say. */
static void show_loading(void) {
    build_window();
    GtkWidget *spinner = gtk_spinner_new();
    gtk_spinner_start(GTK_SPINNER(spinner));
    gtk_widget_set_size_request(spinner, 32, 32);
    gtk_widget_set_halign(spinner, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(spinner, GTK_ALIGN_CENTER);
    gtk_widget_set_hexpand(spinner, TRUE);
    gtk_widget_set_vexpand(spinner, TRUE);
    gtk_box_append(GTK_BOX(app.frame), spinner);
    gtk_window_present(app.window);
}

#ifdef SOLSTONE_GLOW
#include "glow.h"
#endif

/* ---- the channel ---- */

static gboolean handle(char **f, guint n) {
    const char *verb = f[0];
#ifdef SOLSTONE_GLOW
    if (!app.name && n == 1 && !strcmp(verb, "glow")) { glow = TRUE; return TRUE; }
    if (glow && app.shown && n == 1) {
        if (!strcmp(verb, "reveal") && !revealed) {
            gboolean animate = TRUE;
            g_object_get(gtk_settings_get_default(), "gtk-enable-animations", &animate, NULL);
            if (!animate) sol_tile_host_send_json(app.host, "{\"type\":\"glow.state\",\"reducedMotion\":true}");
            revealed = TRUE;
            gtk_window_present(app.window);
            focus_change(app.window, NULL, NULL);
            return TRUE;
        }
        if (!strcmp(verb, "enter")) { guide_reply(TRUE); return TRUE; }
        if (!strcmp(verb, "retry")) { guide_reply(FALSE); return TRUE; }
        if (!strcmp(verb, "voice")) { mode_set(FALSE); return TRUE; }
        if (!strcmp(verb, "typing")) { mode_set(TRUE); return TRUE; }
        if (!strcmp(verb, "lost") || !strcmp(verb, "missing") || !strcmp(verb, "selected") || !strcmp(verb, "unavailable")) {
            show_mic_notice(verb);
            return TRUE;
        }
    }
#endif
    if (strcmp(verb, "close") == 0 && n == 1) {
        finish(0);
        return TRUE;
    }
    if (strcmp(verb, "reply") == 0 && n == 4 && app.host) {
        guint64 id = g_ascii_strtoull(f[1], NULL, 10);
        if (strcmp(f[2], "ok") == 0) {
            gsize len = 0;
            g_autofree guchar *json = g_base64_decode(f[3], &len);
            g_autofree char *text = json ? g_strndup((const char *)json, len) : NULL;
            if (!text || strlen(text) != len) sol_tile_host_complete_read(app.host, id, NULL, "denied");
            else sol_tile_host_complete_read(app.host, id, text, NULL);
        } else {
            static const char *const codes[] = {"denied", "unavailable", "closed", NULL};
            const char *code = "denied";
            for (int i = 0; codes[i]; i++) if (strcmp(f[3], codes[i]) == 0) code = codes[i];
            sol_tile_host_complete_read(app.host, id, NULL, code);
        }
        return TRUE;
    }
    if (strcmp(verb, "reply") == 0) return TRUE; /* after a notice or reload: nothing parked */
    if (strcmp(verb, "present") == 0 && n == 1 && app.window) {
        if (app.window) gtk_window_present(app.window);
        return TRUE;
    }
    if (strcmp(verb, "ready") == 0 && n == 2 && app.shown) {
        gsize len = 0;
        g_autofree guchar *raw = g_base64_decode(f[1], &len);
        if (!raw || len == 0 || len > 64 * 1024 || memchr(raw, '\0', len)) return FALSE;
        g_free(app.ready_json);
        app.ready_json = g_strndup((const char *)raw, len);
        if (app.host && app.tile_listening) sol_tile_host_send_json(app.host, app.ready_json);
        return TRUE;
    }
    if (strcmp(verb, "notice") == 0 && n == 2 && app.window) {
        g_autofree char *text = decode_text(f[1]);
        if (!text) return FALSE;
        /* The tile has ended: nothing more is set up after a notice, and
         * reload has no session to read through. */
        app.shown = TRUE;
        app.ended = TRUE;
        show_notice(text);
        return TRUE;
    }
    if (app.shown) return FALSE; /* setup verbs are over */
    if (strcmp(verb, "title") == 0 && n == 4 && !app.name) {
        app.name = decode_text(f[1]);
        app.origin = decode_text(f[2]);
        if (!app.name || !app.origin || !parse_cid_hex(f[3], app.manifest_cid)) return FALSE;
#ifdef SOLSTONE_GLOW
        if (glow) { glow_window(); return TRUE; }
#endif
        show_loading();
        return TRUE;
    }
    if (strcmp(verb, "text") == 0 && n == 3) {
        char *t = decode_text(f[2]);
        if (!t) return FALSE;
        g_hash_table_replace(app.texts, g_strdup(f[1]), t);
        return TRUE;
    }
    if (strcmp(verb, "res") == 0 && n == 6) {
        if (app.resources->len >= MAX_RESOURCES) return FALSE;
        if (app.resources->len > 0) {
            Resource *prev = app.resources->pdata[app.resources->len - 1];
            if (prev->bytes->len != prev->size) return FALSE;
        }
        guint64 size = g_ascii_strtoull(f[5], NULL, 10);
        if (size > MAX_ASSET || app.total + size > MAX_TOTAL) return FALSE;
        Resource *r = g_new0(Resource, 1);
        g_ptr_array_add(app.resources, r);
        r->path = decode_text(f[1]);
        r->mime = decode_text(f[2]);
        r->csp = strcmp(f[4], "-") == 0 ? NULL : decode_text(f[4]);
        r->size = (gsize)size;
        r->bytes = g_byte_array_sized_new((guint)size);
        app.total += size;
        return r->path && r->mime && (strcmp(f[4], "-") == 0 || r->csp) && parse_cid_hex(f[3], r->cid);
    }
    if (strcmp(verb, "chunk") == 0 && n == 2 && app.resources->len > 0) {
        Resource *r = app.resources->pdata[app.resources->len - 1];
        gsize len = 0;
        g_autofree guchar *raw = g_base64_decode(f[1], &len);
        if (!raw || r->bytes->len + len > r->size) return FALSE;
        g_byte_array_append(r->bytes, raw, (guint)len);
        return TRUE;
    }
    if (strcmp(verb, "show") == 0 && n == 1 && app.window) {
        app.shown = TRUE;
        if (!show_tile()) {
            app.ended = TRUE;
            send_line(app.pkg ? "failed host" : "failed package");
            return TRUE;
        }
        send_line("opened");
        return TRUE;
    }
    return FALSE;
}

static void on_line(GObject *src, GAsyncResult *res, gpointer d) {
    (void)d;
    gsize len = 0;
    g_autoptr(GError) err = NULL;
    g_autofree char *line = g_data_input_stream_read_line_finish(G_DATA_INPUT_STREAM(src), res, &len, &err);
    if (app.closing) return;
    if (!line) {
        /* The app went away, or the channel broke: a tile never outlives it. */
        finish(0);
        return;
    }
    if (len > MAX_LINE || memchr(line, '\r', len)) {
        finish(5);
        return;
    }
    g_auto(GStrv) fields = g_strsplit(line, " ", 8);
    guint n = g_strv_length(fields);
    if (n == 0 || !handle(fields, n)) {
        if (!app.closing) {
            send_line("failed protocol");
            finish(5);
        }
        return;
    }
    if (!app.closing)
        g_data_input_stream_read_line_async(app.in, G_PRIORITY_DEFAULT, NULL, on_line, NULL);
}

int main(int argc, char **argv) {
    /* `--probe`: the launcher's gate. Same checks, then exit before any window. */
    gboolean probe = argc == 2 && strcmp(argv[1], "--probe") == 0;
    gboolean check = argc == 2 && strcmp(argv[1], "--service-probe") == 0;
    if (argc != 1 && !probe && !check) return 2;
    if (!take_channel()) return 3;
    /* Nothing below runs unless this process is inside the seal. */
    const char *why = sol_tile_seal_check();
    if (why) {
        g_autofree char *line = g_strdup_printf("refused %s", why);
        send_line(line);
        return 3;
    }
    if (!gtk_init_check()) {
        send_line("refused display");
        return 3;
    }
    send_line("sealed");
    if (probe) return 0;
    if (check) return service_probe(channel_out);
    app.loop = g_main_loop_new(NULL, FALSE);
    app.resources = g_ptr_array_new_with_free_func(resource_free);
    app.texts = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, g_free);
    GInputStream *raw = g_unix_input_stream_new(channel_in, FALSE);
    app.in = g_data_input_stream_new(raw);
    g_object_unref(raw);
    g_data_input_stream_set_newline_type(app.in, G_DATA_STREAM_NEWLINE_TYPE_LF);
    g_data_input_stream_read_line_async(app.in, G_PRIORITY_DEFAULT, NULL, on_line, NULL);
    g_main_loop_run(app.loop);
    drop_host();
    if (app.window) gtk_window_destroy(app.window);
    return app.exit_code;
}
