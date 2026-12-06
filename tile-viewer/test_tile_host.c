// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Pure unit tests for tile package checks and the pending-pull queue.
// No WebView is created.

#include "solstone_tile_host.h"

#include <stdio.h>
#include <string.h>

typedef struct SolTilePushQueue SolTilePushQueue;
SolTilePushQueue *sol_tile_push_queue_new(void);
void sol_tile_push_queue_free(SolTilePushQueue *queue);
void sol_tile_push_queue_clear(SolTilePushQueue *queue);
gboolean sol_tile_push_queue_enqueue(SolTilePushQueue *queue, const char *payload);
char *sol_tile_push_queue_dequeue(SolTilePushQueue *queue);
size_t sol_tile_push_queue_length(const SolTilePushQueue *queue);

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

    const char *bad_paths[] = {
        "/../secret",
        "/assets/../../etc/passwd",
        "/.well-known/web-tiles/data.js",
        "relative.html",
        "/a//b",
    };
    for (size_t i = 0; i < sizeof bad_paths / sizeof bad_paths[0]; i++) {
        in = html_asset(bad_paths[i], body, sizeof body - 1, cid);
        err = NULL;
        pkg = sol_tile_package_new(&in, 1, manifest, &err);
        expect(pkg == NULL && err != NULL, bad_paths[i]);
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

static void test_send_signature(void) {
    gboolean (*send_json)(SolTileHost *, const char *) = sol_tile_host_send_json;
    expect(send_json != NULL, "send_json symbol present");
}

int main(void) {
    test_cid();
    test_package();
    test_csp();
    test_queue();
    test_send_signature();
    if (failures) {
        fprintf(stderr, "%d failed\n", failures);
        return 1;
    }
    printf("all passed\n");
    return 0;
}
