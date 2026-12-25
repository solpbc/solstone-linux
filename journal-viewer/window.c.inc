// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// The window around the page: a clear strip with the desktop's own buttons over
// it, full screen, the keys and the size. window-host-contract.json is what the
// page and this window say to each other.
enum { STRIP = 46, STRIP_INSET = 8, MIN_WIDTH = 360, MIN_HEIGHT = 480,
       WIDTH = 1000, HEIGHT = 720, FIRST_DIGIT_KEY = 10, FULL_TOP = 4, FULL_SIDE = 10, FULL_GAP = 6 };

static const char WINDOW_CSS[] =
    // Without a compositor GTK leaves a frame around a window that fills the screen.
    "window.solid-csd.fullscreen,window.solid-csd.maximized{padding:0;border:none;box-shadow:none;}"
    ".journal-slot{background:none;box-shadow:none;border:none;min-height:0;padding:0;margin:0;}"
    ".journal-strip,.journal-strip windowcontrols{background:none;box-shadow:none;border:none;}"
    // The page's light sky darkens late in the evening, so the ink there is full.
    ".journal-strip:not(.dark),.journal-strip:not(.dark) windowcontrols{opacity:1;filter:none;}"
    ".journal-strip:not(.dark) windowcontrols>button:not(:hover):not(:active),"
    ".journal-strip:not(.dark) windowcontrols>button:not(:hover):not(:active)>image{color:#1A1A1A;opacity:1;filter:none;}"
    ".journal-full button{min-width:30px;min-height:30px;padding:0;border-radius:9px;"
    "border:1px solid #ECE3D0;background:#FCF3E4;color:#1A1A1A;box-shadow:none;text-shadow:none;}"
    ".journal-full button:hover{background:#FEFCF8;}"
    ".journal-full.dark button{border-color:#484038;background:#221C19;color:#FCF3E4;}"
    ".journal-full.dark button:hover{background:#2E2622;}"
    ".journal-cover.warm{color:#1A1A1A;}.journal-cover.warm.dark{color:#FCF3E4;}";

static GdkRGBA theme_ground(GtkWidget *widget)
{
    GdkRGBA bg;
    GtkStyleContext *style = gtk_widget_get_style_context(widget);
    if (!gtk_style_context_lookup_color(style, "theme_bg_color", &bg)) {
        GdkRGBA ink;
        gtk_style_context_get_color(style, &ink);
        double shade = ink.green > 0.5 ? 0.12 : 0.97;
        bg = (GdkRGBA){ shade, shade, shade, 1 };
    }
    bg.alpha = 1;
    return bg;
}

// Above an older journal's page the strip takes that page's own background.
static void ground_draw(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer data)
{
    (void)w; (void)h;
    Journal *j = data;
    GdkRGBA ground = j->ground.alpha > 0 ? j->ground : theme_ground(GTK_WIDGET(area));
    cairo_set_source_rgb(cr, ground.red, ground.green, ground.blue);
    cairo_paint(cr);
}

// The page picks its light or dark look by the same two settings.
static gboolean dark_theme(void)
{
    gboolean prefer = FALSE;
    g_autofree char *name = NULL;
    g_object_get(gtk_settings_get_default(), "gtk-application-prefer-dark-theme", &prefer, "gtk-theme-name", &name, NULL);
    return prefer || (name && g_str_has_suffix(name, "-dark"));
}

// A contrast theme keeps its own colors.
static gboolean contrast_theme(void)
{
    g_autofree char *name = NULL;
    g_object_get(gtk_settings_get_default(), "gtk-theme-name", &name, NULL);
    g_autofree char *small = name ? g_ascii_strdown(name, -1) : NULL;
    return small && (strstr(small, "contrast") || g_str_has_suffix(small, "-hc") || strstr(small, "-hc-"));
}

// The plain ground of a covered page, as light or dark as the page.
static GdkRGBA cover_ground(GtkWidget *widget)
{
    if (contrast_theme()) return theme_ground(widget);
    GdkRGBA ground;
    gdk_rgba_parse(&ground, dark_theme() ? "#221C19" : "#FEFCF8");
    return ground;
}

static gboolean buttons_on_left(void)
{
    g_autofree char *layout = NULL;
    g_object_get(gtk_settings_get_default(), "gtk-decoration-layout", &layout, NULL);
    const char *colon = layout ? strchr(layout, ':') : NULL;
    const char *close = layout ? strstr(layout, "close") : NULL;
    return close && (!colon || close < colon);
}

// The page can keep clear of the buttons only when its document says so and
// this window's own script is in it to tell it where they are.
static gboolean page_runs_to_top(Journal *j)
{
    WebKitWebResource *main = webkit_web_view_get_main_resource(j->view);
    WebKitURIResponse *response = main ? webkit_web_resource_get_response(main) : NULL;
    SoupMessageHeaders *headers = response ? webkit_uri_response_get_http_headers(response) : NULL;
    const char *type = headers ? soup_message_headers_get_one(headers, "Content-Type") : NULL;
    return j->nonce && type && strstr(type, WINDOW_PARAMETER);
}

// The page's own pixel grows with its zoom and with the desktop's text size.
static double page_scale(Journal *j)
{
    int dpi = 0;
    g_object_get(gtk_settings_get_default(), "gtk-xft-dpi", &dpi, NULL);
    return webkit_web_view_get_zoom_level(j->view) * (dpi > 0 ? dpi / (96.0 * 1024) : 1);
}

static char *window_state(Journal *j)
{
    double scale = page_scale(j);
    char strip[G_ASCII_DTOSTR_BUF_SIZE], start[G_ASCII_DTOSTR_BUF_SIZE], end[G_ASCII_DTOSTR_BUF_SIZE];
    g_ascii_formatd(strip, sizeof(strip), "%.6g", j->strip / scale);
    g_ascii_formatd(start, sizeof(start), "%.6g", j->start / scale);
    g_ascii_formatd(end, sizeof(end), "%.6g", j->end / scale);
    return g_strdup_printf("{\"version\":1,\"strip\":%s,\"start\":%s,\"end\":%s}", strip, start, end);
}

static void dispatch_window(Journal *j, const char *detail)
{
    g_autofree char *js = g_strdup_printf(
        "if(window===window.top&&location.origin==='%s')"
        "dispatchEvent(new CustomEvent('%s',{detail:%s}));", j->host_origin, WINDOW_EVENT, detail);
    webkit_web_view_evaluate_javascript(j->view, js, -1, NULL, NULL, NULL, NULL, NULL);
}

static void lay_out(Journal *j)
{
    if (!j->window || !j->strip_bar) return;
    gboolean rtl = gtk_widget_get_direction(j->strip_bar) == GTK_TEXT_DIR_RTL;
    // Text that runs from the right turns the desktop's own order around.
    gboolean full = gtk_window_is_fullscreen(j->window), left = buttons_on_left() != rtl;
    gtk_widget_set_visible(j->strip_handle, !full);
    gtk_widget_set_visible(j->full_buttons, full);
    gboolean dark = dark_theme();
    (dark ? gtk_widget_add_css_class : gtk_widget_remove_css_class)(j->full_buttons, "dark");
    (dark ? gtk_widget_add_css_class : gtk_widget_remove_css_class)(j->strip_handle, "dark");
    (dark ? gtk_widget_add_css_class : gtk_widget_remove_css_class)(j->retry, "dark");
    (contrast_theme() ? gtk_widget_remove_css_class : gtk_widget_add_css_class)(j->retry, "warm");
    gtk_widget_queue_draw(j->shield);
    gtk_widget_set_halign(j->full_buttons, left != rtl ? GTK_ALIGN_START : GTK_ALIGN_END);
    // The X is always the one in the corner.
    gtk_box_reorder_child_after(GTK_BOX(j->full_buttons), left != rtl ? j->full_out : j->full_close,
                                left != rtl ? j->full_close : j->full_out);
    // Hidden parts measure as nothing, so full screen keeps the last height.
    int natural = 0, start = 0, end = 0;
    gtk_widget_measure(j->strip_bar, GTK_ORIENTATION_VERTICAL, -1, NULL, &natural, NULL, NULL);
    int strip = full ? MAX(STRIP, j->strip) : MAX(STRIP, natural);
    if (full) {
        start = left ? strip : 0;
        end = left ? 0 : strip;
    } else {
        gboolean first = !gtk_window_controls_get_empty(GTK_WINDOW_CONTROLS(j->controls_start));
        gboolean last = !gtk_window_controls_get_empty(GTK_WINDOW_CONTROLS(j->controls_end));
        start = (rtl ? last : first) ? strip : 0;
        end = (rtl ? first : last) ? strip : 0;
    }
    gtk_widget_set_size_request(j->strip_handle, -1, strip);
    gtk_widget_set_size_request(j->strip_ground, -1, strip);
    // A cover is one plain ground up to the top edge.
    gtk_widget_set_visible(j->strip_ground, !j->to_top && !j->covered);
    gtk_widget_set_margin_top(GTK_WIDGET(j->view), j->to_top ? 0 : strip);
    double scale = page_scale(j);
    if (strip == j->strip && start == j->start && end == j->end && scale == j->scale) return;
    j->scale = scale;
    j->strip = strip;
    j->start = start;
    j->end = end;
    // The next document starts with this. The one on screen hears it as it changes.
    install_user_scripts(j);
    if (j->to_top) {
        g_autofree char *state = window_state(j);
        dispatch_window(j, state);
    }
}

static void lay_out_again(GObject *source, GParamSpec *spec, gpointer data)
{
    (void)source; (void)spec;
    lay_out(data);
}

static void read_ground(Journal *j);

static void ground_moved(GObject *source, GAsyncResult *result, gpointer data)
{
    Journal *j = data;
    j->ground_watched = FALSE;
    g_autoptr(JSCValue) moved = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, NULL);
    // A document that went takes its watch along. The next one starts its own.
    if (moved) read_ground(j);
}

static void ground_read(GObject *source, GAsyncResult *result, gpointer data)
{
    Journal *j = data;
    g_autoptr(JSCValue) value = webkit_web_view_call_async_javascript_function_finish(WEBKIT_WEB_VIEW(source), result, NULL);
    g_autofree char *text = value && jsc_value_is_string(value) ? jsc_value_to_string(value) : NULL;
    GdkRGBA ground;
    if (!text || !j->window) return;
    if (gdk_rgba_parse(&ground, text) && ground.alpha == 1) {
        j->ground = ground;
        gtk_widget_queue_draw(j->strip_ground);
    }
    if (j->ground_watched) return;
    j->ground_watched = TRUE;
    // The page's sky moves through the day, and its own lock comes and goes.
    webkit_web_view_call_async_javascript_function(j->view,
        "return new Promise(done=>{const sky=document.getElementById('sunarc');"
        "const watch=new MutationObserver(()=>{watch.disconnect();done(true)});"
        "watch.observe(document.documentElement,{attributeFilter:['data-dashboard-covered']});"
        "if(sky)watch.observe(sky,{attributeFilter:['style']});"
        "setTimeout(()=>done(true),60000)})",
        -1, NULL, NULL, NULL, NULL, ground_moved, j);
}

static void read_ground(Journal *j)
{
    if (j->to_top || !j->committed || j->hidden) return;
    // The page paints its sky a moment after it has loaded. Until then the sky
    // wears its color for midday, whatever the hour.
    webkit_web_view_call_async_javascript_function(j->view,
        "const color=e=>{const c=e&&getComputedStyle(e).backgroundColor;return c&&/^rgb\\(/.test(c)?c:''};"
        "const root=document.documentElement,locked=()=>root.hasAttribute('data-dashboard-covered');"
        "const sky=()=>document.getElementById('sunarc');"
        "for(let i=0;i<(sky()?100:30)&&!locked()&&!sky()?.style.backgroundColor;i++)"
        "await new Promise(done=>setTimeout(done,100));"
        "return locked()&&color(document.getElementById('dashboard-lock-screen'))||color(sky())||color(document.body)||color(root)",
        -1, NULL, NULL, NULL, NULL, ground_read, j);
}

// ---- a view by its number in the side menu

static void send_asked(Journal *j)
{
    // Not to a document that is going, or gone.
    if (!j->asked || !j->menu_drawn || j->navigating || j->hidden) return;
    g_autofree char *detail = g_strdup_printf("{\"version\":1,\"open\":%d}", j->asked);
    j->asked = 0;
    dispatch_window(j, detail);
}

static void ask_for_view(Journal *j, int number)
{
    if (j->committed && !j->to_top) return;
    j->asked = number;
    send_asked(j);
}

static void window_committed(Journal *j)
{
    // The watch on the page's color went with the last document.
    j->menu_drawn = j->navigating = j->ground_watched = FALSE;
    j->to_top = page_runs_to_top(j);
    if (!j->to_top) j->asked = 0;
    lay_out(j);
}

static void window_message(Journal *j, const char *type)
{
    if (!j->to_top) return;
    if (!strcmp(type, WINDOW_MENU)) {
        j->menu_drawn = TRUE;
        send_asked(j);
    } else if (!j->covered && gtk_window_is_fullscreen(j->window)) {
        gtk_window_unfullscreen(j->window);
    }
}

// ---- coming to the front

static gboolean on_x11(Journal *j)
{
    return g_str_has_prefix(G_OBJECT_TYPE_NAME(gtk_widget_get_display(GTK_WIDGET(j->window))), "GdkX11");
}

// On Wayland only the window with the focus can hand it on, with a token.
static char *focus_token(Journal *j, GdkEvent *event)
{
    GdkDisplay *display = gtk_widget_get_display(GTK_WIDGET(j->window));
    // On X11 it is the time of the press that counts.
    if (on_x11(j))
        return g_strdup_printf("_TIME%u", event ? gdk_event_get_time(event) : 0);
    g_autoptr(GAppInfo) app = g_app_info_create_from_commandline("solstone-linux", "solstone",
        G_APP_INFO_CREATE_NONE, NULL);
    g_autoptr(GdkAppLaunchContext) launch = gdk_display_get_app_launch_context(display);
    return app ? g_app_launch_context_get_startup_notify_id(G_APP_LAUNCH_CONTEXT(launch), app, NULL) : NULL;
}

static void show_home(Journal *j, GdkEvent *event)
{
    if (!j->bus) return;
    g_autofree char *token = focus_token(j, event);
    g_dbus_connection_call(j->bus, "org.solpbc.solstone.Observer1", "/org/solpbc/solstone/Observer1",
        "org.solpbc.solstone.Observer1", "ShowHome", g_variant_new("(s)", token ? token : ""),
        NULL, G_DBUS_CALL_FLAGS_NO_AUTO_START, 5000, NULL, NULL, NULL);
}

// The daemon can end a command with a view's number and a focus token. Both are
// kept before the window is presented, which is when the token counts.
static void take_view(Journal *j, char *command)
{
    gboolean address = g_str_has_prefix(command, "http://");
    if (!address && !g_str_has_prefix(command, "present ")) return;
    // Another address is the later wish, so a number that still waited is gone.
    if (address) j->asked = 0;
    char *number = strchr(command, ' ');
    if (!number) return;
    *number++ = '\0';
    if (*number < '1' || *number > '0' + WINDOW_MENU_MAX || (number[1] && number[1] != ' ')) return;
    g_free(j->token);
    j->token = number[1] && number[2] ? g_strdup(number + 2) : NULL;
    // An address replaces the page that is there now, so it can't take the number.
    if (address) j->navigating = TRUE;
    ask_for_view(j, *number - '0');
}

static void present_window(Journal *j)
{
    // A window that was put away comes back as it was, but never in full screen.
    if (j->maximized && !gtk_widget_get_visible(GTK_WIDGET(j->window))) gtk_window_maximize(j->window);
    if (j->token) gtk_window_set_startup_id(j->window, j->token);
    g_clear_pointer(&j->token, g_free);
    gtk_window_present(j->window);
}

// ---- the size

static char *size_file(void)
{
    return g_build_filename(g_get_user_state_dir(), "solstone-linux", "journal-window", "size", NULL);
}

static void save_size(Journal *j)
{
    g_clear_handle_id(&j->saving, g_source_remove);
    // Full screen is never kept. What was saved before it still stands.
    if (gtk_window_is_fullscreen(j->window)) return;
    int width = 0, height = 0;
    gtk_window_get_default_size(j->window, &width, &height);
    j->maximized = gtk_window_is_maximized(j->window);
    if (width < MIN_WIDTH || height < MIN_HEIGHT) return;
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_key_file_set_integer(file, "window", "width", width);
    g_key_file_set_integer(file, "window", "height", height);
    g_key_file_set_boolean(file, "window", "maximized", j->maximized);
    g_autofree char *path = size_file();
    g_autofree char *folder = g_path_get_dirname(path);
    g_mkdir_with_parents(folder, 0700);
    // Not synced: on a busy disk that would hold up the window for seconds.
    gsize length = 0;
    g_autofree char *text = g_key_file_to_data(file, &length, NULL);
    g_file_set_contents_full(path, text, (gssize)length, G_FILE_SET_CONTENTS_NONE, 0600, NULL);
}

static gboolean save_size_now(gpointer data)
{
    Journal *j = data;
    j->saving = 0;
    save_size(j);
    return G_SOURCE_REMOVE;
}

static void size_changed(GObject *window, GParamSpec *spec, gpointer data)
{
    (void)window; (void)spec;
    Journal *j = data;
    if (gtk_window_is_fullscreen(j->window) || !gtk_widget_get_visible(GTK_WIDGET(j->window))) return;
    g_clear_handle_id(&j->saving, g_source_remove);
    j->saving = g_timeout_add(400, save_size_now, j);
}

static void restore_size(Journal *j)
{
    int width = WIDTH, height = HEIGHT, widest = 0, tallest = 0;
    g_autoptr(GKeyFile) file = g_key_file_new();
    g_autofree char *path = size_file();
    if (g_key_file_load_from_file(file, path, G_KEY_FILE_NONE, NULL)) {
        int saved_width = g_key_file_get_integer(file, "window", "width", NULL);
        int saved_height = g_key_file_get_integer(file, "window", "height", NULL);
        if (saved_width >= MIN_WIDTH && saved_height >= MIN_HEIGHT) {
            width = saved_width;
            height = saved_height;
        }
        j->maximized = g_key_file_get_boolean(file, "window", "maximized", NULL);
        if (j->maximized) gtk_window_maximize(j->window);
    }
    // A screen may have gone since. Never open larger than the ones there are.
    GListModel *screens = gdk_display_get_monitors(gtk_widget_get_display(GTK_WIDGET(j->window)));
    for (guint i = 0; i < g_list_model_get_n_items(screens); i++) {
        g_autoptr(GdkMonitor) screen = g_list_model_get_item(screens, i);
        GdkRectangle room;
        gdk_monitor_get_geometry(screen, &room);
        widest = MAX(widest, room.width);
        tallest = MAX(tallest, room.height);
    }
    if (widest) width = MIN(width, MAX(widest, MIN_WIDTH));
    if (tallest) height = MIN(height, MAX(tallest, MIN_HEIGHT));
    gtk_window_set_default_size(j->window, width, height);
}

// ---- the keys

// The number on a key, also where a digit needs Shift, as on a French keyboard.
static int number_key(GdkEvent *event, guint key, guint code)
{
    guint32 typed = gdk_keyval_to_unicode(key);
    if (typed >= '0' && typed <= '9') return (int)typed - '0';
    if (key >= GDK_KEY_KP_Space && key <= GDK_KEY_KP_9) return -1;
    GdkKeymapKey *keys = NULL;
    guint *values = NULL;
    int count = 0, number = -1;
    if (event && gdk_display_map_keycode(gdk_event_get_display(event), code, &keys, &values, &count)) {
        for (int i = 0; i < count && number < 0; i++) {
            guint32 on_key = gdk_keyval_to_unicode(values[i]);
            if (keys[i].group == (int)gdk_key_event_get_layout(event) && keys[i].level < 2 &&
                on_key >= '0' && on_key <= '9') number = (int)on_key - '0';
        }
    }
    g_free(keys);
    g_free(values);
    // A Thai or Hindi keyboard has its own signs there, so the key's place counts.
    if (number < 0 && code >= FIRST_DIGIT_KEY && code < FIRST_DIGIT_KEY + 10) number = (int)(code - FIRST_DIGIT_KEY + 1) % 10;
    return number;
}

static gboolean letter_key(GdkEvent *event, guint key, guint letter)
{
    if (!event) return FALSE;
    GdkKeyMatch match = gdk_key_event_matches(event, letter, GDK_CONTROL_MASK);
    // Another layout's W counts only on a keyboard with no Latin letters.
    return match == GDK_KEY_MATCH_EXACT ||
        (match == GDK_KEY_MATCH_PARTIAL && gdk_keyval_to_unicode(key) >= 0x80);
}

static void toggle_full(Journal *j)
{
    if (gtk_window_is_fullscreen(j->window)) gtk_window_unfullscreen(j->window);
    else {
        // The size to come back to, also after a resize a moment ago.
        save_size(j);
        gtk_window_fullscreen(j->window);
    }
}

static void key_released(GtkEventControllerKey *controller, guint key, guint code,
                         GdkModifierType modifiers, gpointer data)
{
    (void)key; (void)modifiers;
    Journal *j = data;
    if (code == j->held) j->held = 0;
    if (code == j->control) j->control = 0;
    if (!j->handing || j->held || j->control) return;
    j->handing = FALSE;
    show_home(j, gtk_event_controller_get_current_event(GTK_EVENT_CONTROLLER(controller)));
}

static void focus_moved(GObject *window, GParamSpec *spec, gpointer data)
{
    (void)window; (void)spec;
    Journal *j = data;
    j->held = j->control = 0;
    j->handing = FALSE;
}

// A key that is held down counts once.
static gboolean first_press(Journal *j, guint code)
{
    gboolean first = code != j->held;
    j->held = code;
    return first;
}

static gboolean key_pressed(GtkEventControllerKey *controller, guint key, guint code,
                            GdkModifierType modifiers, gpointer data)
{
    Journal *j = data;
    GdkEvent *event = gtk_event_controller_get_current_event(GTK_EVENT_CONTROLLER(controller));
    if (key == GDK_KEY_Control_L || key == GDK_KEY_Control_R) j->control = code;
    modifiers &= gtk_accelerator_get_default_mod_mask();
    if (!modifiers && key == GDK_KEY_F11) {
        if (first_press(j, code)) toggle_full(j);
        return TRUE;
    }
    if (!modifiers && key == GDK_KEY_Escape) {
        // It belongs to the page, unless the page can't have it.
        GtkWidget *focus = gtk_window_get_focus(j->window), *view = GTK_WIDGET(j->view);
        gboolean in_page = focus && (focus == view || gtk_widget_is_ancestor(focus, view));
        if (!gtk_window_is_fullscreen(j->window) || (in_page && !j->covered)) return FALSE;
        gtk_window_unfullscreen(j->window);
        return TRUE;
    }
    if (modifiers != GDK_CONTROL_MASK) return FALSE;
    if (letter_key(event, key, GDK_KEY_w)) {
        gtk_window_close(j->window);
        return TRUE;
    }
    int number = number_key(event, key, code);
    if (number < 0) return FALSE;
    if (!first_press(j, code)) return TRUE;
    if (number) ask_for_view(j, number);
    else if (on_x11(j)) show_home(j, event);
    // GNOME takes a key's token only while that key is down, or when it was the
    // last one let go. Home needs longer than a short press, so that one asks.
    else j->handing = TRUE;
    return TRUE;
}

// ---- the page's own menu

static gboolean page_menu(WebKitWebView *view, WebKitContextMenu *menu, WebKitHitTestResult *hit, gpointer data)
{
    (void)view; (void)hit; (void)data;
    g_autoptr(GList) items = g_list_copy(webkit_context_menu_get_items(menu));
    WebKitContextMenuItem *last = NULL;
    for (GList *at = items; at; at = at->next) {
        WebKitContextMenuItem *item = at->data;
        gboolean line = webkit_context_menu_item_is_separator(item);
        switch (line ? WEBKIT_CONTEXT_MENU_ACTION_NO_ACTION : webkit_context_menu_item_get_stock_action(item)) {
        case WEBKIT_CONTEXT_MENU_ACTION_GO_BACK:
        case WEBKIT_CONTEXT_MENU_ACTION_GO_FORWARD:
        case WEBKIT_CONTEXT_MENU_ACTION_STOP:
        case WEBKIT_CONTEXT_MENU_ACTION_RELOAD:
            webkit_context_menu_remove(menu, item);
            continue;
        default:
            break;
        }
        // No line first, last, or after another.
        if (line && (!last || webkit_context_menu_item_is_separator(last))) webkit_context_menu_remove(menu, item);
        else last = item;
    }
    if (last && webkit_context_menu_item_is_separator(last)) webkit_context_menu_remove(menu, last);
    return webkit_context_menu_get_n_items(menu) == 0;
}

// ---- the parts

static void icon_draw(GtkDrawingArea *area, cairo_t *cr, int w, int h, gpointer data)
{
    // The two inward arrows and the X, on the design's 14 and 12 point grids.
    static const double OUT[][3][2] = {
        {{13, 1}, {8.6, 5.4}, {8.6, 5.4}}, {{8.6, 2}, {8.6, 5.4}, {12, 5.4}},
        {{1, 13}, {5.4, 8.6}, {5.4, 8.6}}, {{5.4, 12}, {5.4, 8.6}, {2, 8.6}} };
    static const double CROSS[][3][2] = {
        {{1.5, 1.5}, {10.5, 10.5}, {10.5, 10.5}}, {{10.5, 1.5}, {1.5, 10.5}, {1.5, 10.5}} };
    gboolean cross = GPOINTER_TO_INT(data);
    const double (*lines)[3][2] = cross ? CROSS : OUT;
    double grid = cross ? 12 : 14;
    GdkRGBA ink;
    gtk_style_context_get_color(gtk_widget_get_style_context(GTK_WIDGET(area)), &ink);
    gdk_cairo_set_source_rgba(cr, &ink);
    cairo_scale(cr, w / grid, h / grid);
    cairo_set_line_width(cr, cross ? 1.5 : 1.6);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_ROUND);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_ROUND);
    for (int i = 0; i < (cross ? 2 : 4); i++) {
        cairo_move_to(cr, lines[i][0][0], lines[i][0][1]);
        cairo_line_to(cr, lines[i][1][0], lines[i][1][1]);
        cairo_line_to(cr, lines[i][2][0], lines[i][2][1]);
    }
    cairo_stroke(cr);
}

static GtkWidget *full_button(const char *name, gboolean cross)
{
    GtkWidget *button = gtk_button_new(), *icon = gtk_drawing_area_new();
    gtk_drawing_area_set_content_width(GTK_DRAWING_AREA(icon), 13);
    gtk_drawing_area_set_content_height(GTK_DRAWING_AREA(icon), 13);
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(icon), icon_draw, GINT_TO_POINTER(cross), NULL);
    gtk_widget_set_halign(icon, GTK_ALIGN_CENTER);
    gtk_widget_set_valign(icon, GTK_ALIGN_CENTER);
    gtk_button_set_child(GTK_BUTTON(button), icon);
    gtk_widget_set_focus_on_click(button, FALSE);
    if (name) gtk_accessible_update_property(GTK_ACCESSIBLE(button), GTK_ACCESSIBLE_PROPERTY_LABEL, name, -1);
    return button;
}

static void leave_full(GtkButton *button, gpointer data)
{
    (void)button;
    gtk_window_unfullscreen(((Journal *)data)->window);
}

static void close_window(GtkButton *button, gpointer data)
{
    (void)button;
    gtk_window_close(((Journal *)data)->window);
}

static void dress_window(Journal *j, GtkOverlay *overlay)
{
    g_autoptr(GtkCssProvider) css = gtk_css_provider_new();
    gtk_css_provider_load_from_data(css, WINDOW_CSS, -1);
    gtk_style_context_add_provider_for_display(gtk_widget_get_display(GTK_WIDGET(j->window)),
        GTK_STYLE_PROVIDER(css), GTK_STYLE_PROVIDER_PRIORITY_APPLICATION);
    // An empty title slot keeps the window's own frame, edges and shadow.
    GtkWidget *slot = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    gtk_widget_add_css_class(slot, "journal-slot");
    gtk_window_set_titlebar(j->window, slot);
    gtk_widget_set_size_request(GTK_WIDGET(j->window), MIN_WIDTH, MIN_HEIGHT);

    j->strip_ground = gtk_drawing_area_new();
    gtk_drawing_area_set_draw_func(GTK_DRAWING_AREA(j->strip_ground), ground_draw, j, NULL);
    gtk_widget_set_valign(j->strip_ground, GTK_ALIGN_START);

    j->strip_bar = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, 0);
    // The desktop's settings outlive the window, so the parts say when they go.
    g_object_add_weak_pointer(G_OBJECT(j->strip_bar), (gpointer *)&j->strip_bar);
    gtk_widget_set_margin_start(j->strip_bar, STRIP_INSET);
    gtk_widget_set_margin_end(j->strip_bar, STRIP_INSET);
    j->controls_start = gtk_window_controls_new(GTK_PACK_START);
    j->controls_end = gtk_window_controls_new(GTK_PACK_END);
    gtk_widget_set_hexpand(j->controls_end, TRUE);
    gtk_widget_set_halign(j->controls_end, GTK_ALIGN_END);
    gtk_box_append(GTK_BOX(j->strip_bar), j->controls_start);
    gtk_box_append(GTK_BOX(j->strip_bar), j->controls_end);
    j->strip_handle = gtk_window_handle_new();
    gtk_widget_add_css_class(j->strip_handle, "journal-strip");
    gtk_widget_set_valign(j->strip_handle, GTK_ALIGN_START);
    gtk_window_handle_set_child(GTK_WINDOW_HANDLE(j->strip_handle), j->strip_bar);

    const char *out = g_getenv("SOLSTONE_JOURNAL_LEAVE_FULL_SCREEN");
    j->full_out = full_button(out, FALSE);
    j->full_close = full_button(g_dgettext("gtk40", "Close"), TRUE);
    g_signal_connect(j->full_out, "clicked", G_CALLBACK(leave_full), j);
    g_signal_connect(j->full_close, "clicked", G_CALLBACK(close_window), j);
    j->full_buttons = gtk_box_new(GTK_ORIENTATION_HORIZONTAL, FULL_GAP);
    gtk_widget_add_css_class(j->full_buttons, "journal-full");
    gtk_widget_set_valign(j->full_buttons, GTK_ALIGN_START);
    gtk_widget_set_margin_top(j->full_buttons, FULL_TOP);
    gtk_widget_set_margin_start(j->full_buttons, FULL_SIDE);
    gtk_widget_set_margin_end(j->full_buttons, FULL_SIDE);
    gtk_box_append(GTK_BOX(j->full_buttons), j->full_out);
    gtk_box_append(GTK_BOX(j->full_buttons), j->full_close);

    gtk_overlay_add_overlay(overlay, j->strip_ground);
    gtk_overlay_add_overlay(overlay, j->strip_handle);
    gtk_overlay_add_overlay(overlay, j->full_buttons);
    g_signal_connect(j->controls_start, "notify::empty", G_CALLBACK(lay_out_again), j);
    g_signal_connect(j->controls_end, "notify::empty", G_CALLBACK(lay_out_again), j);
    g_signal_connect(j->window, "notify::fullscreened", G_CALLBACK(lay_out_again), j);
    for (const char *const *name = (const char *const[]){ "notify::gtk-application-prefer-dark-theme",
         "notify::gtk-theme-name", "notify::gtk-decoration-layout", "notify::gtk-xft-dpi", NULL }; *name; name++)
        g_signal_connect(gtk_settings_get_default(), *name, G_CALLBACK(lay_out_again), j);
    g_signal_connect(j->view, "notify::zoom-level", G_CALLBACK(lay_out_again), j);
    restore_size(j);
    g_signal_connect(j->window, "notify::default-width", G_CALLBACK(size_changed), j);
    g_signal_connect(j->window, "notify::default-height", G_CALLBACK(size_changed), j);
    g_signal_connect(j->window, "notify::maximized", G_CALLBACK(size_changed), j);
    g_signal_connect(j->view, "context-menu", G_CALLBACK(page_menu), j);
    lay_out(j);
}
