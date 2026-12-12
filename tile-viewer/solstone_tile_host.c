// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// QUALIFIED_BASELINE
// Bundled WebKitGTK 2.54.3 (ENABLE_WEB_RTC=OFF).
// Reference SHA-256 of the qualified host sources this tree lands from:
//   solstone_tile_host.h  75de34e19d4446e337a57920905a216cf52f58b8ccaae93b4511b6de9d4c6dce
//   solstone_tile_host.c  1d5e281ff6456dbebaec4b4e4e44c90ed18e1c3afb3246c8ab0600750ca45a18
//   webkit6_abi.h         8ecac3880ffd9c733d043b1fce29cc33d3fa9c79e977c23e820a71ed27303a94
//   block_primary.c       e32308a5598b502b7701ace71006868882f44888f45f07f8c764de66be041904
// Intentional behavior changes from that .c reference: the pending-pull send path
// below (no evaluate_javascript, so an unsolicited push grants no user activation)
// and the asynchronous tp-data read (the reply is parked in a bounded table and
// answered from the main context, so a journal round trip never blocks GTK).
// Two runtime invariants are mandatory before any tile is shown:
//   1. LD_PRELOAD libsol_block_primary.so, so X11 PRIMARY selection updates are
//      dropped until WebEditorClientGtk is patched in the engine. CLIPBOARD stays.
//   2. Launch under bwrap --unshare-net, overlay /run/avahi-daemon with tmpfs,
//      and bind an nsswitch.conf of "hosts: files dns".

#define _GNU_SOURCE
#include "solstone_tile_host.h"
#include <ctype.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_RESOURCES 1024
#define MAX_ASSET_BYTES (8u * 1024u * 1024u)
#define MAX_TOTAL_BYTES (32u * 1024u * 1024u)
#define MAX_MESSAGE_BYTES (64u * 1024u)
#define MAX_KEY_BYTES 128u
#define MAX_VAL_BYTES 8192u
#define SOL_TILE_MAX_QUEUED_PUSHES 64
#define SOL_TILE_MAX_PENDING_READS 16

/* Bounded outbound pushes waiting for an isolated-world pull. Tested without a WebView. */
typedef struct SolTilePushQueue SolTilePushQueue;
struct SolTilePushQueue {
    char *items[SOL_TILE_MAX_QUEUED_PUSHES];
    size_t count;
};

SolTilePushQueue *sol_tile_push_queue_new(void) {
    return g_new0(SolTilePushQueue, 1);
}

size_t sol_tile_push_queue_length(const SolTilePushQueue *q) {
    return q ? q->count : 0;
}

void sol_tile_push_queue_clear(SolTilePushQueue *q) {
    if (!q) return;
    for (size_t i = 0; i < q->count; i++) {
        g_free(q->items[i]);
        q->items[i] = NULL;
    }
    q->count = 0;
}

void sol_tile_push_queue_free(SolTilePushQueue *q) {
    if (!q) return;
    sol_tile_push_queue_clear(q);
    g_free(q);
}

gboolean sol_tile_push_queue_enqueue(SolTilePushQueue *q, const char *payload) {
    if (!q || !payload) return FALSE;
    if (strlen(payload) > MAX_MESSAGE_BYTES) return FALSE;
    if (q->count >= SOL_TILE_MAX_QUEUED_PUSHES) return FALSE;
    q->items[q->count++] = g_strdup(payload);
    return TRUE;
}

char *sol_tile_push_queue_dequeue(SolTilePushQueue *q) {
    if (!q || q->count == 0) return NULL;
    char *item = q->items[0];
    q->count--;
    if (q->count > 0) {
        memmove(&q->items[0], &q->items[1], q->count * sizeof(char *));
    }
    q->items[q->count] = NULL;
    return item;
}

/* Bounded table of tp-data reads waiting for an answer. Reply and context are
 * opaque here, so the table is tested without a WebView. Ids never repeat. */
typedef struct {
    guint64 id;
    gpointer reply;
    gpointer context;
} SolTileReadSlot;

typedef struct SolTileReadTable SolTileReadTable;
struct SolTileReadTable {
    SolTileReadSlot slots[SOL_TILE_MAX_PENDING_READS];
    guint64 next_id;
};

SolTileReadTable *sol_tile_read_table_new(void) {
    return g_new0(SolTileReadTable, 1);
}

void sol_tile_read_table_free(SolTileReadTable *t) {
    g_free(t);
}

size_t sol_tile_read_table_length(const SolTileReadTable *t) {
    size_t n = 0;
    if (!t) return 0;
    for (size_t i = 0; i < SOL_TILE_MAX_PENDING_READS; i++)
        if (t->slots[i].id) n++;
    return n;
}

/* Parks one read. Returns its id, or 0 when the table is full. */
guint64 sol_tile_read_table_add(SolTileReadTable *t, gpointer reply, gpointer context) {
    if (!t || !reply) return 0;
    for (size_t i = 0; i < SOL_TILE_MAX_PENDING_READS; i++) {
        if (t->slots[i].id == 0) {
            /* One counter for the whole process: a reloaded tile's new host
             * never reuses an id an old reply could still answer. */
            static guint64 process_next_id = 0;
            t->slots[i].id = ++process_next_id;
            t->slots[i].reply = reply;
            t->slots[i].context = context;
            return t->slots[i].id;
        }
    }
    return 0;
}

/* Removes one parked read by id. FALSE when it is unknown or already taken. */
gboolean sol_tile_read_table_take(SolTileReadTable *t, guint64 id, gpointer *reply, gpointer *context) {
    if (!t || id == 0) return FALSE;
    for (size_t i = 0; i < SOL_TILE_MAX_PENDING_READS; i++) {
        if (t->slots[i].id == id) {
            if (reply) *reply = t->slots[i].reply;
            if (context) *context = t->slots[i].context;
            t->slots[i] = (SolTileReadSlot){0};
            return TRUE;
        }
    }
    return FALSE;
}

/* Removes the first parked read, whatever its id. FALSE when none remain. */
gboolean sol_tile_read_table_pop(SolTileReadTable *t, gpointer *reply, gpointer *context) {
    if (!t) return FALSE;
    for (size_t i = 0; i < SOL_TILE_MAX_PENDING_READS; i++) {
        if (t->slots[i].id) return sol_tile_read_table_take(t, t->slots[i].id, reply, context);
    }
    return FALSE;
}

static const char *const HOST_CSP =
    "default-src 'none'; "
    "script-src 'self' 'unsafe-inline'; "
    "style-src 'self' 'unsafe-inline'; "
    "img-src 'self' data: blob:; "
    "font-src 'self' data:; "
    "media-src 'self' data: blob:; "
    "connect-src 'self'; "
    "frame-src 'none'; "
    "worker-src 'none'; "
    "form-action 'none'; "
    "object-src 'none'; "
    "base-uri 'none'; "
    "manifest-src 'none'; "
    "sandbox allow-scripts allow-same-origin; "
    "webrtc 'block'";

static const char *const PERMISSIONS_POLICY =
    "geolocation=(), camera=(), microphone=(), display-capture=(), "
    "clipboard-read=(), clipboard-write=(), web-share=(), payment=(), "
    "publickey-credentials-get=(), publickey-credentials-create=(), "
    "fullscreen=(), usb=(), serial=(), bluetooth=()";

/* Public WebKitFeature identifiers toggled OFF for every tile view. */
static const char *const DISABLED_FEATURES[] = {
    "LinkPreconnect",
    "LinkPreconnectEarlyHints",
    "LinkPreload",
    "LinkPrefetch",
    "SpeculationRulesPrefetch",
    "BeaconAPI",
    "CacheAPI",
    "IndexedDBAPI",
    "Databases",
    "StorageAccessAPI",
    "MediaSession",
    "WebSocket",
    "WebTransport",
    "SharedWorker",
    "ServiceWorkers",
    "BackgroundFetchAPI",
    "PushAPI",
    "Notifications",
    "WebShare",
    "AsyncClipboardAPI",
    "WirelessPlaybackTargetAPI",
    "DownloadAttribute",
    "BroadcastChannel",
    "DeprecationReporting",
    "DOMPasteAccessRequests",
    "Gamepads",
    "GamepadVibrationActuator",
    "SpeechSynthesisAPI",
    NULL,
};

typedef struct {
    char *mime;
    GBytes *data;
    char *extra_csp;
} OwnedAsset;

struct SolTilePackage {
    uint8_t manifest_cid[36];
    GHashTable *assets; /* char* -> OwnedAsset* */
};

struct SolTileHost {
    WebKitWebContext *context;
    WebKitNetworkSession *session;
    WebKitUserContentManager *ucm;
    WebKitWebView *view;
    GSocket *refusal_socket;
    char *filter_dir;
    char *origin_id;
    char *root_url;
    char *world_name;
    char *handler_name;
    char *bridge_token;
    GHashTable *assets; /* copied reference to owned immutable GBytes */
    SolTileAuthFn auth_fn;
    SolTileReadFn read_fn;
    SolTilePrefGetFn pref_get_fn;
    SolTilePrefPutFn pref_put_fn;
    SolTileReadyFn ready_fn;
    gpointer user_data;
    gboolean closed;
    gboolean ready;
    gboolean allow_initial_nav;
    guint canceled_navs;
    guint canceled_downloads;
    guint denied_popups;
    guint denied_prints;
    guint denied_notifications;
    /* At most one parked isolated-world pull. Reply is a boxed type. */
    WebKitScriptMessageReply *pending_reply;
    JSCContext *reply_context;
    SolTilePushQueue queue;
    /* tp-data reads waiting for the owner process's answer. */
    SolTileReadTable reads;
};

static void owned_asset_free(gpointer p) {
    OwnedAsset *a = p;
    if (!a) return;
    g_free(a->mime);
    g_clear_pointer(&a->data, g_bytes_unref);
    g_free(a->extra_csp);
    g_free(a);
}

static OwnedAsset *owned_asset_ref_copy(const OwnedAsset *src) {
    OwnedAsset *a = g_new0(OwnedAsset, 1);
    a->mime = g_strdup(src->mime);
    a->data = g_bytes_ref(src->data);
    a->extra_csp = g_strdup(src->extra_csp);
    return a;
}

const char *sol_tile_host_csp(void) { return HOST_CSP; }
const char *sol_tile_host_permissions_policy(void) { return PERMISSIONS_POLICY; }

void sol_tile_cid_v1(uint8_t codec, const uint8_t *bytes, size_t len, uint8_t out_cid[36]) {
    out_cid[0] = 0x01;
    out_cid[1] = codec;
    out_cid[2] = 0x12;
    out_cid[3] = 0x20;
    GChecksum *cs = g_checksum_new(G_CHECKSUM_SHA256);
    if (len > 0) g_checksum_update(cs, bytes, (gssize)len);
    gsize dlen = 32;
    g_checksum_get_digest(cs, out_cid + 4, &dlen);
    g_checksum_free(cs);
}

static gboolean is_printable_ascii(const char *s, size_t max_len) {
    size_t n = 0;
    for (; s[n] != '\0'; n++) {
        unsigned char c = (unsigned char)s[n];
        if (c < 0x20 || c >= 0x7F || n >= max_len) return FALSE;
    }
    return TRUE;
}

gboolean sol_tile_validate_csp(const char *csp) {
    if (!csp) return TRUE;
    if (!is_printable_ascii(csp, 8192)) return FALSE;
    /* Split on anything outside [A-Za-z0-9-] and reject report-uri / report-to. */
    const char *p = csp;
    while (*p) {
        while (*p && !(isalnum((unsigned char)*p) || *p == '-')) p++;
        const char *start = p;
        while (*p && (isalnum((unsigned char)*p) || *p == '-')) p++;
        size_t tlen = (size_t)(p - start);
        if ((tlen == 10 && g_ascii_strncasecmp(start, "report-uri", 10) == 0) ||
            (tlen == 9 && g_ascii_strncasecmp(start, "report-to", 9) == 0)) {
            return FALSE;
        }
    }
    return TRUE;
}

static gboolean valid_resource_path(const char *path) {
    if (!path || path[0] != '/') return FALSE;
    if (strcmp(path, "/") == 0) return TRUE;
    if (g_str_has_prefix(path, "/.well-known/web-tiles/")) return FALSE;
    for (const char *p = path; *p; p++) {
        unsigned char c = (unsigned char)*p;
        gboolean ok = isalnum(c) || c == '/' || c == '.' || c == '_' || c == '-' || c == '~';
        if (!ok) return FALSE;
    }
    g_auto(GStrv) parts = g_strsplit(path + 1, "/", -1);
    for (int i = 0; parts[i]; i++) {
        if (parts[i][0] == '\0' || strcmp(parts[i], ".") == 0 || strcmp(parts[i], "..") == 0)
            return FALSE;
    }
    return TRUE;
}

SolTilePackage *sol_tile_package_new(
    const SolTileAssetInput *inputs,
    size_t count,
    const uint8_t manifest_cid[36],
    char **err_out)
{
    if (!inputs || count == 0 || count > MAX_RESOURCES || !manifest_cid) {
        if (err_out) *err_out = g_strdup("invalid package count");
        return NULL;
    }
    SolTilePackage *pkg = g_new0(SolTilePackage, 1);
    memcpy(pkg->manifest_cid, manifest_cid, 36);
    pkg->assets = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, owned_asset_free);
    size_t total = 0;
    for (size_t i = 0; i < count; i++) {
        const SolTileAssetInput *in = &inputs[i];
        if (!valid_resource_path(in->path)) {
            if (err_out) *err_out = g_strdup_printf("invalid or reserved path: %s", in->path ? in->path : "(null)");
            sol_tile_package_free(pkg);
            return NULL;
        }
        if (g_hash_table_contains(pkg->assets, in->path)) {
            if (err_out) *err_out = g_strdup_printf("duplicate path: %s", in->path);
            sol_tile_package_free(pkg);
            return NULL;
        }
        if (!in->mime || !in->mime[0] || !is_printable_ascii(in->mime, 256)) {
            if (err_out) *err_out = g_strdup("invalid mime");
            sol_tile_package_free(pkg);
            return NULL;
        }
        if (!sol_tile_validate_csp(in->extra_csp)) {
            if (err_out) *err_out = g_strdup("csp rejected (reporting directive or invalid chars)");
            sol_tile_package_free(pkg);
            return NULL;
        }
        if (in->len > MAX_ASSET_BYTES || total > MAX_TOTAL_BYTES - in->len || !in->cid_v1_raw) {
            if (err_out) *err_out = g_strdup("asset size limit exceeded");
            sol_tile_package_free(pkg);
            return NULL;
        }
        uint8_t computed[36];
        sol_tile_cid_v1(0x55, in->bytes, in->len, computed);
        if (memcmp(computed, in->cid_v1_raw, 36) != 0) {
            if (err_out) *err_out = g_strdup_printf("CID mismatch for %s", in->path);
            sol_tile_package_free(pkg);
            return NULL;
        }
        total += in->len;
        OwnedAsset *a = g_new0(OwnedAsset, 1);
        a->mime = g_strdup(in->mime);
        a->data = g_bytes_new(in->bytes, in->len);
        a->extra_csp = (in->extra_csp && in->extra_csp[0]) ? g_strdup(in->extra_csp) : NULL;
        g_hash_table_insert(pkg->assets, g_strdup(in->path), a);
    }
    OwnedAsset *root = g_hash_table_lookup(pkg->assets, "/");
    if (!root || g_ascii_strncasecmp(root->mime, "text/html", 9) != 0 ||
        (root->mime[9] != '\0' && root->mime[9] != ';' && root->mime[9] != ' ')) {
        if (err_out) *err_out = g_strdup("missing text/html root resource");
        sol_tile_package_free(pkg);
        return NULL;
    }
    return pkg;
}

void sol_tile_package_free(SolTilePackage *pkg) {
    if (!pkg) return;
    g_clear_pointer(&pkg->assets, g_hash_table_unref);
    g_free(pkg);
}

static gboolean is_live(SolTileHost *h) {
    return h && !h->closed && h->view && (!h->auth_fn || h->auth_fn(h->user_data));
}

static SoupMessageHeaders *build_headers(const char *mime, const char *extra_csp) {
    SoupMessageHeaders *hdrs = soup_message_headers_new(SOUP_MESSAGE_HEADERS_RESPONSE);
    soup_message_headers_append(hdrs, "Content-Type", mime);
    g_autofree char *csp = extra_csp ? g_strdup_printf("%s, %s", HOST_CSP, extra_csp) : g_strdup(HOST_CSP);
    soup_message_headers_append(hdrs, "Content-Security-Policy", csp);
    soup_message_headers_append(hdrs, "Connection-Allowlist", "(response-origin)");
    soup_message_headers_append(hdrs, "Permissions-Policy", PERMISSIONS_POLICY);
    soup_message_headers_append(hdrs, "X-DNS-Prefetch-Control", "off");
    soup_message_headers_append(hdrs, "Referrer-Policy", "no-referrer");
    soup_message_headers_append(hdrs, "X-Content-Type-Options", "nosniff");
    soup_message_headers_append(hdrs, "Cache-Control", "no-store");
    return hdrs;
}

static const char *const SOLSTONE_MODULE_PATH = "/.well-known/web-tiles/solstone.js";
static const char *const SOLSTONE_MODULE_MIME = "text/javascript; charset=utf-8";
static const char *const SOLSTONE_MODULE_SOURCE =
    "export const proto = 'solstone.journal.tile'\n"
    "export const v = 1\n";

static SolTileRouteKind resolve_route_table(
    gboolean live,
    const char *method,
    const char *uri_str,
    const char *root_url,
    gboolean has_pin_store,
    GHashTable *assets,
    const OwnedAsset **asset_out,
    const char **static_body_out,
    const char **static_mime_out)
{
    if (asset_out) *asset_out = NULL;
    if (static_body_out) *static_body_out = NULL;
    if (static_mime_out) *static_mime_out = NULL;

    if (!live || g_strcmp0(method, "GET") != 0 || !uri_str || !root_url) {
        return SOL_TILE_ROUTE_DENIED;
    }
    /* Strip optional #fragment; forbid ?query and non-matching origin. */
    g_autofree char *clean_uri = g_strdup(uri_str);
    char *hash = strchr(clean_uri, '#');
    if (hash) *hash = '\0';
    size_t root_len = strlen(root_url);
    if (root_len == 0 || root_url[root_len - 1] != '/' ||
        strchr(clean_uri, '?') != NULL || !g_str_has_prefix(clean_uri, root_url)) {
        return SOL_TILE_ROUTE_DENIED;
    }
    const char *path = clean_uri + root_len - 1; /* starts at '/' */

    if (strcmp(path, "/.well-known/web-tiles/data.js") == 0) {
        return SOL_TILE_ROUTE_DATA_JS;
    }
    if (strcmp(path, SOLSTONE_MODULE_PATH) == 0) {
        if (static_body_out) *static_body_out = SOLSTONE_MODULE_SOURCE;
        if (static_mime_out) *static_mime_out = SOLSTONE_MODULE_MIME;
        return SOL_TILE_ROUTE_SOLSTONE_JS;
    }
    if (strcmp(path, "/.well-known/web-tiles/pin-store.js") == 0 && has_pin_store) {
        return SOL_TILE_ROUTE_PIN_STORE_JS;
    }
    const OwnedAsset *a = assets ? g_hash_table_lookup(assets, path) : NULL;
    if (a) {
        if (asset_out) *asset_out = a;
        return SOL_TILE_ROUTE_ASSET;
    }
    return SOL_TILE_ROUTE_NOT_FOUND;
}

SolTileRouteKind sol_tile_resolve_route(
    gboolean live,
    const char *method,
    const char *uri,
    const char *root_url,
    gboolean has_pin_store,
    const SolTilePackage *pkg,
    const char **static_body_out,
    const char **static_mime_out)
{
    return resolve_route_table(
        live,
        method,
        uri,
        root_url,
        has_pin_store,
        pkg ? pkg->assets : NULL,
        NULL,
        static_body_out,
        static_mime_out);
}

/* Serve verified in-memory resources + reserved /.well-known/web-tiles/{data,solstone,pin-store}.js */
static void on_uri_scheme(WebKitURISchemeRequest *req, gpointer user_data) {
    SolTileHost *h = user_data;
    if (!h) {
        GError *e = g_error_new_literal(G_IO_ERROR, G_IO_ERROR_PERMISSION_DENIED, "denied");
        webkit_uri_scheme_request_finish_error(req, e);
        g_error_free(e);
        return;
    }
    const char *method = webkit_uri_scheme_request_get_http_method(req);
    const char *uri_str = webkit_uri_scheme_request_get_uri(req);
    gboolean live = is_live(h) && webkit_uri_scheme_request_get_web_view(req) == h->view;
    const OwnedAsset *asset = NULL;
    const char *static_body = NULL;
    const char *static_mime = NULL;
    SolTileRouteKind route = resolve_route_table(
        live,
        method,
        uri_str,
        h->root_url,
        h->pref_get_fn != NULL || h->pref_put_fn != NULL,
        h->assets,
        &asset,
        &static_body,
        &static_mime);

    if (route == SOL_TILE_ROUTE_DENIED) {
        GError *e = g_error_new_literal(G_IO_ERROR, G_IO_ERROR_PERMISSION_DENIED, "denied");
        webkit_uri_scheme_request_finish_error(req, e);
        g_error_free(e);
        return;
    }

    g_autoptr(GBytes) body = NULL;
    const char *mime = "text/plain; charset=utf-8";
    const char *extra_csp = NULL;
    guint status = 200;

    if (route == SOL_TILE_ROUTE_DATA_JS) {
        g_autofree char *js = g_strdup_printf(
            "const tok = '%s';\n"
            "const listeners = new Set();\n"
            "const pending = new Map();\n"
            "let seq = 0;\n"
            "window.addEventListener('message', ev => {\n"
            "  if (ev.source !== window || !ev.data || ev.data.__sol !== tok) return;\n"
            "  if (ev.data.dir === 'reply') {\n"
            "    const p = pending.get(ev.data.id);\n"
            "    if (!p) return;\n"
            "    pending.delete(ev.data.id);\n"
            "    if (ev.data.ok) p.resolve(ev.data.value); else p.reject(new Error(ev.data.error || 'denied'));\n"
            "  } else if (ev.data.dir === 'push') {\n"
            "    for (const fn of Array.from(listeners)) { try { fn(ev.data.payload); } catch (_) {} }\n"
            "  }\n"
            "});\n"
            "function rpc(action, payload) {\n"
            "  return new Promise((resolve, reject) => {\n"
            "    const id = ++seq;\n"
            "    pending.set(id, { resolve, reject });\n"
            "    window.postMessage({ __sol: tok, dir: 'req', id, action, payload }, '*');\n"
            "  });\n"
            "}\n"
            "export function addDataHandler(fn) { if (typeof fn === 'function') listeners.add(fn); }\n"
            "export function removeDataHandler(fn) { listeners.delete(fn); }\n"
            "export function listen() { return rpc('ready', null); }\n"
            "export async function sendData(payload) {\n"
            "  const reply = await rpc('data', payload);\n"
            "  if (reply !== null && reply !== undefined) {\n"
            "    for (const fn of Array.from(listeners)) { try { fn(reply); } catch (_) {} }\n"
            "  }\n"
            "  return reply;\n"
            "}\n",
            h->bridge_token);
        gsize js_len = strlen(js);
        body = g_bytes_new_take(g_steal_pointer(&js), js_len);
        mime = "text/javascript; charset=utf-8";
    } else if (route == SOL_TILE_ROUTE_SOLSTONE_JS) {
        body = g_bytes_new_static(static_body, strlen(static_body));
        mime = static_mime;
    } else if (route == SOL_TILE_ROUTE_PIN_STORE_JS) {
        g_autofree char *js = g_strdup_printf(
            "const tok = '%s';\n"
            "const pending = new Map();\n"
            "let seq = 100000;\n"
            "window.addEventListener('message', ev => {\n"
            "  if (ev.source !== window || !ev.data || ev.data.__sol !== tok || ev.data.dir !== 'reply') return;\n"
            "  const p = pending.get(ev.data.id);\n"
            "  if (!p) return;\n"
            "  pending.delete(ev.data.id);\n"
            "  if (ev.data.ok) p.resolve(ev.data.value); else p.reject(new Error(ev.data.error || 'denied'));\n"
            "});\n"
            "function rpc(action, payload) {\n"
            "  return new Promise((resolve, reject) => {\n"
            "    const id = ++seq;\n"
            "    pending.set(id, { resolve, reject });\n"
            "    window.postMessage({ __sol: tok, dir: 'req', id, action, payload }, '*');\n"
            "  });\n"
            "}\n"
            "export const get = key => rpc('get', { key });\n"
            "export const put = (key, value) => rpc('put', { key, value });\n",
            h->bridge_token);
        gsize js_len = strlen(js);
        body = g_bytes_new_take(g_steal_pointer(&js), js_len);
        mime = "text/javascript; charset=utf-8";
    } else if (route == SOL_TILE_ROUTE_ASSET && asset) {
        body = g_bytes_ref(asset->data);
        mime = asset->mime;
        extra_csp = asset->extra_csp;
    } else {
        status = 404;
        body = g_bytes_new_static("", 0);
    }

    gsize len = 0;
    const void *ptr = g_bytes_get_data(body, &len);
    g_autoptr(GInputStream) stream = g_memory_input_stream_new_from_data(g_memdup2(ptr, len), (gssize)len, g_free);
    g_autoptr(WebKitURISchemeResponse) resp = webkit_uri_scheme_response_new(stream, (gint64)len);
    webkit_uri_scheme_response_set_status(resp, status, status == 200 ? "OK" : "Not Found");
    webkit_uri_scheme_response_set_content_type(resp, mime);
    SoupMessageHeaders *hdrs = build_headers(mime, extra_csp);
    webkit_uri_scheme_response_set_http_headers(resp, hdrs);
    webkit_uri_scheme_request_finish_with_response(req, resp);
}

static gboolean reply_json(WebKitScriptMessageReply *reply, JSCContext *jctx, const char *json_payload) {
    if (!reply || !jctx || !json_payload) return FALSE;
    JSCValue *v = jsc_value_new_from_json(jctx, json_payload);
    if (!v) return FALSE;
    webkit_script_message_reply_return_value(reply, v);
    g_object_unref(v);
    return TRUE;
}

/* Finish a parked pull and every parked read with "closed", drop their
 * contexts, and free queued payloads. */
static void abandon_parked_reply(SolTileHost *h) {
    if (!h) return;
    if (h->pending_reply) {
        webkit_script_message_reply_return_error_message(h->pending_reply, "closed");
        webkit_script_message_reply_unref(h->pending_reply);
        h->pending_reply = NULL;
    }
    g_clear_object(&h->reply_context);
    sol_tile_push_queue_clear(&h->queue);
    gpointer reply = NULL, context = NULL;
    while (sol_tile_read_table_pop(&h->reads, &reply, &context)) {
        webkit_script_message_reply_return_error_message(reply, "closed");
        webkit_script_message_reply_unref(reply);
        if (context) g_object_unref(context);
    }
}

/* Minimal JSON string field parser for fixed envelope format: "action\njson_payload". */
static gboolean on_script_message(
    WebKitUserContentManager *ucm,
    JSCValue *value,
    WebKitScriptMessageReply *reply,
    gpointer user_data)
{
    (void)ucm;
    SolTileHost *h = user_data;
    if (!is_live(h)) {
        webkit_script_message_reply_return_error_message(reply, "closed");
        return TRUE;
    }
    const char *cur = webkit_web_view_get_uri(h->view);
    if (!cur || !g_str_has_prefix(cur, h->root_url)) {
        webkit_script_message_reply_return_error_message(reply, "origin_mismatch");
        return TRUE;
    }
    if (!jsc_value_is_string(value)) {
        webkit_script_message_reply_return_error_message(reply, "invalid");
        return TRUE;
    }
    g_autofree char *raw = jsc_value_to_string(value);
    if (!raw || strlen(raw) > MAX_MESSAGE_BYTES + 64) {
        webkit_script_message_reply_return_error_message(reply, "too_large");
        return TRUE;
    }
    char *nl = strchr(raw, '\n');
    if (!nl) {
        webkit_script_message_reply_return_error_message(reply, "invalid");
        return TRUE;
    }
    *nl = '\0';
    const char *action = raw;
    const char *arg = nl + 1;
    JSCContext *jctx = jsc_value_get_context(value);

    if (strcmp(action, "ready") == 0) {
        h->ready = TRUE;
        JSCValue *v = jsc_value_new_from_json(jctx, "true");
        webkit_script_message_reply_return_value(reply, v);
        g_object_unref(v);
        if (h->ready_fn) h->ready_fn(h, h->user_data);
        return TRUE;
    }
    /* Isolated world only. The page-world relay never forwards this action. */
    if (strcmp(action, "solstone-internal-pull") == 0) {
        if (!h->ready || !jctx) {
            webkit_script_message_reply_return_error_message(reply, "invalid");
            return TRUE;
        }
        if (h->pending_reply) {
            webkit_script_message_reply_return_error_message(reply, "busy");
            return TRUE;
        }
        char *queued;
        while ((queued = sol_tile_push_queue_dequeue(&h->queue)) != NULL) {
            gboolean ok = reply_json(reply, jctx, queued);
            g_free(queued);
            if (ok) return TRUE;
        }
        /* The signal unrefs this boxed reply on return. Hold one ref so the
         * completion stays parked until send_json or close. */
        h->pending_reply = webkit_script_message_reply_ref(reply);
        h->reply_context = g_object_ref(jctx);
        return TRUE;
    }
    if (!h->ready || strlen(arg) > MAX_MESSAGE_BYTES) {
        webkit_script_message_reply_return_error_message(reply, "not_ready");
        return TRUE;
    }
    if (strcmp(action, "data") == 0) {
        if (!h->read_fn || !jctx) {
            webkit_script_message_reply_return_error_message(reply, "unavailable");
            return TRUE;
        }
        /* The signal unrefs this boxed reply on return. Hold one ref so it stays
         * parked until complete_read or close answers it. */
        WebKitScriptMessageReply *held = webkit_script_message_reply_ref(reply);
        guint64 id = sol_tile_read_table_add(&h->reads, held, g_object_ref(jctx));
        if (id == 0) {
            webkit_script_message_reply_unref(held);
            g_object_unref(jctx);
            webkit_script_message_reply_return_error_message(reply, "busy");
            return TRUE;
        }
        h->read_fn(h, id, arg, h->user_data);
        return TRUE;
    }
    if (strcmp(action, "get") == 0) {
        if (!h->pref_get_fn || arg[0] == '\0' || strlen(arg) > MAX_KEY_BYTES) {
            webkit_script_message_reply_return_error_message(reply, "denied");
            return TRUE;
        }
        g_autofree char *val = h->pref_get_fn(arg, h->user_data);
        if (!val) {
            JSCValue *v = jsc_value_new_from_json(jctx, "null");
            webkit_script_message_reply_return_value(reply, v);
            g_object_unref(v);
            return TRUE;
        }
        GString *esc = g_string_new("\"");
        for (const char *p = val; *p; p++) {
            unsigned char c = (unsigned char)*p;
            if (c == '"' || c == '\\') { g_string_append_c(esc, '\\'); g_string_append_c(esc, (char)c); }
            else if (c == '\n') g_string_append(esc, "\\n");
            else if (c == '\r') g_string_append(esc, "\\r");
            else if (c < 0x20) g_string_append_printf(esc, "\\u%04x", c);
            else g_string_append_c(esc, (char)c);
        }
        g_string_append_c(esc, '"');
        JSCValue *v = jsc_value_new_from_json(jctx, esc->str);
        g_string_free(esc, TRUE);
        webkit_script_message_reply_return_value(reply, v);
        g_object_unref(v);
        return TRUE;
    }
    if (strcmp(action, "put") == 0) {
        char *sep = strchr((char *)arg, '\n');
        if (!h->pref_put_fn || !sep) {
            webkit_script_message_reply_return_error_message(reply, "denied");
            return TRUE;
        }
        *sep = '\0';
        const char *k = arg;
        const char *val = sep + 1;
        if (k[0] == '\0' || strlen(k) > MAX_KEY_BYTES || strlen(val) > MAX_VAL_BYTES ||
            !h->pref_put_fn(k, val, h->user_data)) {
            webkit_script_message_reply_return_error_message(reply, "denied");
            return TRUE;
        }
        JSCValue *v = jsc_value_new_from_json(jctx, "true");
        webkit_script_message_reply_return_value(reply, v);
        g_object_unref(v);
        return TRUE;
    }
    webkit_script_message_reply_return_error_message(reply, "unsupported");
    return TRUE;
}

static gboolean on_decide_policy(WebKitWebView *view, WebKitPolicyDecision *dec,
                                 WebKitPolicyDecisionType type, gpointer user_data)
{
    SolTileHost *h = user_data;
    if (!is_live(h) || view != h->view) {
        webkit_policy_decision_ignore(dec);
        return TRUE;
    }
    if (type == WEBKIT_POLICY_DECISION_TYPE_RESPONSE) {
        WebKitResponsePolicyDecision *rdec = (WebKitResponsePolicyDecision *)dec;
        WebKitURIResponse *resp = webkit_response_policy_decision_get_response(rdec);
        const char *u = webkit_uri_response_get_uri(resp);
        if (webkit_response_policy_decision_is_main_frame_main_resource(rdec) &&
            g_strcmp0(u, h->root_url) == 0 &&
            webkit_response_policy_decision_is_mime_type_supported(rdec)) {
            return FALSE;
        }
        h->canceled_navs++;
        webkit_policy_decision_ignore(dec);
        return TRUE;
    }
    if (type == WEBKIT_POLICY_DECISION_TYPE_NEW_WINDOW_ACTION) {
        h->denied_popups++;
        webkit_policy_decision_ignore(dec);
        return TRUE;
    }
    WebKitNavigationAction *act = webkit_navigation_policy_decision_get_navigation_action(
        (WebKitNavigationPolicyDecision *)dec);
    const char *u = webkit_uri_request_get_uri(webkit_navigation_action_get_request(act));
    if (h->allow_initial_nav && g_strcmp0(u, h->root_url) == 0) {
        h->allow_initial_nav = FALSE;
        return FALSE;
    }
    h->canceled_navs++;
    webkit_policy_decision_ignore(dec);
    return TRUE;
}

static void on_download_started(WebKitNetworkSession *s, WebKitDownload *dl, gpointer user_data) {
    (void)s;
    SolTileHost *h = user_data;
    h->canceled_downloads++;
    webkit_download_cancel(dl);
}

static gboolean on_permission(WebKitWebView *v, WebKitPermissionRequest *req, gpointer d) {
    (void)v; (void)d;
    webkit_permission_request_deny(req);
    return TRUE;
}

static GtkWidget *on_create(WebKitWebView *v, WebKitNavigationAction *a, gpointer user_data) {
    (void)v; (void)a;
    SolTileHost *h = user_data;
    h->denied_popups++;
    return NULL;
}

static gboolean on_print(WebKitWebView *v, WebKitPrintOperation *op, gpointer user_data) {
    (void)v; (void)op;
    SolTileHost *h = user_data;
    h->denied_prints++;
    return TRUE;
}

static gboolean on_notification(WebKitWebView *v, WebKitNotification *n, gpointer user_data) {
    (void)v;
    SolTileHost *h = user_data;
    h->denied_notifications++;
    webkit_notification_close(n);
    return TRUE;
}

static gboolean on_file_chooser(WebKitWebView *v, WebKitFileChooserRequest *r, gpointer d) {
    (void)v; (void)d;
    webkit_file_chooser_request_cancel(r);
    return TRUE;
}

static gboolean on_script_dialog(WebKitWebView *v, WebKitScriptDialog *dlg, gpointer d) {
    (void)v; (void)d;
    webkit_script_dialog_close(dlg);
    return TRUE;
}

static void on_web_process_terminated(WebKitWebView *v, int reason, gpointer user_data) {
    (void)v; (void)reason;
    sol_tile_host_close((SolTileHost *)user_data);
}

/* Synchronous compile of exact-origin catch-all content filter. */
typedef struct {
    GMainLoop *loop;
    WebKitUserContentFilter *filter;
    GError *err;
} FilterCompile;

static void on_filter_saved(GObject *src, GAsyncResult *res, gpointer data) {
    FilterCompile *fc = data;
    fc->filter = webkit_user_content_filter_store_save_finish(
        (WebKitUserContentFilterStore *)src, res, &fc->err);
    g_main_loop_quit(fc->loop);
}

static WebKitUserContentFilter *compile_exact_filter(const char *dir, const char *origin_id, char **err_out) {
    /* origin_id contains only [a-z0-9-]; '-' is literal outside [...]. */
    g_autofree char *json = g_strdup_printf(
        "[{\"trigger\":{\"url-filter\":\".*\"},\"action\":{\"type\":\"block\"}},"
        "{\"trigger\":{\"url-filter\":\"^tile://%s/\"},\"action\":{\"type\":\"ignore-previous-rules\"}},"
        "{\"trigger\":{\"url-filter\":\"^blob:tile://%s/\",\"resource-type\":[\"image\",\"media\"]},\"action\":{\"type\":\"ignore-previous-rules\"}},"
        "{\"trigger\":{\"url-filter\":\"^data:\",\"resource-type\":[\"image\",\"media\"]},\"action\":{\"type\":\"ignore-previous-rules\"}}]",
        origin_id, origin_id);
    WebKitUserContentFilterStore *store = webkit_user_content_filter_store_new(dir);
    GBytes *bytes = g_bytes_new_static(json, strlen(json));
    FilterCompile fc = { .loop = g_main_loop_new(NULL, FALSE) };
    webkit_user_content_filter_store_save(store, "tile-exact", bytes, NULL, on_filter_saved, &fc);
    g_main_loop_run(fc.loop);
    g_main_loop_unref(fc.loop);
    g_bytes_unref(bytes);
    g_object_unref(store);
    if (!fc.filter) {
        if (err_out) *err_out = g_strdup(fc.err ? fc.err->message : "filter compile failed");
        g_clear_error(&fc.err);
    }
    return fc.filter;
}

static gboolean bind_refusal_proxy(SolTileHost *h, WebKitNetworkSession *session) {
    g_autoptr(GInetAddress) lo = g_inet_address_new_loopback(G_SOCKET_FAMILY_IPV4);
    g_autoptr(GSocketAddress) addr = g_inet_socket_address_new(lo, 0);
    h->refusal_socket = g_socket_new(G_SOCKET_FAMILY_IPV4, G_SOCKET_TYPE_STREAM, G_SOCKET_PROTOCOL_TCP, NULL);
    if (!h->refusal_socket || !g_socket_bind(h->refusal_socket, addr, FALSE, NULL))
        return FALSE;
    g_autoptr(GSocketAddress) bound = g_socket_get_local_address(h->refusal_socket, NULL);
    if (!bound) return FALSE;
    guint16 port = g_inet_socket_address_get_port(G_INET_SOCKET_ADDRESS(bound));
    g_autofree char *proxy_uri = g_strdup_printf("http://127.0.0.1:%u", port);
    /* NULL ignore_hosts => ZERO loopback or LAN bypass exemptions. */
    WebKitNetworkProxySettings *ps = webkit_network_proxy_settings_new(proxy_uri, NULL);
    webkit_network_session_set_proxy_settings(session, WEBKIT_NETWORK_PROXY_MODE_CUSTOM, ps);
    webkit_network_proxy_settings_free(ps);
    return TRUE;
}

static void rm_tree(const char *path) {
    if (!path) return;
    GDir *d = g_dir_open(path, 0, NULL);
    if (d) {
        const char *name;
        while ((name = g_dir_read_name(d)) != NULL) {
            g_autofree char *child = g_build_filename(path, name, NULL);
            if (g_file_test(child, G_FILE_TEST_IS_DIR)) rm_tree(child);
            else remove(child);
        }
        g_dir_close(d);
    }
    remove(path);
}

SolTileHost *sol_tile_host_new(
    const SolTilePackage *pkg,
    SolTileAuthFn auth_fn,
    SolTileReadFn read_fn,
    SolTilePrefGetFn pref_get_fn,
    SolTilePrefPutFn pref_put_fn,
    SolTileReadyFn ready_fn,
    gpointer user_data,
    const char *fixed_origin_id_for_test,
    gboolean keep_text_interaction,
    char **err_out)
{
    if (!pkg || (auth_fn && !auth_fn(user_data))) {
        if (err_out) *err_out = g_strdup("unauthorized or null package");
        return NULL;
    }
    SolTileHost *h = g_new0(SolTileHost, 1);
    h->auth_fn = auth_fn;
    h->read_fn = read_fn;
    h->pref_get_fn = pref_get_fn;
    h->pref_put_fn = pref_put_fn;
    h->ready_fn = ready_fn;
    h->user_data = user_data;
    h->allow_initial_nav = TRUE;
    h->origin_id = fixed_origin_id_for_test ? g_ascii_strdown(fixed_origin_id_for_test, -1) : g_uuid_string_random();
    h->root_url = g_strdup_printf("tile://%s/", h->origin_id);
    g_autofree char *u1 = g_uuid_string_random();
    g_autofree char *u2 = g_uuid_string_random();
    g_autofree char *u3 = g_uuid_string_random();
    h->world_name = g_strdup_printf("sol_tile_world_%s", u1);
    h->handler_name = g_strdup_printf("sol_tile_msg_%s", u2);
    for (char *p = h->handler_name; *p; p++) if (*p == '-') *p = '_';
    h->bridge_token = g_strdup(u3);

    h->assets = g_hash_table_new_full(g_str_hash, g_str_equal, g_free, owned_asset_free);
    GHashTableIter it;
    gpointer k, v;
    g_hash_table_iter_init(&it, pkg->assets);
    while (g_hash_table_iter_next(&it, &k, &v)) {
        g_hash_table_insert(h->assets, g_strdup((const char *)k), owned_asset_ref_copy((const OwnedAsset *)v));
    }

    h->filter_dir = g_dir_make_tmp("solstone-tile-filter-XXXXXX", NULL);
    if (!h->filter_dir) {
        if (err_out) *err_out = g_strdup("mkdtemp failed");
        sol_tile_host_free(h);
        return NULL;
    }
    WebKitUserContentFilter *filter = compile_exact_filter(h->filter_dir, h->origin_id, err_out);
    if (!filter) {
        sol_tile_host_free(h);
        return NULL;
    }

    h->context = webkit_web_context_new();
    WebKitSecurityManager *sec = webkit_web_context_get_security_manager(h->context);
    webkit_security_manager_register_uri_scheme_as_secure(sec, "tile");
    webkit_security_manager_register_uri_scheme_as_cors_enabled(sec, "tile");
    webkit_security_manager_register_uri_scheme_as_display_isolated(sec, "tile");
    webkit_web_context_register_uri_scheme(h->context, "tile", on_uri_scheme, h, NULL);

    h->session = webkit_network_session_new_ephemeral();
    if (!webkit_network_session_is_ephemeral(h->session) || !bind_refusal_proxy(h, h->session)) {
        webkit_user_content_filter_unref(filter);
        if (err_out) *err_out = g_strdup("failed to bind ephemeral session / refusal proxy");
        sol_tile_host_free(h);
        return NULL;
    }
    webkit_network_session_set_persistent_credential_storage_enabled(h->session, FALSE);
    webkit_network_session_set_tls_errors_policy(h->session, WEBKIT_TLS_ERRORS_POLICY_FAIL);
    WebKitCookieManager *cm = webkit_network_session_get_cookie_manager(h->session);
    webkit_cookie_manager_set_accept_policy(cm, WEBKIT_COOKIE_POLICY_ACCEPT_NEVER);

    h->ucm = webkit_user_content_manager_new();
    webkit_user_content_manager_add_filter(h->ucm, filter);
    webkit_user_content_filter_unref(filter);

    /* Register raw native handler strictly inside an isolated WebKitScriptWorld,
     * never exposed to the page world. Relay only in the top frame at exact root URL. */
    if (!webkit_user_content_manager_register_script_message_handler_with_reply(
            h->ucm, h->handler_name, h->world_name)) {
        if (err_out) *err_out = g_strdup("failed to register script message handler");
        sol_tile_host_free(h);
        return NULL;
    }
    g_autofree char *sig = g_strdup_printf("script-message-with-reply-received::%s", h->handler_name);
    g_signal_connect(h->ucm, sig, G_CALLBACK(on_script_message), h);

    g_autofree char *relay_js = g_strdup_printf(
        "(() => {\n"
        "  const tok = '%s';\n"
        "  const root = '%s';\n"
        "  const port = window.webkit.messageHandlers['%s'];\n"
        "  let pullStarted = false;\n"
        "  async function pullLoop() {\n"
        "    while (true) {\n"
        "      let msg;\n"
        "      try {\n"
        "        msg = await port.postMessage('solstone-internal-pull\\n');\n"
        "      } catch (_) {\n"
        "        return;\n"
        "      }\n"
        "      if (msg !== null && msg !== undefined) {\n"
        "        window.postMessage({ __sol: tok, dir: 'push', payload: msg }, '*');\n"
        "      }\n"
        "    }\n"
        "  }\n"
        "  window.addEventListener('message', async ev => {\n"
        "    if (ev.source !== window || !ev.data || ev.data.__sol !== tok || ev.data.dir !== 'req') return;\n"
        "    const base = location.href.split('#')[0];\n"
        "    if (base !== root) return;\n"
        "    const { id, action, payload } = ev.data;\n"
        "    let wire = '';\n"
        "    if (action === 'ready') wire = 'ready\\n';\n"
        "    else if (action === 'data') wire = 'data\\n' + JSON.stringify(payload);\n"
        "    else if (action === 'get' && payload && typeof payload.key === 'string') wire = 'get\\n' + payload.key;\n"
        "    else if (action === 'put' && payload && typeof payload.key === 'string' && typeof payload.value === 'string')\n"
        "      wire = 'put\\n' + payload.key + '\\n' + payload.value;\n"
        /* Page world cannot request a pull. Anything else, including
         * solstone-internal-pull, is rejected here and never reaches the port. */
        "    else { window.postMessage({ __sol: tok, dir: 'reply', id, ok: false, error: 'invalid' }, '*'); return; }\n"
        "    try {\n"
        "      const val = await port.postMessage(wire);\n"
        "      window.postMessage({ __sol: tok, dir: 'reply', id, ok: true, value: val }, '*');\n"
        "      if (action === 'ready' && !pullStarted) {\n"
        "        pullStarted = true;\n"
        "        pullLoop();\n"
        "      }\n"
        "    } catch (e) {\n"
        "      window.postMessage({ __sol: tok, dir: 'reply', id, ok: false, error: String(e) }, '*');\n"
        "    }\n"
        "  });\n"
        "})();\n",
        h->bridge_token, h->root_url, h->handler_name);
    WebKitUserScript *relay = webkit_user_script_new_for_world(
        relay_js, WEBKIT_USER_CONTENT_INJECT_TOP_FRAME,
        WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, h->world_name, NULL, NULL);
    webkit_user_content_manager_add_script(h->ucm, relay);
    webkit_user_script_unref(relay);

    /* Defense-in-depth page-world hardening across all frames. */
    const char *doc_start =
        "(() => {\n"
        "  for (const k of ['RTCPeerConnection','webkitRTCPeerConnection','RTCDataChannel']) {\n"
        "    try { Object.defineProperty(globalThis, k, { value: undefined, writable: false, configurable: false }); } catch (_) {}\n"
        "  }\n"
        "  try { Object.defineProperty(Navigator.prototype, 'geolocation', { value: undefined, writable: false, configurable: false }); } catch (_) {}\n"
        "})();\n";
    WebKitUserScript *ds = webkit_user_script_new(
        doc_start, WEBKIT_USER_CONTENT_INJECT_ALL_FRAMES,
        WEBKIT_USER_SCRIPT_INJECT_AT_DOCUMENT_START, NULL, NULL);
    webkit_user_content_manager_add_script(h->ucm, ds);
    webkit_user_script_unref(ds);

    WebKitSettings *s = webkit_settings_new();
    webkit_settings_set_enable_webrtc(s, FALSE);
    webkit_settings_set_enable_media_stream(s, FALSE);
    /* The bundled engine deprecates these three. They are set for an engine
     * where they still take effect. */
    G_GNUC_BEGIN_IGNORE_DEPRECATIONS
    webkit_settings_set_enable_dns_prefetching(s, FALSE);
    webkit_settings_set_enable_hyperlink_auditing(s, FALSE);
    webkit_settings_set_enable_offline_web_application_cache(s, FALSE);
    G_GNUC_END_IGNORE_DEPRECATIONS
    webkit_settings_set_enable_html5_database(s, FALSE);
    webkit_settings_set_enable_html5_local_storage(s, FALSE);
    webkit_settings_set_enable_page_cache(s, FALSE);
    webkit_settings_set_enable_developer_extras(s, FALSE);
    webkit_settings_set_enable_encrypted_media(s, FALSE);
    webkit_settings_set_enable_fullscreen(s, FALSE);
    webkit_settings_set_enable_back_forward_navigation_gestures(s, FALSE);
    webkit_settings_set_javascript_can_open_windows_automatically(s, FALSE);
    webkit_settings_set_javascript_can_access_clipboard(s, FALSE);
    webkit_settings_set_allow_modal_dialogs(s, FALSE);
    webkit_settings_set_allow_file_access_from_file_urls(s, FALSE);
    webkit_settings_set_allow_universal_access_from_file_urls(s, FALSE);
    webkit_settings_set_allow_top_navigation_to_data_urls(s, FALSE);
    webkit_settings_set_media_playback_requires_user_gesture(s, TRUE);

    WebKitFeatureList *fl = webkit_settings_get_all_features();
    gsize nfeat = webkit_feature_list_get_length(fl);
    for (gsize i = 0; i < nfeat; i++) {
        WebKitFeature *f = webkit_feature_list_get(fl, i);
        const char *fid = webkit_feature_get_identifier(f);
        if (!fid) continue;
        if (!keep_text_interaction && strcmp(fid, "TextInteraction") == 0) {
            webkit_settings_set_feature_enabled(s, f, FALSE);
            continue;
        }
        for (int j = 0; DISABLED_FEATURES[j]; j++) {
            if (strcmp(fid, DISABLED_FEATURES[j]) == 0) {
                webkit_settings_set_feature_enabled(s, f, FALSE);
                break;
            }
        }
    }
    webkit_feature_list_unref(fl);

    h->view = g_object_new(
        WEBKIT_TYPE_WEB_VIEW,
        "web-context", h->context,
        "network-session", h->session,
        "user-content-manager", h->ucm,
        "settings", s,
        "default-content-security-policy", HOST_CSP,
        NULL);
    g_object_ref_sink(h->view);
    g_object_unref(s);

    g_signal_connect(h->session, "download-started", G_CALLBACK(on_download_started), h);
    g_signal_connect(h->view, "decide-policy", G_CALLBACK(on_decide_policy), h);
    g_signal_connect(h->view, "permission-request", G_CALLBACK(on_permission), h);
    g_signal_connect(h->view, "create", G_CALLBACK(on_create), h);
    g_signal_connect(h->view, "print", G_CALLBACK(on_print), h);
    g_signal_connect(h->view, "show-notification", G_CALLBACK(on_notification), h);
    g_signal_connect(h->view, "run-file-chooser", G_CALLBACK(on_file_chooser), h);
    g_signal_connect(h->view, "script-dialog", G_CALLBACK(on_script_dialog), h);
    g_signal_connect(h->view, "web-process-terminated", G_CALLBACK(on_web_process_terminated), h);

    webkit_web_view_load_uri(h->view, h->root_url);
    return h;
}

GtkWidget *sol_tile_host_widget(SolTileHost *h) { return h ? GTK_WIDGET(h->view) : NULL; }
WebKitWebView *sol_tile_host_web_view(SolTileHost *h) { return h ? h->view : NULL; }
const char *sol_tile_host_root_url(SolTileHost *h) { return h ? h->root_url : NULL; }
guint sol_tile_host_canceled_navs(SolTileHost *h) { return h ? h->canceled_navs : 0; }
guint sol_tile_host_canceled_downloads(SolTileHost *h) { return h ? h->canceled_downloads : 0; }
guint sol_tile_host_denied_popups(SolTileHost *h) { return h ? h->denied_popups : 0; }
guint sol_tile_host_denied_prints(SolTileHost *h) { return h ? h->denied_prints : 0; }
guint sol_tile_host_denied_notifications(SolTileHost *h) { return h ? h->denied_notifications : 0; }

gboolean sol_tile_host_send_json(SolTileHost *h, const char *json_payload) {
    if (!is_live(h) || !h->ready || !json_payload || strlen(json_payload) > MAX_MESSAGE_BYTES)
        return FALSE;
    if (h->pending_reply) {
        if (!reply_json(h->pending_reply, h->reply_context, json_payload))
            return FALSE;
        webkit_script_message_reply_unref(h->pending_reply);
        h->pending_reply = NULL;
        g_clear_object(&h->reply_context);
        return TRUE;
    }
    return sol_tile_push_queue_enqueue(&h->queue, json_payload);
}

gboolean sol_tile_host_complete_read(SolTileHost *h, guint64 read_id,
                                     const char *json_payload, const char *error_code) {
    if (!h) return FALSE;
    gpointer reply = NULL, context = NULL;
    if (!sol_tile_read_table_take(&h->reads, read_id, &reply, &context)) return FALSE;
    gboolean answered = FALSE;
    if (json_payload && is_live(h) && strlen(json_payload) <= MAX_MESSAGE_BYTES)
        answered = reply_json(reply, context, json_payload);
    if (!answered) {
        const char *code = !is_live(h) ? "closed" : (json_payload ? "denied" : error_code);
        webkit_script_message_reply_return_error_message(reply, code ? code : "denied");
    }
    webkit_script_message_reply_unref(reply);
    if (context) g_object_unref(context);
    return answered;
}

void sol_tile_host_close(SolTileHost *h) {
    if (!h || h->closed) return;
    h->closed = TRUE;
    h->ready = FALSE;
    h->read_fn = NULL;
    h->pref_get_fn = NULL;
    h->pref_put_fn = NULL;
    h->ready_fn = NULL;
    abandon_parked_reply(h);
    if (h->view) {
        gtk_widget_set_visible(GTK_WIDGET(h->view), FALSE);
        webkit_web_view_stop_loading(h->view);
    }
    if (h->ucm) {
        webkit_user_content_manager_remove_all_filters(h->ucm);
        webkit_user_content_manager_remove_all_scripts(h->ucm);
        webkit_user_content_manager_unregister_script_message_handler(
            h->ucm, h->handler_name, h->world_name);
    }
    if (h->assets) g_hash_table_remove_all(h->assets);
    if (h->filter_dir) {
        rm_tree(h->filter_dir);
        g_clear_pointer(&h->filter_dir, g_free);
    }
}

void sol_tile_host_free(SolTileHost *h) {
    if (!h) return;
    sol_tile_host_close(h);
    g_clear_object(&h->view);
    g_clear_object(&h->ucm);
    g_clear_object(&h->session);
    g_clear_object(&h->context);
    g_clear_object(&h->refusal_socket);
    g_clear_pointer(&h->assets, g_hash_table_unref);
    g_free(h->origin_id);
    g_free(h->root_url);
    g_free(h->world_name);
    g_free(h->handler_name);
    g_free(h->bridge_token);
    g_free(h);
}
