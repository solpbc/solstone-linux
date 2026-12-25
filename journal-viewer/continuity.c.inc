// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// Take a lifetime reference, never accept connections. EOF on the command
// channel still ends the viewer. No listener is passed to a page process.
static gboolean take_reservation(Journal *j)
{
    if (g_strcmp0(g_getenv("SOLSTONE_JOURNAL_RESERVE"), "1") != 0) return TRUE;
    g_unsetenv("SOLSTONE_JOURNAL_RESERVE");
    char tag;
    struct iovec iov = { &tag, 1 };
    union { struct cmsghdr align; char bytes[CMSG_SPACE(2 * sizeof(int))]; } control;
    struct msghdr msg = { .msg_iov = &iov, .msg_iovlen = 1,
        .msg_control = control.bytes, .msg_controllen = sizeof(control.bytes) };
    if (recvmsg(STDIN_FILENO, &msg, MSG_CMSG_CLOEXEC) != 1 || tag != 'R' ||
        (msg.msg_flags & MSG_CTRUNC)) return FALSE;
    struct cmsghdr *header = CMSG_FIRSTHDR(&msg);
    int pair[2];
    if (!header || header->cmsg_level != SOL_SOCKET || header->cmsg_type != SCM_RIGHTS ||
        header->cmsg_len != CMSG_LEN(sizeof(pair))) return FALSE;
    memcpy(pair, CMSG_DATA(header), sizeof(pair));
    struct sockaddr_in addr;
    socklen_t size = sizeof(addr);
    int accepting = 0;
    socklen_t length = sizeof(accepting);
    if (getsockname(pair[0], (struct sockaddr *)&addr, &size) || size != sizeof(addr) ||
        addr.sin_family != AF_INET || addr.sin_addr.s_addr != htonl(INADDR_LOOPBACK) ||
        getsockopt(pair[0], SOL_SOCKET, SO_ACCEPTCONN, &accepting, &length) || !accepting)
        return FALSE;
    j->reserved_port = ntohs(addr.sin_port);
    j->events = pair[1];
    return j->reserved_port != 0;
}

static char *page_state(Journal *j)
{
    return g_strdup_printf("{\"session\":\"%s\",\"sequence\":%" G_GUINT64_FORMAT
        ",\"version\":1,\"visibility\":\"%s\",\"availability\":\"%s\"}",
        j->session_id, j->showing, j->hidden ? "hidden" : "visible", j->availability);
}

static void tell_page(Journal *j, gboolean retired)
{
    j->showing++;
    if (!j->ready) return;
    g_autofree char *state = page_state(j);
    g_autofree char *js = g_strdup_printf(
        "if(location.origin==='%s'){const detail=%s;%s"
        "dispatchEvent(new CustomEvent('%s',{detail}));}",
        j->host_origin, state, retired ? "detail.visibility='retired';" : "", CONTINUITY_EVENT);
    webkit_web_view_evaluate_javascript(j->view, js, -1, NULL, NULL, NULL, NULL, NULL);
}

static void tell_app(Journal *j, char event)
{
    if (j->events >= 0 && send(j->events, &event, 1, MSG_DONTWAIT | MSG_NOSIGNAL) != 1)
        g_main_loop_quit(j->loop);
}

static gboolean overdue(gpointer data)
{
    Journal *j = data;
    j->deadline = 0;
    if (j->covered && !j->hidden)
        gtk_widget_set_visible(j->retry, TRUE);
    return G_SOURCE_REMOVE;
}

// Keep WebKit mapped and painting beneath an opaque native layer. Setting
// opacity to zero can leave the previous frame on the compositor on return.
static void shield_draw(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer data)
{
    (void)w; (void)h; (void)data;
    // Match the current GTK window theme but never paint a translucent shield.
    GdkRGBA bg;
    GtkStyleContext *style = gtk_widget_get_style_context(GTK_WIDGET(area));
    if (!gtk_style_context_lookup_color(style, "theme_bg_color", &bg)) {
        GdkRGBA ink;
        gtk_style_context_get_color(style, &ink);
        double shade = ink.green > 0.5 ? 0.12 : 0.97;
        bg = (GdkRGBA){ shade, shade, shade, 1 };
    }
    cairo_set_source_rgb(cr, bg.red, bg.green, bg.blue);
    cairo_paint(cr);
}

static void cover(Journal *j, gboolean enabled)
{
    j->covered = enabled;
    if (!enabled) j->recovering = FALSE;
    GtkWidget *view = GTK_WIDGET(j->view);
    webkit_web_view_set_is_muted(j->view, enabled);
    gtk_widget_set_visible(j->shield, enabled);
    gtk_widget_set_sensitive(view, !enabled);
    gtk_accessible_update_state(GTK_ACCESSIBLE(view), GTK_ACCESSIBLE_STATE_HIDDEN, enabled, -1);
    gtk_widget_set_visible(j->retry, FALSE);
    g_clear_handle_id(&j->deadline, g_source_remove);
    if (enabled && !j->hidden)
        j->deadline = g_timeout_add_seconds(5, overdue, j);
}

typedef struct { Journal *journal; guint64 showing; gboolean queued; } Paint;

// WebKit animation frames run in the web process. GTK can still have the
// previous texture queued. Draw under the shield for a full native frame.
static gboolean drawn(GtkWidget *view, GdkFrameClock *clock, gpointer data)
{
    (void)clock;
    Paint *paint = data;
    Journal *j = paint->journal;
    if (paint->showing != j->showing || j->hidden || j->locked || j->sleeping ||
        (!j->ready && !j->legacy)) return G_SOURCE_REMOVE;
    if (!paint->queued) {
        paint->queued = TRUE;
        gtk_widget_queue_draw(view);
        return G_SOURCE_CONTINUE;
    }
    j->lock_pending = FALSE;
    cover(j, FALSE);
    return G_SOURCE_REMOVE;
}

static void painted(GObject *source, GAsyncResult *result, gpointer data)
{
    g_autofree Paint *paint = data;
    Journal *j = paint->journal;
    g_autoptr(JSCValue) frame = webkit_web_view_call_async_javascript_function_finish(
        WEBKIT_WEB_VIEW(source), result, NULL);
    if (frame && jsc_value_to_boolean(frame) && paint->showing == j->showing)
        gtk_widget_add_tick_callback(GTK_WIDGET(source), drawn, g_steal_pointer(&paint), g_free);
}

static void reveal_after_paint(Journal *j)
{
    if (j->covered) {
        // A policy reply can precede rendering of the PIN screen. Wait for
        // WebKit to render the new frame before taking the shield away.
        Paint *paint = g_new(Paint, 1);
        *paint = (Paint){ j, j->showing, FALSE };
        // ready may precede policy discovery. Apply a pending desktop lock
        // again after a proved settlement, while the native shield is up.
        g_autofree char *script = g_strconcat(j->lock_pending && j->ready ?
            "const policy=window.solDashboardLock;"
            "if(!policy) return false; policy.lock();"
            "if(policy.enabled && !policy.covered) return false;" : "",
            "return new Promise(resolve => requestAnimationFrame(() => "
            "requestAnimationFrame(() => resolve(true))))", NULL);
        webkit_web_view_call_async_javascript_function(j->view, script,
            -1, NULL, NULL, NULL, NULL, painted, paint);
    }
}

static void lock_document(Journal *j)
{
    webkit_web_view_evaluate_javascript(j->view, "window.solDashboardLock?.lock()",
        -1, NULL, NULL, NULL, NULL, NULL);
}

static guint64 sequence_field(JSCValue *msg, const char *name)
{
    g_autoptr(JSCValue) value = jsc_value_object_get_property(msg, name);
    if (!jsc_value_is_number(value)) return 0;
    double n = jsc_value_to_double(value);
    return n > 0 && n <= 9007199254740991.0 && (guint64)n == n ? (guint64)n : 0;
}

static char *string_field(JSCValue *, const char *);

static char *page_message(Journal *j, JSCValue *msg, const char *type)
{
    g_autofree char *session = string_field(msg, "session");
    g_autofree char *id = string_field(msg, "id");
    guint64 seq = sequence_field(msg, "sequence");
    if (!id || !*id || strlen(id) > 128 || g_strcmp0(session, j->session_id) ||
        sequence_field(msg, "version") != 1 || seq <= j->received) return NULL;
    if (!strcmp(type, READY)) {
        j->ready = TRUE;
        j->legacy = FALSE;
        j->received = seq;
        return page_state(j);
    }
    if (!j->ready) return NULL;
    if (!strcmp(type, WAKE)) {
        g_autofree char *reason = string_field(msg, "reason");
        if (g_strcmp0(reason, "blocked") && g_strcmp0(reason, "refused")) return NULL;
        j->received = seq;
        if (j->hidden) return g_strdup("{\"accepted\":false,\"restored\":false}");
        if (!strcmp(reason, "refused")) {
            g_main_loop_quit(j->loop);
            return g_strdup("{\"accepted\":false,\"restored\":false}");
        }
        tell_app(j, 'W');
        return g_strdup("{\"accepted\":true,\"restored\":false}");
    }
    g_autofree char *state = string_field(msg, "state");
    if (j->hidden || sequence_field(msg, "answers") != j->showing || !state) return NULL;
    if (!strcmp(state, "unverified")) {
        if (j->covered) gtk_widget_set_visible(j->retry, TRUE);
        j->received = seq;
        return NULL;
    }
    if (strcmp(state, "locked") && strcmp(state, "content") && strcmp(state, "error") &&
        strcmp(state, "empty")) return NULL;
    j->received = seq;
    reveal_after_paint(j);
    return NULL;
}

static void desktop_state(Journal *, gboolean);

static gboolean link_changed(gint fd, GIOCondition condition, gpointer data)
{
    Journal *j = data;
    char event;
    if ((condition & (G_IO_HUP | G_IO_ERR)) || read(fd, &event, 1) != 1 ||
        (event != 'A' && event != 'U' && event != 'S' && event != 'D')) {
        tell_page(j, TRUE);
        g_main_loop_quit(j->loop);
        return G_SOURCE_REMOVE;
    }
    if (event == 'S' || event == 'D') {
        // During suspension the app can receive both edges before it runs.
        if (event == 'D' && !j->sleeping) desktop_state(j, TRUE);
        j->sleeping = event == 'S';
        desktop_state(j, j->sleeping);
    } else if (!j->hidden) {
        const char *next = event == 'A' ? "available" : "unavailable";
        if (strcmp(j->availability, next)) {
            j->availability = next;
            tell_page(j, FALSE);
        }
    }
    return G_SOURCE_CONTINUE;
}

static void remember_place(WebKitWebView *view, GParamSpec *spec, gpointer data)
{
    (void)spec;
    Journal *j = data;
    const char *url = webkit_web_view_get_uri(view);
    g_autoptr(GUri) uri = url ? g_uri_parse(url, G_URI_FLAGS_NONE, NULL) : NULL;
    if (journal_uri(j, uri) && g_str_has_prefix(g_uri_get_path(uri), "/app/")) {
        g_free(j->place);
        j->place = g_strdup(url);
    }
}

static void show_page(Journal *j)
{
    gtk_window_present(j->window);
    if (!j->hidden || j->locked || j->sleeping) return;
    j->hidden = FALSE;
    j->availability = "unknown";
    cover(j, TRUE);
    tell_app(j, 'V');
    if (j->crashed) {
        j->crashed = FALSE;
        webkit_web_view_load_uri(j->view, j->place);
    } else if (j->legacy) {
        reveal_after_paint(j);
    } else {
        tell_page(j, FALSE);
    }
}

static void retry_page(GtkButton *button, gpointer data)
{
    (void)button;
    Journal *j = data;
    if (j->hidden) return;
    cover(j, TRUE);
    if (j->ready) {
        j->availability = "unknown";
        tell_page(j, FALSE);
        tell_app(j, 'W');
    } else if (j->place) {
        webkit_web_view_load_uri(j->view, j->place);
    }
}

static void memory_low(GMemoryMonitor *monitor, GMemoryMonitorWarningLevel level, gpointer data)
{
    (void)monitor; (void)level;
    Journal *j = data;
    if (j->hidden) {
        tell_page(j, TRUE);
        g_main_loop_quit(j->loop);
    }
}

// Desktop lock and sleep are separate. Waking while the screen is still
// locked must not start a return. A window closed by its owner stays closed.
static void desktop_state(Journal *j, gboolean active)
{
    if (!j->view) return;
    if (active) {
        if (!j->hidden) {
            j->hidden = TRUE;
            cover(j, TRUE);
            tell_page(j, FALSE);
            tell_app(j, 'H');
        }
        j->lock_pending = TRUE;
        lock_document(j);
    } else if (j->hidden && !j->locked && !j->sleeping && gtk_widget_get_visible(GTK_WIDGET(j->window))) {
        show_page(j);
    }
}

static void desktop_changed(GDBusConnection *bus, const char *sender, const char *path,
    const char *interface, const char *signal, GVariant *params, gpointer data)
{
    (void)bus; (void)sender; (void)path; (void)interface; (void)signal;
    Journal *j = data;
    if (!g_variant_is_of_type(params, G_VARIANT_TYPE("(b)"))) return;
    g_variant_get(params, "(b)", &j->locked);
    desktop_state(j, j->locked);
}

static void watch_desktop(Journal *j)
{
    if (!j->bus) return;
    const char *names[] = { "org.freedesktop.ScreenSaver", "org.gnome.ScreenSaver",
        "org.cinnamon.ScreenSaver", "org.xfce.ScreenSaver", "org.mate.ScreenSaver", NULL };
    for (int i = 0; names[i]; i++)
        g_dbus_connection_signal_subscribe(j->bus, names[i], names[i], "ActiveChanged",
            NULL, NULL, G_DBUS_SIGNAL_FLAGS_NONE, desktop_changed, j, NULL);
}
