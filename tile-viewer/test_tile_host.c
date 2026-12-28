// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Pure unit tests for tile package checks, the pending-pull queue, the parked
// read table and the seal's self-check predicates.
// No WebView is created.

#include "glow_notice.h"
#include "solstone_tile_host.h"
#include "tile_seal.h"

#include <glib/gstdio.h>

#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <unistd.h>
#include <string.h>

typedef struct SolTilePushQueue SolTilePushQueue;
SolTilePushQueue *sol_tile_push_queue_new(void);
void sol_tile_push_queue_free(SolTilePushQueue *queue);
void sol_tile_push_queue_clear(SolTilePushQueue *queue);
gboolean sol_tile_push_queue_enqueue(SolTilePushQueue *queue, const char *payload);
char *sol_tile_push_queue_dequeue(SolTilePushQueue *queue);
size_t sol_tile_push_queue_length(const SolTilePushQueue *queue);

typedef struct SolTileReadTable SolTileReadTable;
SolTileReadTable *sol_tile_read_table_new(void);
void sol_tile_read_table_free(SolTileReadTable *t);
size_t sol_tile_read_table_length(const SolTileReadTable *t);
guint64 sol_tile_read_table_add(SolTileReadTable *t, gpointer reply, gpointer context);
gboolean sol_tile_read_table_take(SolTileReadTable *t, guint64 id, gpointer *reply, gpointer *context);
gboolean sol_tile_read_table_pop(SolTileReadTable *t, gpointer *reply, gpointer *context);

static int failures = 0;

static void expect(gboolean cond, const char *name) {
    if (!cond) {
        fprintf(stderr, "FAIL %s\n", name);
        failures++;
        return;
    }
    printf("ok %s\n", name);
}

static const char *const EXPECTED_CSP =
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

static const char *const EXPECTED_POLICY =
    "geolocation=(), camera=(), microphone=(), display-capture=(), "
    "clipboard-read=(), clipboard-write=(), web-share=(), payment=(), "
    "publickey-credentials-get=(), publickey-credentials-create=(), "
    "fullscreen=(), usb=(), serial=(), bluetooth=()";

/* SHA-256("hello") */
static const uint8_t HELLO_SHA[32] = {
    0x2c, 0xf2, 0x4d, 0xba, 0x5f, 0xb0, 0xa3, 0x0e, 0x26, 0xe8, 0x3b, 0x2a, 0xc5, 0xb9, 0xe2, 0x9e,
    0x1b, 0x16, 0x1e, 0x5c, 0x1f, 0xa7, 0x42, 0x5e, 0x73, 0x04, 0x33, 0x62, 0x93, 0x8b, 0x98, 0x24,
};

static void test_cid(void) {
    const uint8_t hello[] = "hello";
    uint8_t cid[36];
    sol_tile_cid_v1(0x55, hello, 5, cid);
    expect(cid[0] == 0x01 && cid[1] == 0x55 && cid[2] == 0x12 && cid[3] == 0x20, "cidv1 raw prefix");
    expect(memcmp(cid + 4, HELLO_SHA, 32) == 0, "cidv1 sha256 matches hello");
    sol_tile_cid_v1(0x71, hello, 5, cid);
    expect(cid[1] == 0x71 && memcmp(cid + 4, HELLO_SHA, 32) == 0, "cidv1 dag-cbor codec byte");
}

static SolTileAssetInput html_asset(const char *path, const uint8_t *bytes, size_t len, uint8_t cid[36]) {
    sol_tile_cid_v1(0x55, bytes, len, cid);
    SolTileAssetInput in;
    memset(&in, 0, sizeof in);
    in.path = path;
    in.mime = "text/html";
    in.cid_v1_raw = cid;
    in.bytes = bytes;
    in.len = len;
    return in;
}

static void test_package(void) {
    const uint8_t body[] = "<!doctype html><title>t</title>";
    uint8_t cid[36];
    uint8_t manifest[36];
    memset(manifest, 0x11, sizeof manifest);
    SolTileAssetInput in = html_asset("/", body, sizeof body - 1, cid);
    char *err = NULL;
    SolTilePackage *pkg = sol_tile_package_new(&in, 1, manifest, &err);
    expect(pkg != NULL && err == NULL, "package accepts matching cid");
    sol_tile_package_free(pkg);
    g_free(err);

    uint8_t tampered[36];
    memcpy(tampered, cid, 36);
    tampered[10] ^= 0x01;
    in.cid_v1_raw = tampered;
    err = NULL;
    pkg = sol_tile_package_new(&in, 1, manifest, &err);
    expect(pkg == NULL && err != NULL && strstr(err, "CID mismatch") != NULL, "tampered cid rejected");
    g_free(err);

    SolTileAssetInput pair[] = {
        html_asset("/", body, sizeof body - 1, cid),
        html_asset("/pin-store.js", body, sizeof body - 1, cid),
    };
    err = NULL;
    pkg = sol_tile_package_new(pair, 2, manifest, &err);
    expect(pkg != NULL && err == NULL, "ordinary pin-store.js asset accepted");
    sol_tile_package_free(pkg);
    g_free(err);

    const char *bad_paths[] = {
        "/../secret",
        "/assets/../../etc/passwd",
        "/.well-known/web-tiles/data.js",
        "/.well-known/web-tiles/pin-store.js",
        "/.well-known/web-tiles/solstone.js",
        "relative.html",
        "/a//b",
    };
    for (size_t i = 0; i < sizeof bad_paths / sizeof bad_paths[0]; i++) {
        uint8_t root_cid[36];
        SolTileAssetInput pair[2] = {
            html_asset("/", body, sizeof body - 1, root_cid),
            html_asset(bad_paths[i], body, sizeof body - 1, cid),
        };
        err = NULL;
        pkg = sol_tile_package_new(pair, 2, manifest, &err);
        expect(pkg == NULL && err != NULL && strstr(err, "invalid or reserved path") != NULL, bad_paths[i]);
        g_free(err);
    }
}

static void test_csp(void) {
    expect(sol_tile_validate_csp(NULL), "null csp allowed");
    expect(sol_tile_validate_csp("default-src 'self'"), "plain csp allowed");
    expect(!sol_tile_validate_csp("default-src 'none'; report-uri https://example.invalid/csp"),
           "report-uri rejected");
    expect(!sol_tile_validate_csp("script-src 'self'; Report-To endpoint"), "report-to rejected");
    char non_ascii[] = {'o', 'k', (char)0xC2, 0};
    expect(!sol_tile_validate_csp(non_ascii), "non-ascii csp rejected");

    char oversize[8194];
    memset(oversize, 'a', 8193);
    oversize[8193] = '\0';
    expect(!sol_tile_validate_csp(oversize), "csp over 8192 rejected");
    oversize[8192] = '\0';
    expect(sol_tile_validate_csp(oversize), "csp of 8192 allowed");

    expect(strcmp(sol_tile_host_csp(), EXPECTED_CSP) == 0, "host csp unchanged");
    expect(strcmp(sol_tile_host_permissions_policy(), EXPECTED_POLICY) == 0, "permissions policy unchanged");
    expect(strstr(sol_tile_host_csp(), "webrtc 'block'") != NULL, "csp blocks webrtc");
    expect(strstr(sol_tile_host_permissions_policy(), "clipboard-read=()") != NULL, "policy blocks clipboard read");
    expect(strstr(sol_tile_host_permissions_policy(), "clipboard-write=()") != NULL, "policy blocks clipboard write");
}

static void test_queue(void) {
    SolTilePushQueue *queue = sol_tile_push_queue_new();
    expect(queue != NULL && sol_tile_push_queue_length(queue) == 0, "queue starts empty");
    expect(!sol_tile_push_queue_enqueue(queue, NULL), "null payload rejected");
    expect(sol_tile_push_queue_dequeue(queue) == NULL, "dequeue empty is null");

    expect(sol_tile_push_queue_enqueue(queue, "{\"n\":1}"), "enqueue first");
    expect(sol_tile_push_queue_enqueue(queue, "{\"n\":2}"), "enqueue second");
    char *first = sol_tile_push_queue_dequeue(queue);
    char *second = sol_tile_push_queue_dequeue(queue);
    expect(first && second && strcmp(first, "{\"n\":1}") == 0 && strcmp(second, "{\"n\":2}") == 0,
           "queue is fifo");
    g_free(first);
    g_free(second);
    expect(sol_tile_push_queue_length(queue) == 0, "queue empty after drain");

    char *cap = g_malloc(65536 + 1);
    memset(cap, 'x', 65536);
    cap[65536] = '\0';
    expect(sol_tile_push_queue_enqueue(queue, cap), "64 KiB payload accepted");
    cap[65536] = 'y';
    char *over = g_malloc(65537 + 1);
    memset(over, 'y', 65537);
    over[65537] = '\0';
    expect(!sol_tile_push_queue_enqueue(queue, over), "payload over 64 KiB rejected");
    expect(sol_tile_push_queue_length(queue) == 1, "oversize did not enqueue");
    g_free(cap);
    g_free(over);
    sol_tile_push_queue_clear(queue);
    expect(sol_tile_push_queue_length(queue) == 0, "clear drops queued payload");

    for (int i = 0; i < 64; i++) {
        char item[16];
        snprintf(item, sizeof item, "{\"i\":%d}", i);
        if (!sol_tile_push_queue_enqueue(queue, item)) {
            expect(FALSE, "enqueue within bound");
            break;
        }
    }
    expect(sol_tile_push_queue_length(queue) == 64, "queue holds 64");
    expect(!sol_tile_push_queue_enqueue(queue, "{\"i\":64}"), "65th push rejected");
    expect(sol_tile_push_queue_length(queue) == 64, "rejected push leaves length");
    char *oldest = sol_tile_push_queue_dequeue(queue);
    expect(oldest && strcmp(oldest, "{\"i\":0}") == 0, "oldest leaves first at the cap");
    g_free(oldest);
    expect(sol_tile_push_queue_enqueue(queue, "{\"i\":64}"), "enqueue succeeds after one leaves");
    sol_tile_push_queue_free(queue);
}

static void test_read_table(void) {
    SolTileReadTable *t = sol_tile_read_table_new();
    int marks[17];
    expect(sol_tile_read_table_length(t) == 0, "read table starts empty");
    expect(sol_tile_read_table_add(t, NULL, NULL) == 0, "read without a reply refused");
    guint64 ids[16];
    gboolean all = TRUE;
    for (int i = 0; i < 16; i++) {
        ids[i] = sol_tile_read_table_add(t, &marks[i], NULL);
        all = all && ids[i] != 0;
    }
    expect(all && sol_tile_read_table_length(t) == 16, "read table parks 16");
    expect(sol_tile_read_table_add(t, &marks[16], NULL) == 0, "17th read is refused (busy)");
    gpointer reply = NULL;
    expect(sol_tile_read_table_take(t, ids[3], &reply, NULL) && reply == &marks[3], "take returns the parked reply");
    expect(!sol_tile_read_table_take(t, ids[3], &reply, NULL), "a read is answered once");
    expect(!sol_tile_read_table_take(t, 0, &reply, NULL), "id 0 is never a read");
    guint64 again = sol_tile_read_table_add(t, &marks[16], NULL);
    gboolean fresh = again != 0;
    for (int i = 0; i < 16; i++) fresh = fresh && again != ids[i];
    expect(fresh, "a freed slot gets a new id, never a reused one");
    size_t drained = 0;
    while (sol_tile_read_table_pop(t, &reply, NULL)) drained++;
    expect(drained == 16 && sol_tile_read_table_length(t) == 0, "pop drains every parked read (close)");
    expect(!sol_tile_read_table_take(t, again, &reply, NULL), "a read drained by close can't be answered");
    sol_tile_read_table_free(t);

    /* A second table (a reloaded host) never hands out an id the first did. */
    SolTileReadTable *t2 = sol_tile_read_table_new();
    guint64 later = sol_tile_read_table_add(t2, &marks[0], NULL);
    gboolean unseen = later != 0 && later != again;
    for (int i = 0; i < 16; i++) unseen = unseen && later != ids[i];
    expect(unseen, "ids never repeat across hosts in one process");
    sol_tile_read_table_free(t2);
}


/* A fake environment for the seal's file checks. */
static const char *fake_bus_addr = NULL;
static const char *fake_runtime = NULL;
static const char *fake_display = NULL;
static const char *fake_wayland = NULL;
static const char *fake_env(const char *name) {
    if (strcmp(name, "DBUS_SESSION_BUS_ADDRESS") == 0) return fake_bus_addr;
    if (strcmp(name, "XDG_RUNTIME_DIR") == 0) return fake_runtime;
    if (strcmp(name, "DISPLAY") == 0) return fake_display;
    if (strcmp(name, "WAYLAND_DISPLAY") == 0) return fake_wayland;
    return NULL;
}

static void put_file(const char *root, const char *path, const char *content) {
    g_autofree char *full = g_build_filename(root, path, NULL);
    g_autofree char *dir = g_path_get_dirname(full);
    g_mkdir_with_parents(dir, 0700);
    g_file_set_contents(full, content, -1, NULL);
}

/* A real listening-capable unix socket inode at <root><path>. */
static gboolean put_socket(const char *root, const char *path) {
    g_autofree char *full = g_build_filename(root, path, NULL);
    g_autofree char *dir = g_path_get_dirname(full);
    g_mkdir_with_parents(dir, 0700);
    struct sockaddr_un addr = {.sun_family = AF_UNIX};
    if (strlen(full) >= sizeof addr.sun_path) return FALSE;
    strcpy(addr.sun_path, full);
    int fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (fd < 0) return FALSE;
    gboolean ok = bind(fd, (struct sockaddr *)&addr, sizeof addr) == 0;
    close(fd);
    return ok;
}

static void drop_file(const char *root, const char *path) {
    g_autofree char *full = g_build_filename(root, path, NULL);
    g_unlink(full);
}

static void test_seal(void) {
    const char *only_lo[] = {"lo", NULL};
    const char *with_eth[] = {"lo", "eth0", NULL};
    const char *none[] = {NULL};
    expect(sol_tile_seal_ifaces_ok(only_lo), "seal: loopback alone passes");
    expect(!sol_tile_seal_ifaces_ok(with_eth), "seal: any other interface refuses");
    expect(!sol_tile_seal_ifaces_ok(none), "seal: no interfaces at all refuses");
    expect(sol_tile_seal_init_ok(1, 1, 0, TRUE, TRUE), "seal: isolated init passes");
    expect(!sol_tile_seal_init_ok(2, 1, 0, TRUE, TRUE), "seal: extra process refuses");
    expect(!sol_tile_seal_init_ok(0, 1, 0, TRUE, TRUE), "seal: absent proc refuses");
    expect(!sol_tile_seal_init_ok(1, 2, 0, TRUE, TRUE), "seal: non-init refuses");
    expect(!sol_tile_seal_init_ok(1, 1, 1, TRUE, TRUE), "seal: visible parent refuses");
    expect(!sol_tile_seal_init_ok(1, 1, 0, FALSE, TRUE), "seal: mismatched proc refuses");
    expect(!sol_tile_seal_init_ok(1, 1, 0, TRUE, FALSE), "seal: retained privilege refuses");
    expect(sol_tile_seal_pids_ok(3, "bwrap\n"), "seal: a few pids under bwrap (own namespace) pass");
    expect(sol_tile_seal_pids_ok(SOL_TILE_MAX_PIDS, "bwrap\n"), "seal: the pid bound passes");
    expect(!sol_tile_seal_pids_ok(SOL_TILE_MAX_PIDS + 1, "bwrap\n"), "seal: too many pids refuses");
    expect(!sol_tile_seal_pids_ok(3, "systemd\n"), "seal: a small host's own pid 1 refuses");
    expect(!sol_tile_seal_pids_ok(3, NULL), "seal: an unreadable pid 1 refuses");
    expect(!sol_tile_seal_pids_ok(0, "bwrap\n"), "seal: an unreadable /proc refuses");
    expect(sol_tile_seal_nsswitch_ok(SOL_TILE_NSSWITCH, strlen(SOL_TILE_NSSWITCH)), "seal: sealed nsswitch passes");
    const char *mdns = "hosts: files mdns4_minimal [NOTFOUND=return] dns\n";
    expect(!sol_tile_seal_nsswitch_ok(mdns, strlen(mdns)), "seal: an mdns nsswitch refuses");
    expect(!sol_tile_seal_nsswitch_ok("hosts: files dns", 15), "seal: a near-miss nsswitch refuses");

    g_autofree char *root = g_dir_make_tmp("seal-XXXXXX", NULL);
    expect(root != NULL, "seal: temp root");
    if (!root) return;
    g_autofree char *user = g_strdup_printf("/run/user/%u", (unsigned)getuid());
    g_autofree char *user_bus = g_build_filename(user, "bus", NULL);
    g_autofree char *user_private = g_build_filename(user, "systemd/private", NULL);
    g_autofree char *wayland = g_build_filename(user, "wayland-0", NULL);
    fake_runtime = user;
    fake_bus_addr = NULL;
    fake_display = ":0";
    fake_wayland = "wayland-0";

    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "resolver") == 0, "seal: missing nsswitch refuses");
    put_file(root, "/etc/nsswitch.conf", SOL_TILE_NSSWITCH);
    expect(sol_tile_seal_check_files(root, fake_env) == NULL, "seal: positive control passes");

    expect(put_socket(root, "/tmp/.X11-unix/X0") && put_socket(root, wayland), "seal: display socket fixtures");
    expect(sol_tile_seal_check_files(root, fake_env) == NULL, "seal: the display's own sockets are allowed");
    fake_display = ":1";
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0, "seal: another display's X socket refuses");
    fake_display = ":0";

    const char *strays[] = {"/run/dbus/system_bus_socket", "/run/avahi-daemon/socket", "/run/cups/cups.sock",
                            "/run/systemd/resolve/io.systemd.Resolve", "/run/docker.sock",
                            "/tmp/.ICE-unix/1234", NULL};
    for (gsize i = 0; strays[i]; i++) {
        gboolean made = put_socket(root, strays[i]);
        g_autofree char *name = g_strdup_printf("seal: stray socket %s refuses", strays[i]);
        expect(made && g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0, name);
        drop_file(root, strays[i]);
    }
    expect(put_socket(root, user_bus), "seal: session bus fixture");
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0, "seal: session bus socket refuses");
    fake_runtime = NULL;
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0,
           "seal: session bus socket refuses with XDG_RUNTIME_DIR unset");
    fake_runtime = user;
    drop_file(root, user_bus);
    expect(put_socket(root, user_private), "seal: systemd --user fixture");
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0, "seal: systemd --user socket refuses");
    drop_file(root, user_private);

    g_autofree char *outside = g_build_filename(root, "elsewhere.sock", NULL);
    expect(put_socket(root, "/elsewhere.sock"), "seal: symlink target fixture");
    g_autofree char *link = g_build_filename(root, "/run/link.sock", NULL);
    expect(symlink(outside, link) == 0, "seal: symlink fixture");
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0, "seal: a symlink to a socket refuses");
    g_unlink(link);

    g_autofree char *deep = g_build_filename(root, "/run/a/b/c/d/e/f/g/h", NULL);
    g_mkdir_with_parents(deep, 0700);
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "socket") == 0, "seal: a tree deeper than the walk refuses");
    g_autofree char *deep_top = g_build_filename(root, "/run/a", NULL);
    g_autofree char *rm_deep = g_strdup_printf("rm -rf '%s'", deep_top);
    (void)!system(rm_deep);

    fake_bus_addr = "unix:path=/run/user/1000/bus";
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "session_bus") == 0, "seal: session bus address refuses");
    fake_bus_addr = NULL;
    put_file(root, "/etc/nsswitch.conf", mdns);
    expect(g_strcmp0(sol_tile_seal_check_files(root, fake_env), "resolver") == 0, "seal: mdns nsswitch file refuses");
    put_file(root, "/etc/nsswitch.conf", SOL_TILE_NSSWITCH);
    expect(sol_tile_seal_check_files(root, fake_env) == NULL, "seal: positive control passes again");

    /* This test binary runs outside the seal: the whole check must refuse. */
    expect(sol_tile_seal_check() != NULL, "seal: an unsealed process refuses");

    g_autofree char *cmd = g_strdup_printf("rm -rf '%s'", root);
    (void)!system(cmd);
}

static void test_route_dispatch(void) {
    const uint8_t body[] = "<!doctype html><title>t</title>";
    uint8_t cid[36];
    uint8_t manifest[36];
    memset(manifest, 0x22, sizeof manifest);
    SolTileAssetInput in = html_asset("/", body, sizeof body - 1, cid);
    char *err = NULL;
    SolTilePackage *pkg = sol_tile_package_new(&in, 1, manifest, &err);
    expect(pkg != NULL && err == NULL, "route: package fixture");
    g_free(err);
    if (!pkg) return;

    const char *root = "tile://11111111-2222-4333-8444-555555555555/";
    const char *marker_uri = "tile://11111111-2222-4333-8444-555555555555/.well-known/web-tiles/solstone.js";
    const char *expected_src =
        "export const proto = 'solstone.journal.tile'\n"
        "export const v = 1\n";
    const char *out_body = NULL;
    const char *out_mime = NULL;

    expect(
        sol_tile_resolve_route(TRUE, "GET", marker_uri, root, pkg, &out_body, &out_mime) == SOL_TILE_ROUTE_SOLSTONE_JS &&
            out_body != NULL && strcmp(out_body, expected_src) == 0 &&
            out_mime != NULL && strcmp(out_mime, "text/javascript; charset=utf-8") == 0,
        "route: solstone.js served with exact body and mime");
    expect(
        sol_tile_resolve_route(TRUE, "GET", marker_uri, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_SOLSTONE_JS,
        "route: solstone.js tolerates NULL out-params");
    expect(
        sol_tile_resolve_route(
            TRUE,
            "GET",
            "tile://11111111-2222-4333-8444-555555555555/.well-known/web-tiles/solstone.js#frag",
            root,
            pkg,
            &out_body,
            &out_mime) == SOL_TILE_ROUTE_SOLSTONE_JS,
        "route: solstone.js ignores fragment");
    expect(
        sol_tile_resolve_route(
            TRUE,
            "GET",
            "tile://11111111-2222-4333-8444-555555555555/.well-known/web-tiles/data.js",
            root,
            pkg,
            NULL,
            NULL) == SOL_TILE_ROUTE_DATA_JS,
        "route: data.js resolves");
    g_autofree char *pin = g_strconcat(root, ".well-known/web-tiles/pin-store.js", NULL);
    g_autofree char *fragment = g_strconcat(pin, "#part", NULL);
    g_autofree char *query = g_strconcat(pin, "?x=1", NULL);
    expect(sol_tile_resolve_route(TRUE, "GET", pin, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_NOT_FOUND,
           "route: pin-store.js returns 404");
    expect(sol_tile_resolve_route(TRUE, "GET", fragment, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_NOT_FOUND,
           "route: pin-store.js ignores fragment");
    expect(sol_tile_resolve_route(FALSE, "GET", pin, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_DENIED,
           "route: closed pin-store.js denied");
    expect(sol_tile_resolve_route(TRUE, "GET", query, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_DENIED,
           "route: pin-store.js with query denied");
    expect(sol_tile_resolve_route(TRUE, "POST", pin, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_DENIED,
           "route: pin-store.js POST denied");
    expect(sol_tile_resolve_route(TRUE, "GET", pin, "tile://other-origin/", pkg, NULL, NULL) == SOL_TILE_ROUTE_DENIED,
           "route: wrong-origin pin-store.js denied");
    expect(
        sol_tile_resolve_route(TRUE, "GET", root, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_ASSET,
        "route: root package asset resolves");
    expect(
        sol_tile_resolve_route(
            TRUE,
            "GET",
            "tile://11111111-2222-4333-8444-555555555555/.well-known/web-tiles/unknown.js",
            root,
            pkg,
            NULL,
            NULL) == SOL_TILE_ROUTE_NOT_FOUND,
        "route: unknown well-known returns 404");

    /* Closed/deauthorized, query string, non-GET, or wrong origin return DENIED, never 404. */
    expect(
        sol_tile_resolve_route(FALSE, "GET", marker_uri, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_DENIED,
        "route: not-live solstone.js denied (never 404)");
    expect(
        sol_tile_resolve_route(
            TRUE,
            "GET",
            "tile://11111111-2222-4333-8444-555555555555/.well-known/web-tiles/solstone.js?x=1",
            root,
            pkg,
            NULL,
            NULL) == SOL_TILE_ROUTE_DENIED,
        "route: query solstone.js denied");
    expect(
        sol_tile_resolve_route(TRUE, "POST", marker_uri, root, pkg, NULL, NULL) == SOL_TILE_ROUTE_DENIED,
        "route: non-GET solstone.js denied");
    expect(
        sol_tile_resolve_route(
            TRUE,
            "GET",
            "tile://other-origin/.well-known/web-tiles/solstone.js",
            root,
            pkg,
            NULL,
            NULL) == SOL_TILE_ROUTE_DENIED,
        "route: wrong-origin solstone.js denied");
    expect(
        sol_tile_resolve_route(
            TRUE,
            "GET",
            "tile://11111111-2222-4333-8444-555555555555.evil/.well-known/web-tiles/solstone.js",
            "tile://11111111-2222-4333-8444-555555555555",
            pkg,
            NULL,
            NULL) == SOL_TILE_ROUTE_DENIED,
        "route: root_url missing trailing slash denied");

    sol_tile_package_free(pkg);
}

static void test_glow_notice_format(void) {
    g_autofree char *joined = glow_format_notice("microphone disconnected \xC2\xB7 switched to typing");
    expect(strcmp(joined,
                  "microphone\xC2\xA0" "disconnected\xC2\xA0\xC2\xB7 switched\xC2\xA0to\xC2\xA0typing") == 0,
           "glow notice keeps middot halves intact and breaks only after middot");

    g_autofree char *utf8 = glow_format_notice("caf\xC3\xA9 \xC2\xB7 \xE2\x80\x94 r\xC3\xA9sum\xC3\xA9");
    expect(strcmp(utf8, "caf\xC3\xA9\xC2\xA0\xC2\xB7 \xE2\x80\x94\xC2\xA0r\xC3\xA9sum\xC3\xA9") == 0,
           "glow notice preserves multibyte utf-8 around middot");

    g_autofree char *plain = glow_format_notice("microphone access is off");
    expect(strcmp(plain, "microphone access is off") == 0,
           "glow notice without middot passes through unchanged");

    g_autofree char *empty = glow_format_notice("");
    g_autofree char *null_in = glow_format_notice(NULL);
    expect(strcmp(empty, "") == 0 && strcmp(null_in, "") == 0,
           "glow notice handles empty and null");

    g_autofree char *trailing = glow_format_notice("a \xC2\xB7  b \xC2\xB7");
    expect(strcmp(trailing, "a\xC2\xA0\xC2\xB7 \xC2\xA0" "b\xC2\xA0\xC2\xB7") == 0,
           "glow notice handles consecutive spaces and trailing middot without overread");

    g_autofree char *only_sep = glow_format_notice(" \xC2\xB7 ");
    expect(strcmp(only_sep, "\xC2\xA0\xC2\xB7 ") == 0,
           "glow notice handles leading space before middot");
}

static void test_send_signature(void) {
    gboolean (*send_json)(SolTileHost *, const char *) = sol_tile_host_send_json;
    expect(send_json != NULL, "send_json symbol present");
}

int main(void) {
    test_cid();
    test_package();
    test_csp();
    test_queue();
    test_read_table();
    test_seal();
    test_route_dispatch();
    test_glow_notice_format();
    test_send_signature();
    gboolean (*complete)(SolTileHost *, guint64, const char *, const char *) = sol_tile_host_complete_read;
    expect(complete != NULL, "complete_read symbol present");
    if (failures) {
        fprintf(stderr, "%d failed\n", failures);
        return 1;
    }
    printf("all passed\n");
    return 0;
}
