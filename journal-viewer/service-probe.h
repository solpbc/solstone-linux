// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

/* Both hosts call this only after isolating the channel and checking GTK.
 * No journal URL, tile input, store or window. A load-finished event can
 * also describe an error page. Wait for the fixed document's own script. */
static void probe_title(WebKitWebView *view, GParamSpec *property, gpointer loop)
{
    (void)property;
    if (g_strcmp0(webkit_web_view_get_title(view), "sol-window-ready") == 0)
        g_main_loop_quit(loop);
}

static int service_probe(int reply)
{
    alarm(8);
    GMainLoop *loop = g_main_loop_new(NULL, FALSE);
    WebKitNetworkSession *session = webkit_network_session_new_ephemeral();
    WebKitWebView *view = g_object_ref_sink(g_object_new(WEBKIT_TYPE_WEB_VIEW,
        "network-session", session, NULL));
    g_signal_connect(view, "notify::title", G_CALLBACK(probe_title), loop);
    webkit_web_view_load_html(view, "<script>document.title='sol-window-ready'</script>", NULL);
    g_main_loop_run(loop);
    g_object_unref(view);
    g_object_unref(session);
    g_main_loop_unref(loop);
    return write(reply, "ready\n", 6) == 6 ? 0 : 1;
}
