// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#define _GNU_SOURCE
#include <gtk/gtk.h>
#include <webkit/webkit.h>
#include <glib-unix.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <errno.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <glib/gstdio.h>
#include "host-contract.h"
#include "private-ipc.h"
#include "service-probe.h"

typedef struct {
    GMainLoop *loop;
    GtkWindow *window;
    WebKitWebView *view;
    WebKitUserContentManager *manager;
    GSocket *refusal_socket;
    GDBusConnection *bus;
    char *nonce;
    char *session_id;
    GtkWidget *shield;
    gboolean locked, sleeping, lock_pending, legacy, committed;
    char *tiles_token;
    char *host_origin;
    char *host_init_script;
    char *document_id;
    guint64 document_generation;
    gboolean import_ready;
    gboolean import_busy;
    gboolean tiles;
    GListStore *drop_files;
    char *drop_token;
    int port;
    gboolean pending;
    int command_fd, reply_fd;
    int events;
    guint16 reserved_port;
    guint64 showing, received;
    gboolean ready, hidden, covered, crashed, recovering;
    const char *availability;
    char *place;
    GtkWidget *retry;
    guint deadline;
    // The window around the page. See window.c.inc.
    GtkWidget *strip_handle, *strip_bar, *strip_ground, *controls_start, *controls_end;
    GtkWidget *full_buttons, *full_out, *full_close;
    gboolean to_top, menu_drawn, navigating, maximized, ground_watched;
    int strip, start, end, asked;
    double scale;
    guint held, control;
    gboolean handing;
    GdkRGBA ground;
    char *token;
    guint saving;
} Journal;

static gboolean journal_uri(Journal *journal, GUri *uri)
{
    return uri && !g_uri_get_userinfo(uri) &&
        g_strcmp0(g_uri_get_scheme(uri), "http") == 0 &&
        g_strcmp0(g_uri_get_host(uri), "127.0.0.1") == 0 &&
        g_uri_get_port(uri) == journal->port;
}

// A blob URL carries its creator's origin. Only the journal's own blobs may be
// saved, which is how its pages save text they built themselves.
static gboolean journal_blob(Journal *journal, const char *url)
{
    if (!url || g_ascii_strncasecmp(url, "blob:", 5) != 0)
        return FALSE;
    g_autoptr(GUri) origin = g_uri_parse(url + 5, G_URI_FLAGS_NONE, NULL);
    return journal_uri(journal, origin);
}

static void install_user_scripts(Journal *);
#include "window.c.inc"
#include "continuity.c.inc"
#include "import.c.inc"

static gboolean external_uri(GUri *uri)
{
    return uri && g_uri_get_host(uri) && !g_uri_get_userinfo(uri) &&
        (g_strcmp0(g_uri_get_scheme(uri), "http") == 0 ||
         g_strcmp0(g_uri_get_scheme(uri), "https") == 0);
}

static void answer(Journal *journal, gboolean ok)
{
    if (journal->pending) {
        journal->pending = FALSE;
        if (write(journal->reply_fd, ok ? "+" : "-", 1) != 1 || !ok)
            g_main_loop_quit(journal->loop);
    }
}

static void open_with_default_handler(const char *url)
{
    g_autoptr(GAppLaunchContext) launch = g_app_launch_context_new();
    g_app_launch_context_unsetenv(launch, "LD_LIBRARY_PATH");
    g_app_launch_context_unsetenv(launch, "WEBKIT_GST_DISABLE_GL_SINK");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_LANGUAGE");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_NEW_NAME");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_TITLE");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_OFFLINE");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_RETRY");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_LEAVE_FULL_SCREEN");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_DATA_DIR");
    g_app_launch_context_unsetenv(launch, "SOLSTONE_JOURNAL_CACHE_DIR");
    g_app_info_launch_default_for_uri_async(url, launch, NULL, NULL, NULL);
}

static void portal_opened(GObject *source, GAsyncResult *result, gpointer data)
{
    g_autofree char *url = data;
    g_autoptr(GError) error = NULL;
    g_autoptr(GVariant) handle = g_dbus_connection_call_finish(G_DBUS_CONNECTION(source), result, &error);
    if (!handle && (g_error_matches(error, G_DBUS_ERROR, G_DBUS_ERROR_SERVICE_UNKNOWN) ||
                    g_error_matches(error, G_DBUS_ERROR, G_DBUS_ERROR_NAME_HAS_NO_OWNER) ||
                    g_error_matches(error, G_DBUS_ERROR, G_DBUS_ERROR_UNKNOWN_METHOD) ||
                    g_error_matches(error, G_DBUS_ERROR, G_DBUS_ERROR_UNKNOWN_INTERFACE)))
        open_with_default_handler(url);
}

static void open_external(const char *url)
{
    // The desktop launches the owner's handler outside the viewer's namespace
    // and AppArmor profile. Older desktops without the portal can use GIO.
    g_autoptr(GDBusConnection) bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    if (!bus) {
        open_with_default_handler(url);
        return;
    }
    g_dbus_connection_call(bus, "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop", "org.freedesktop.portal.OpenURI", "OpenURI",
        g_variant_new("(ss@a{sv})", "", url, g_variant_new_array(G_VARIANT_TYPE("{sv}"), NULL, 0)),
        G_VARIANT_TYPE("(o)"), G_DBUS_CALL_FLAGS_NONE, 5000, NULL, portal_opened, g_strdup(url));
}

static gboolean decide(WebKitWebView *view, WebKitPolicyDecision *decision,
                       WebKitPolicyDecisionType type, gpointer data)
{
    Journal *journal = data;
    if (type == WEBKIT_POLICY_DECISION_TYPE_RESPONSE) {
        WebKitResponsePolicyDecision *response = WEBKIT_RESPONSE_POLICY_DECISION(decision);
        WebKitURIResponse *item = webkit_response_policy_decision_get_response(response);
        g_autoptr(GUri) uri = g_uri_parse(webkit_uri_response_get_uri(item), G_URI_FLAGS_NONE, NULL);
        if (!journal_uri(journal, uri)) {
            webkit_policy_decision_ignore(decision);
            return TRUE;
        }
        const char *path = g_uri_get_path(uri);
        guint status = webkit_uri_response_get_status_code(item);
        if (status >= 200 && status < 300 &&
            g_strcmp0(path, "/app/import/api/journal-archive/export") == 0 &&
            g_strcmp0(webkit_uri_response_get_mime_type(item), "application/zip") == 0) {
            webkit_policy_decision_download(decision);
            return TRUE;
        }
        if (webkit_response_policy_decision_is_main_frame_main_resource(response) &&
            (status == 401 || status == 403)) {
            webkit_policy_decision_ignore(decision);
            answer(journal, FALSE);
            g_main_loop_quit(journal->loop);
            return TRUE;
        }
        if (webkit_response_policy_decision_is_main_frame_main_resource(response) &&
            journal->pending && status >= 500) {
            webkit_policy_decision_ignore(decision);
            answer(journal, FALSE);
            return TRUE;
        }
        return FALSE;
    }
    WebKitNavigationAction *action = webkit_navigation_policy_decision_get_navigation_action(
        WEBKIT_NAVIGATION_POLICY_DECISION(decision));
    const char *url = webkit_uri_request_get_uri(webkit_navigation_action_get_request(action));
    g_autoptr(GUri) uri = g_uri_parse(url, G_URI_FLAGS_NONE, NULL);
    if (journal_blob(journal, url)) {
        // Never show a blob as a page; offer it as a file to save.
        webkit_policy_decision_download(decision);
    } else if (journal_uri(journal, uri)) {
        if (type != WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION)
            return FALSE;
        webkit_policy_decision_ignore(decision);
        webkit_web_view_load_uri(view, url);
    } else {
        webkit_policy_decision_ignore(decision);
        if (!journal->pending && external_uri(uri) && webkit_navigation_action_is_user_gesture(action))
            open_external(url);
    }
    return TRUE;
}

static void loaded(WebKitWebView *view, WebKitLoadEvent event, gpointer data)
{
    Journal *journal = data;
    if (event == WEBKIT_LOAD_STARTED) {
        if (journal->ready) cover(journal, TRUE);
        journal->navigating = TRUE;
        journal->committed = journal->legacy = FALSE;
        cancel_auth_session(journal);
        journal->document_generation++;
        journal->showing++;
        journal->received = 0;
        journal->ready = FALSE;
        if (journal->reserved_port) install_user_scripts(journal);
        g_clear_pointer(&journal->document_id, g_free);
        journal->import_ready = FALSE;
        g_clear_object(&journal->drop_files);
        g_clear_pointer(&journal->drop_token, g_free);
    }
    if (event == WEBKIT_LOAD_COMMITTED) {
        journal->committed = TRUE;
        window_committed(journal);
    }
    if (event == WEBKIT_LOAD_FINISHED) {
        // Also where a load ended without a new document.
        journal->navigating = FALSE;
        send_asked(journal);
        read_ground(journal);
    }
    if (event == WEBKIT_LOAD_FINISHED && journal->committed && !journal->ready) {
        // A different target can belong to a journal that has been downgraded.
        WebKitWebResource *main = webkit_web_view_get_main_resource(view);
        WebKitURIResponse *response = main ? webkit_web_resource_get_response(main) : NULL;
        SoupMessageHeaders *headers = response ? webkit_uri_response_get_http_headers(response) : NULL;
        const char *type = headers ? soup_message_headers_get_one(headers, "Content-Type") : NULL;
        journal->legacy = type && !strstr(type, "solstone-continuity=1");
        if (journal->legacy && journal->covered && !journal->hidden)
            reveal_after_paint(journal);
    }
    if (event == WEBKIT_LOAD_COMMITTED && journal->hidden && !journal->locked && !journal->sleeping) {
        g_main_loop_quit(journal->loop);
        return;
    }
    if (event != WEBKIT_LOAD_COMMITTED || !journal->pending)
        return;
    g_autoptr(GUri) uri = g_uri_parse(webkit_web_view_get_uri(view), G_URI_FLAGS_NONE, NULL);
    if (journal_uri(journal, uri) && strcmp(g_uri_get_path(uri), "/_bridge/bootstrap") != 0) {
        present_window(journal);
        answer(journal, TRUE);
    }
}

static gboolean failed(WebKitWebView *view, WebKitLoadEvent event, const char *uri,
                       GError *error, gpointer data)
{
    (void)view; (void)event; (void)uri;
    if (!g_error_matches(error, WEBKIT_NETWORK_ERROR, WEBKIT_NETWORK_ERROR_CANCELLED))
        answer(data, FALSE);
    return FALSE;
}

static void terminated(WebKitWebView *view, WebKitWebProcessTerminationReason reason, gpointer data)
{
    (void)view;
    Journal *journal = data;
    cancel_auth_session(journal);
    journal->menu_drawn = FALSE;
    if (!journal->pending && journal->ready && journal->place && !journal->recovering &&
        reason != WEBKIT_WEB_PROCESS_EXCEEDED_MEMORY_LIMIT) {
        journal->ready = FALSE;
        journal->showing++;
        journal->recovering = TRUE;
        cover(journal, TRUE);
        if (journal->hidden) journal->crashed = TRUE;
        else webkit_web_view_load_uri(journal->view, journal->place);
        return;
    }
    answer(journal, FALSE);
    g_main_loop_quit(journal->loop);
}

static gboolean closed(GtkWindow *window, gpointer data)
{
    Journal *journal = data;
    gboolean keep = journal->ready && !journal->pending && !journal->import_busy &&
        !webkit_web_view_is_loading(journal->view);
    save_size(journal);
    // A number still waiting goes with the window.
    journal->asked = 0;
    if (keep) {
        gboolean reset_surface = gtk_window_is_fullscreen(window) && on_x11(journal);
        journal->hidden = TRUE;
        cover(journal, TRUE);
        tell_page(journal, FALSE);
        tell_app(journal, 'H');
        gtk_widget_set_visible(GTK_WIDGET(window), FALSE);
        // It opens next as a window. A hidden one forgets full screen at once,
        // a shown one only when the desktop has answered.
        gtk_window_unfullscreen(window);
        // On X11 the unmapped surface can keep the monitor's dimensions.
        // Recreate just that surface on the next presentation, keeping the page.
        if (reset_surface)
            gtk_widget_unrealize(GTK_WIDGET(window));
    }
    cancel_auth_session(journal);
    reconcile_imports(journal);
    if (journal->bus)
        g_dbus_connection_flush_sync(journal->bus, NULL, NULL);
    if (!keep) g_main_loop_quit(journal->loop);
    return keep;
}

static gboolean permission(WebKitWebView *view, WebKitPermissionRequest *request, gpointer unused)
{
    (void)view; (void)unused;
    webkit_permission_request_deny(request);
    return TRUE;
}

typedef struct {
    char *staged;
    char *destination;
    gboolean replacing;
    gboolean failed;
} PendingSave;

static void free_save(gpointer data)
{
    PendingSave *save = data;
    if (save->staged)
        unlink(save->staged);
    g_free(save->staged);
    g_free(save->destination);
    g_free(save);
}

static void download_failed(WebKitDownload *download, GError *error, gpointer data)
{
    (void)download; (void)error;
    ((PendingSave *)data)->failed = TRUE;
}

static guint64 identity_length(WebKitDownload *download)
{
    WebKitURIResponse *response = webkit_download_get_response(download);
    SoupMessageHeaders *headers = response ? webkit_uri_response_get_http_headers(response) : NULL;
    const char *encoding = headers ? soup_message_headers_get_one(headers, "Content-Encoding") : NULL;
    // WebKit saves decoded bytes. Only an identity response has a wire length
    // which can prove the staged file is complete before replacing an original.
    if (!response || (encoding && g_ascii_strcasecmp(encoding, "identity")))
        return 0;
    return webkit_uri_response_get_content_length(response);
}

static void download_finished(WebKitDownload *download, gpointer data)
{
    PendingSave *save = data;
    guint64 expected = identity_length(download);
    if (expected && save->staged) {
        struct stat staged;
        if (stat(save->staged, &staged) < 0 || (guint64)staged.st_size != expected)
            save->failed = TRUE;
    }
    if (!save->failed && save->staged) {
        // Both names are on the chosen filesystem. A failed or cancelled
        // transfer never touches the existing file. A new save cannot clobber
        // a file created while its transfer was running.
        int result = save->replacing ? rename(save->staged, save->destination) :
            renameat2(AT_FDCWD, save->staged, AT_FDCWD, save->destination, RENAME_NOREPLACE);
        if (result == -1)
            g_warning("journal download could not be saved: %s", g_strerror(errno));
    }
    if (save->staged)
        unlink(save->staged);
    g_clear_pointer(&save->staged, g_free);
}

static void show_save_dialog(WebKitDownload *, GtkWindow *, const char *, GFile *, gboolean);

static void save_response(GtkNativeDialog *dialog, int response, gpointer data)
{
    WebKitDownload *download = WEBKIT_DOWNLOAD(data);
    g_autoptr(GFile) file = response == GTK_RESPONSE_ACCEPT ?
        gtk_file_chooser_get_file(GTK_FILE_CHOOSER(dialog)) : NULL;
    g_autofree char *path = file ? g_file_get_path(file) : NULL;
    PendingSave *save = g_object_get_data(G_OBJECT(download), "journal-save");
    if (path) {
        struct stat original;
        save->replacing = lstat(path, &original) == 0;
        if (save->replacing && !identity_length(download)) {
            // If WebKit reports success on an incomplete encoded stream, the
            // decoded size cannot establish completeness. Let the owner choose
            // a new name while the original stays in place.
            g_autoptr(GFile) folder = g_file_get_parent(file);
            g_autofree char *name = g_file_get_basename(file);
            g_autofree char *suggestion = g_strdup_printf("%s (1)", name);
            show_save_dialog(download, gtk_native_dialog_get_transient_for(dialog), suggestion, folder, TRUE);
            g_object_unref(download);
            g_object_unref(dialog);
            return;
        }
        if (save->replacing && !S_ISREG(original.st_mode) && !S_ISLNK(original.st_mode))
            g_clear_pointer(&path, g_free);
    }
    if (path) {
        g_autofree char *dir = g_path_get_dirname(path);
        save->staged = g_build_filename(dir, ".solstone-download-XXXXXX", NULL);
        int fd = g_mkstemp_full(save->staged, O_RDWR | O_CLOEXEC, 0600);
        if (fd >= 0) {
            close(fd);
            save->destination = g_steal_pointer(&path);
            webkit_download_set_allow_overwrite(download, TRUE);
            webkit_download_set_destination(download, save->staged);
        } else
            g_clear_pointer(&save->staged, g_free);
    }
    if (!save->destination)
        webkit_download_cancel(download);
    g_object_unref(download);
    g_object_unref(dialog);
}

static void show_save_dialog(WebKitDownload *download, GtkWindow *parent, const char *name,
                             GFile *folder, gboolean needs_new_name)
{
    const char *title = needs_new_name ? g_getenv("SOLSTONE_JOURNAL_NEW_NAME") : NULL;
    GtkFileChooserNative *dialog = gtk_file_chooser_native_new(title, parent, GTK_FILE_CHOOSER_ACTION_SAVE, NULL, NULL);
    if (folder)
        gtk_file_chooser_set_current_folder(GTK_FILE_CHOOSER(dialog), folder, NULL);
    gtk_file_chooser_set_current_name(GTK_FILE_CHOOSER(dialog), name);
    g_signal_connect(dialog, "response", G_CALLBACK(save_response), g_object_ref(download));
    gtk_native_dialog_show(GTK_NATIVE_DIALOG(dialog));
}

static gboolean choose_destination(WebKitDownload *download, const char *name, gpointer data)
{
    Journal *journal = data;
    const char *url = webkit_uri_request_get_uri(webkit_download_get_request(download));
    g_autoptr(GUri) uri = g_uri_parse(url, G_URI_FLAGS_NONE, NULL);
    g_autofree char *basename = journal_uri(journal, uri) &&
        g_strcmp0(g_uri_get_path(uri), "/app/import/api/journal-archive/export") == 0 ?
        g_strdup("journal-export.zip") : g_path_get_basename(name);
    show_save_dialog(download, journal->window, basename, NULL, FALSE);
    return TRUE;
}

static void download_started(WebKitNetworkSession *session, WebKitDownload *download, gpointer data)
{
    (void)session;
    Journal *journal = data;
    const char *url = webkit_uri_request_get_uri(webkit_download_get_request(download));
    g_autoptr(GUri) uri = g_uri_parse(url, G_URI_FLAGS_NONE, NULL);
    if (!journal_uri(journal, uri) && !journal_blob(journal, url))
        webkit_download_cancel(download);
    else {
        PendingSave *save = g_new0(PendingSave, 1);
        g_object_set_data_full(G_OBJECT(download), "journal-save", save, free_save);
        g_signal_connect(download, "decide-destination", G_CALLBACK(choose_destination), journal);
        g_signal_connect(download, "failed", G_CALLBACK(download_failed), save);
        g_signal_connect(download, "finished", G_CALLBACK(download_finished), save);
    }
}

// WebKit may preconnect before a navigation decision. Reserve a non-listening
// loopback port for this view so every other destination fails locally, even
// on desktops with a system-wide proxy. GLib supports host:port exceptions.
static gboolean restrict_network(Journal *journal, WebKitNetworkSession *session)
{
    g_autoptr(GInetAddress) loopback = g_inet_address_new_loopback(G_SOCKET_FAMILY_IPV4);
    g_autoptr(GSocketAddress) bind_address = g_inet_socket_address_new(loopback, 0);
    journal->refusal_socket = g_socket_new(G_SOCKET_FAMILY_IPV4, G_SOCKET_TYPE_STREAM, G_SOCKET_PROTOCOL_TCP, NULL);
    if (!journal->refusal_socket || !g_socket_bind(journal->refusal_socket, bind_address, FALSE, NULL))
        return FALSE;
    g_autoptr(GSocketAddress) bound = g_socket_get_local_address(journal->refusal_socket, NULL);
    if (!bound)
        return FALSE;
    g_autofree char *proxy = g_strdup_printf("http://127.0.0.1:%u",
        g_inet_socket_address_get_port(G_INET_SOCKET_ADDRESS(bound)));
    g_autofree char *bridge = g_strdup_printf("127.0.0.1:%d", journal->port);
    const char *direct[] = {bridge, NULL};
    WebKitNetworkProxySettings *settings = webkit_network_proxy_settings_new(proxy, direct);
    webkit_network_session_set_proxy_settings(session, WEBKIT_NETWORK_PROXY_MODE_CUSTOM, settings);
    webkit_network_proxy_settings_free(settings);
    return TRUE;
}

static const char *const DEFAULT_WINDOW_TITLE = "your journal";
enum { MAX_WINDOW_TITLE_BYTES = 256 };

static char *sanitize_window_title(const char *raw)
{
    if (!raw || !*raw || !g_utf8_validate(raw, -1, NULL))
        return g_strdup(DEFAULT_WINDOW_TITLE);
    g_autoptr(GString) cleaned = g_string_new(NULL);
    gboolean started = FALSE;
    gsize last_non_space = 0;
    for (const char *p = raw; *p; p = g_utf8_next_char(p)) {
        gunichar ch = g_utf8_get_char(p);
        if (g_unichar_iscntrl(ch))
            continue;
        gboolean is_space = g_unichar_isspace(ch);
        if (!started && is_space)
            continue;
        char encoded[6];
        int len = g_unichar_to_utf8(ch, encoded);
        if (len <= 0 || cleaned->len + (gsize)len > MAX_WINDOW_TITLE_BYTES)
            break;
        g_string_append_len(cleaned, encoded, len);
        started = TRUE;
        if (!is_space)
            last_non_space = cleaned->len;
    }
    g_string_truncate(cleaned, last_non_space);
    if (cleaned->len == 0 || g_ascii_strcasecmp(cleaned->str, "solstone") == 0)
        return g_strdup(DEFAULT_WINDOW_TITLE);
    return g_string_free(g_steal_pointer(&cleaned), FALSE);
}

static gboolean valid_private_dir(const char *path)
{
    if (!path || path[0] != '/' || path[1] == '\0')
        return FALSE;
    size_t len = strlen(path);
    // Reject trailing slash because POSIX lstat follows a symlink ending in '/'.
    if (path[len - 1] == '/')
        return FALSE;
    const char *p = path + 1;
    while (*p) {
        const char *slash = strchr(p, '/');
        size_t seg_len = slash ? (size_t)(slash - p) : strlen(p);
        if (seg_len == 0 ||
            (seg_len == 1 && p[0] == '.') ||
            (seg_len == 2 && p[0] == '.' && p[1] == '.'))
            return FALSE;
        if (!slash)
            break;
        p = slash + 1;
    }
    struct stat st;
    return lstat(path, &st) == 0 &&
        S_ISDIR(st.st_mode) &&
        st.st_uid == geteuid() &&
        (st.st_mode & 0777) == 0700;
}

static WebKitNetworkSession *create_network_session(void)
{
    const char *data_dir = g_getenv("SOLSTONE_JOURNAL_DATA_DIR");
    const char *cache_dir = g_getenv("SOLSTONE_JOURNAL_CACHE_DIR");
    gboolean has_data = data_dir && *data_dir;
    gboolean has_cache = cache_dir && *cache_dir;
    if (!has_data && !has_cache)
        return webkit_network_session_new_ephemeral();
    if (!has_data || !has_cache ||
        g_strcmp0(data_dir, cache_dir) == 0 ||
        !valid_private_dir(data_dir) ||
        !valid_private_dir(cache_dir)) {
        g_warning("journal viewer storage directory rejected");
        return NULL;
    }
    // Cookies stay in memory only: never configure persistent cookie storage.
    return webkit_network_session_new(data_dir, cache_dir);
}

static void install_user_scripts(Journal *journal)
{
    if (!journal->manager || !journal->host_init_script)
        return;
    webkit_user_content_manager_remove_all_scripts(journal->manager);
    WebKitUserScript *init = webkit_user_script_new(journal->host_init_script,
        WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
        WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, NULL, NULL);
    webkit_user_content_manager_add_script(journal->manager, init);
    webkit_user_script_unref(init);
    if (journal->bus && journal->nonce && journal->tiles_token && journal->host_origin) {
        g_autofree char *state = journal->reserved_port ? page_state(journal) : g_strdup("null");
        g_autofree char *room = window_state(journal);
        g_autofree char *source = g_strdup_printf("(%s)(%s,%s,%s,'%s','%s','%s',%s,%s,%s,%s,%s)",
            IMPORT_SCRIPT, IMPORT_CONTRACT, AUTH_CONTRACT, EXPORT_CONTRACT,
            journal->nonce, journal->tiles_token, journal->host_origin,
            journal->tiles ? "true" : "false", CONTINUITY, state, WINDOW, room);
        // Match the dynamic loopback port inside the top-document script.
        WebKitUserScript *import = webkit_user_script_new(source,
            WEBKIT_USER_CONTENT_INJECT_TOP_FRAME, WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, NULL, NULL);
        webkit_user_content_manager_add_script(journal->manager, import);
        webkit_user_script_unref(import);
    }
}

static gboolean create_view(Journal *journal)
{
    g_autoptr(WebKitWebContext) context = webkit_web_context_new();
    const char *language = g_getenv("SOLSTONE_JOURNAL_LANGUAGE");
    if (language && *language) {
        const char *languages[] = { language, NULL };
        webkit_web_context_set_preferred_languages(context, languages);
    }
    g_autoptr(WebKitNetworkSession) session = create_network_session();
    if (!session || !restrict_network(journal, session))
        return FALSE;
    g_autoptr(WebKitUserContentManager) manager = webkit_user_content_manager_new();
    g_autoptr(WebKitSettings) settings = webkit_settings_new();
    webkit_settings_set_user_agent_with_application_details(settings, HOST_PRODUCT, HOST_VERSION);
    webkit_settings_set_enable_webrtc(settings, FALSE);
    webkit_settings_set_enable_media_stream(settings, FALSE);
    // Only the window fills the screen. This engine aborts when a page asks to.
    webkit_settings_set_enable_fullscreen(settings, FALSE);
    journal->manager = g_object_ref(manager);
    journal->host_origin = g_strdup_printf("http://127.0.0.1:%d", journal->port);
    journal->host_init_script = g_strdup_printf("if(location.origin==='%s'){%s}", journal->host_origin, HOST_INIT);
    journal->bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    if (journal->bus && webkit_user_content_manager_register_script_message_handler_with_reply(
            manager, "journalImport", NULL)) {
        g_signal_connect(manager, "script-message-with-reply-received::journalImport",
            G_CALLBACK(import_message), journal);
        journal->nonce = g_uuid_string_random();
        journal->session_id = g_uuid_string_random();
        journal->tiles_token = g_uuid_string_random();
        journal->tiles = g_strcmp0(g_getenv("SOLSTONE_JOURNAL_TILES"), "1") == 0;
    }
    // WebKit applies this policy in addition to the journal's own HTTP policy.
    // Inline journal scripts/styles and local media blobs still work.
    g_autofree char *policy = g_strdup_printf(
        "default-src %1$s; connect-src %1$s; script-src %1$s 'unsafe-inline'; "
        "style-src %1$s 'unsafe-inline'; img-src %1$s data: blob:; font-src %1$s data:; "
        "media-src %1$s blob: data:; worker-src %1$s blob:; frame-src 'none'; "
        "form-action %1$s; base-uri %1$s; object-src 'none'", journal->host_origin);
    journal->view = WEBKIT_WEB_VIEW(g_object_new(WEBKIT_TYPE_WEB_VIEW,
        "web-context", context, "network-session", session, "user-content-manager", manager,
        "settings", settings, "default-content-security-policy", policy, NULL));
    journal->window = GTK_WINDOW(gtk_window_new());
    g_object_add_weak_pointer(G_OBJECT(journal->window), (gpointer *)&journal->window);
    if (journal->reserved_port) {
        watch_desktop(journal);
    }
    g_autofree char *window_title = sanitize_window_title(g_getenv("SOLSTONE_JOURNAL_TITLE"));
    gtk_window_set_title(journal->window, window_title);
    GtkEventController *keys = gtk_event_controller_key_new();
    gtk_event_controller_set_propagation_phase(keys, GTK_PHASE_CAPTURE);
    g_signal_connect(keys, "key-pressed", G_CALLBACK(key_pressed), journal);
    g_signal_connect(keys, "key-released", G_CALLBACK(key_released), journal);
    g_signal_connect(journal->window, "notify::is-active", G_CALLBACK(focus_moved), journal);
    gtk_widget_add_controller(GTK_WIDGET(journal->window), keys);
    GtkDropTarget *drops = gtk_drop_target_new(GDK_TYPE_FILE_LIST, GDK_ACTION_COPY);
    gtk_event_controller_set_propagation_phase(GTK_EVENT_CONTROLLER(drops), GTK_PHASE_CAPTURE);
    g_signal_connect(drops, "accept", G_CALLBACK(accept_drop), journal);
    g_signal_connect(drops, "drop", G_CALLBACK(native_drop), journal);
    gtk_widget_add_controller(GTK_WIDGET(journal->view), GTK_EVENT_CONTROLLER(drops));
    GtkWidget *overlay = gtk_overlay_new();
    gtk_overlay_set_child(GTK_OVERLAY(overlay), GTK_WIDGET(journal->view));
    journal->shield = gtk_drawing_area_new();
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(journal->shield), shield_draw, NULL, NULL);
    gtk_widget_set_visible(journal->shield, journal->hidden);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), journal->shield);
    journal->retry = gtk_box_new(GTK_ORIENTATION_VERTICAL, 14);
    gtk_widget_add_css_class(journal->retry, "journal-cover");
    GtkWidget *message = gtk_label_new(g_getenv("SOLSTONE_JOURNAL_OFFLINE"));
    gtk_label_set_wrap(GTK_LABEL(message), TRUE);
    gtk_label_set_justify(GTK_LABEL(message), GTK_JUSTIFY_CENTER);
    gtk_widget_set_margin_start(message, 16);
    gtk_widget_set_margin_end(message, 16);
    gtk_box_append(GTK_BOX(journal->retry), message);
    GtkWidget *button = gtk_button_new_with_label(g_getenv("SOLSTONE_JOURNAL_RETRY"));
    gtk_widget_set_halign(button, GTK_ALIGN_CENTER);
    gtk_box_append(GTK_BOX(journal->retry), button);
    gtk_widget_set_halign(journal->retry, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(journal->retry, GTK_ALIGN_CENTER);
    gtk_widget_set_visible(journal->retry, FALSE);
    g_signal_connect(button, "clicked", G_CALLBACK(retry_page), journal);
    gtk_overlay_add_overlay(GTK_OVERLAY(overlay), journal->retry);
    gtk_window_set_child(journal->window, overlay);
    dress_window(journal, GTK_OVERLAY(overlay));
    // Only now: the first document already needs the strip's true numbers.
    install_user_scripts(journal);
    g_signal_connect(journal->view, "notify::uri", G_CALLBACK(remember_place), journal);
    g_signal_connect(session, "download-started", G_CALLBACK(download_started), journal);
    g_signal_connect(journal->window, "close-request", G_CALLBACK(closed), journal);
    g_signal_connect(journal->view, "permission-request", G_CALLBACK(permission), journal);
    g_signal_connect(journal->view, "decide-policy", G_CALLBACK(decide), journal);
    g_signal_connect(journal->view, "load-changed", G_CALLBACK(loaded), journal);
    g_signal_connect(journal->view, "load-failed", G_CALLBACK(failed), journal);
    g_signal_connect(journal->view, "web-process-terminated", G_CALLBACK(terminated), journal);
    return TRUE;
}

// The GTK 4.6 compatibility build cannot attach WebKit's content tree to
// AT-SPI. Let the daemon open the same journal destination in the accessible
// system browser when a desktop requests a screen reader.
static gboolean screen_reader_requested(void)
{
    GSettingsSchemaSource *source = g_settings_schema_source_get_default();
    g_autoptr(GSettingsSchema) schema = source ? g_settings_schema_source_lookup(source,
        "org.gnome.desktop.a11y.applications", TRUE) : NULL;
    if (schema && g_settings_schema_has_key(schema, "screen-reader-enabled")) {
        g_autoptr(GSettings) settings = g_settings_new_full(schema, NULL, NULL);
        if (g_settings_get_boolean(settings, "screen-reader-enabled"))
            return TRUE;
    }
    g_autoptr(GDBusConnection) bus = g_bus_get_sync(G_BUS_TYPE_SESSION, NULL, NULL);
    if (!bus)
        return FALSE;
    g_autoptr(GVariant) reply = g_dbus_connection_call_sync(bus, "org.a11y.Bus", "/org/a11y/bus",
        "org.freedesktop.DBus.Properties", "Get",
        g_variant_new("(ss)", "org.a11y.Status", "ScreenReaderEnabled"), G_VARIANT_TYPE("(v)"),
        G_DBUS_CALL_FLAGS_NO_AUTO_START, 300, NULL, NULL);
    if (!reply)
        return FALSE;
    g_autoptr(GVariant) value = NULL;
    g_variant_get(reply, "(v)", &value);
    return g_variant_is_of_type(value, G_VARIANT_TYPE_BOOLEAN) && g_variant_get_boolean(value);
}

static gboolean incoming(GIOChannel *channel, GIOCondition condition, gpointer data)
{
    Journal *journal = data;
    g_autofree char *line = NULL;
    gsize length = 0;
    if ((condition & (G_IO_HUP | G_IO_ERR)) ||
        g_io_channel_read_line(channel, &line, &length, NULL, NULL) != G_IO_STATUS_NORMAL ||
        length > 4096 || !line) {
        g_main_loop_quit(journal->loop);
        return G_SOURCE_REMOVE;
    }
    g_strchomp(line);
    take_view(journal, line);
    if (strcmp(line, "present") == 0) {
        if (journal->pending || !journal->view || !journal->window) {
            g_main_loop_quit(journal->loop);
            return G_SOURCE_REMOVE;
        }
        if (screen_reader_requested()) {
            cancel_auth_session(journal);
            reconcile_imports(journal);
            if (journal->bus)
                g_dbus_connection_flush_sync(journal->bus, NULL, NULL);
            journal->pending = TRUE;
            answer(journal, FALSE);
            return G_SOURCE_REMOVE;
        }
        show_page(journal);
        if (write(journal->reply_fd, "+", 1) != 1) {
            g_main_loop_quit(journal->loop);
            return G_SOURCE_REMOVE;
        }
        return G_SOURCE_CONTINUE;
    }
    if (strcmp(line, "tiles 1") == 0 || strcmp(line, "tiles 0") == 0) {
        if (journal->pending || !journal->view || !journal->window) {
            g_main_loop_quit(journal->loop);
            return G_SOURCE_REMOVE;
        }
        journal->tiles = line[6] == '1';
        if (journal->bus && journal->nonce && journal->tiles_token &&
            journal->manager && journal->host_origin) {
            install_user_scripts(journal);
            g_autofree char *js = g_strdup_printf(
                "if(window===window.top&&location.origin==='%s')"
                "{window.dispatchEvent(new CustomEvent('solstone-tiles-%s',{detail:{token:'%s',tiles:%s}}));}",
                journal->host_origin, journal->tiles_token, journal->tiles_token,
                journal->tiles ? "true" : "false");
            webkit_web_view_evaluate_javascript(journal->view, js, -1, NULL, NULL, NULL, NULL, NULL);
        }
        if (write(journal->reply_fd, "+", 1) != 1) {
            g_main_loop_quit(journal->loop);
            return G_SOURCE_REMOVE;
        }
        return G_SOURCE_CONTINUE;
    }
    g_autoptr(GUri) uri = g_uri_parse(line, G_URI_FLAGS_NONE, NULL);
    if (!journal->view && uri)
        journal->port = g_uri_get_port(uri);
    if (!journal_uri(journal, uri) || journal->port <= 0 ||
        (journal->reserved_port && journal->port != journal->reserved_port) ||
        g_strcmp0(g_uri_get_path(uri), "/_bridge/bootstrap") != 0 ||
        !g_uri_get_query(uri) || g_uri_get_fragment(uri) || journal->pending) {
        g_main_loop_quit(journal->loop);
        return G_SOURCE_REMOVE;
    }
    if (screen_reader_requested()) {
        journal->pending = TRUE;
        answer(journal, FALSE);
        return G_SOURCE_REMOVE;
    }
    journal->pending = TRUE;
    if (!journal->view && !create_view(journal)) {
        answer(journal, FALSE);
        return G_SOURCE_REMOVE;
    }
    if (journal->ready || journal->sleeping || journal->locked || journal->hidden || journal->covered) {
        gboolean was_hidden = journal->hidden;
        journal->hidden = journal->locked || journal->sleeping;
        journal->crashed = FALSE;
        journal->ready = FALSE;
        journal->showing++;
        journal->availability = "unknown";
        cover(journal, TRUE);
        if (was_hidden && !journal->hidden) tell_app(journal, 'V');
    }
    webkit_web_view_load_uri(journal->view, line);
    return G_SOURCE_CONTINUE;
}

static gboolean sandbox_available(void)
{
    g_autofree char *restricted = NULL;
    g_autofree char *profile = NULL;
    if (!g_file_get_contents("/proc/sys/kernel/apparmor_restrict_unprivileged_userns", &restricted, NULL, NULL) ||
        g_strcmp0(g_strstrip(restricted), "1") != 0 ||
        !g_file_get_contents("/proc/self/attr/current", &profile, NULL, NULL) ||
        g_strcmp0(g_strstrip(profile), "unconfined") != 0)
        return TRUE;

    // Under Ubuntu's default namespace restriction, WebKit aborts if bubblewrap
    // cannot start. Let the daemon open the journal in the browser in that case.
    char *args[] = { "/usr/bin/bwrap", "--unshare-user", "--ro-bind", "/", "/", "--", "/usr/bin/true", NULL };
    int status;
    return g_spawn_sync(NULL, args, NULL, G_SPAWN_STDOUT_TO_DEV_NULL | G_SPAWN_STDERR_TO_DEV_NULL,
                        NULL, NULL, NULL, NULL, &status, NULL) &&
        g_spawn_check_wait_status(status, NULL);
}

// Only the UI handles the app's commands. WebKit helpers inherit standard
// output, which can be the same duplex socket as standard input.
static gboolean take_channel(Journal *journal)
{
    journal->command_fd = fcntl(STDIN_FILENO, F_DUPFD_CLOEXEC, 3);
    journal->reply_fd = fcntl(STDOUT_FILENO, F_DUPFD_CLOEXEC, 3);
    if (journal->command_fd < 0 || journal->reply_fd < 0)
        return FALSE;
    int null_fd = open("/dev/null", O_RDWR | O_CLOEXEC);
    if (null_fd < 0)
        return FALSE;
    gboolean ok = dup2(null_fd, STDIN_FILENO) >= 0 && dup2(null_fd, STDOUT_FILENO) >= 0;
    close(null_fd);
    return ok;
}

int main(int argc, char **argv)
{
    sol_private_ipc = argc >= 2 && strcmp(argv[1], "--private-ipc") == 0;
    int next = sol_private_ipc ? 2 : 1;
    gboolean probe = argc == next + 1 && strcmp(argv[next], "--service-probe") == 0;
    if (argc != next && !probe)
        return 2;
    Journal journal = { .events = -1, .availability = "unknown", .showing = 1 };
    if (!take_channel(&journal))
        return 1;
    // GTK uses this as the window's desktop ID without registering another GtkApplication.
    g_set_prgname("org.solpbc.solstone.Window");
    if (!take_reservation(&journal) || !sandbox_available() || !gtk_init_check())
        return 1;
    if (probe)
        return service_probe(journal.reply_fd);
    journal.loop = g_main_loop_new(NULL, FALSE);
    g_autoptr(GMemoryMonitor) memory = g_memory_monitor_dup_default();
    if (journal.reserved_port) {
        g_unix_fd_add(journal.events, G_IO_IN | G_IO_HUP | G_IO_ERR, link_changed, &journal);
        g_signal_connect(memory, "low-memory-warning", G_CALLBACK(memory_low), &journal);
    }
    g_autoptr(GIOChannel) input = g_io_channel_unix_new(journal.command_fd);
    g_io_add_watch(input, G_IO_IN | G_IO_HUP | G_IO_ERR, incoming, &journal);
    g_main_loop_run(journal.loop);
    GtkWindow *window = journal.window;
    if (window)
        gtk_window_destroy(window);
    g_clear_object(&journal.manager);
    g_clear_object(&journal.bus);
    g_clear_object(&journal.drop_files);
    g_free(journal.drop_token);
    g_free(journal.place);
    g_free(journal.token);
    g_free(journal.session_id);
    g_free(journal.nonce);
    g_free(journal.tiles_token);
    g_free(journal.host_origin);
    g_free(journal.host_init_script);
    g_free(journal.document_id);
    g_clear_object(&journal.refusal_socket);
    g_main_loop_unref(journal.loop);
    return 0;
}
