// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Reusable locked-down DASL Web Tile host widget for solstone-linux
// (GTK4 + bundled WebKitGTK 2.54.3).

#ifndef SOLSTONE_TILE_HOST_H
#define SOLSTONE_TILE_HOST_H

#include "webkit6_abi.h"
#include <stddef.h>
#include <stdint.h>

typedef struct {
    const char *path;
    const char *mime;
    const uint8_t *cid_v1_raw;   /* 36 bytes: 0x01 0x55 0x12 0x20 + SHA-256 */
    const uint8_t *bytes;
    size_t len;
    const char *extra_csp;       /* optional; may only tighten, no report-uri/report-to */
} SolTileAssetInput;

typedef struct SolTilePackage SolTilePackage;
typedef struct SolTileHost SolTileHost;

/* Returns TRUE while this pin's native grant remains valid. */
typedef gboolean (*SolTileAuthFn)(gpointer user_data);

/* Receives a validated JSON tp-data payload (<= 64 KiB) from the tile. The
 * host has parked the tile's reply under `read_id`; answer later, on the GTK
 * main context, with sol_tile_host_complete_read(). Never answer inside the
 * callback's caller frame by blocking: the GTK main loop must keep running. */
typedef void (*SolTileReadFn)(SolTileHost *host, guint64 read_id, const char *request_json, gpointer user_data);

/* Per-pin host preference store callbacks (strings bounded by host). */
typedef char *(*SolTilePrefGetFn)(const char *key, gpointer user_data);
typedef gboolean (*SolTilePrefPutFn)(const char *key, const char *value, gpointer user_data);

/* Optional callback fired once the tile calls tp-data listen(). */
typedef void (*SolTileReadyFn)(SolTileHost *host, gpointer user_data);

/* Compute 36-byte binary CIDv1 (codec 0x55 raw or 0x71 DAG-CBOR/DRISL, sha2-256). */
void sol_tile_cid_v1(uint8_t codec, const uint8_t *bytes, size_t len, uint8_t out_cid[36]);

/* Validates additional CSP string (ASCII, <= 8192 bytes, rejects report-uri/report-to). */
gboolean sol_tile_validate_csp(const char *csp);

/* Eagerly verifies every asset's path, MIME, optional CSP, size bounds and raw CIDv1.
 * Returns NULL and sets err_out (g_free) on any validation or digest failure. */
SolTilePackage *sol_tile_package_new(
    const SolTileAssetInput *inputs,
    size_t count,
    const uint8_t manifest_cid[36],
    char **err_out);

void sol_tile_package_free(SolTilePackage *pkg);

/* Creates a single-opening locked GTK4 WebKitWebView widget for `pkg`.
 * `fixed_origin_id_for_test` must be NULL in production (generates random UUID).
 * Call `sol_tile_host_close()` on dismissal, journal lock, owner switch, or grant change. */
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
    char **err_out);

GtkWidget *sol_tile_host_widget(SolTileHost *host);
WebKitWebView *sol_tile_host_web_view(SolTileHost *host);
const char *sol_tile_host_root_url(SolTileHost *host);

/* Answers a parked read. `json_payload` (<= 64 KiB) is the tile's reply; NULL
 * rejects it with `error_code` ("denied" when NULL). Returns FALSE when the read
 * is unknown, already answered, or the host closed (close answers "closed"). */
gboolean sol_tile_host_complete_read(SolTileHost *host, guint64 read_id,
                                     const char *json_payload, const char *error_code);

/* Pushes an unsolicited JSON object/value to a ready tile via tp-data. */
gboolean sol_tile_host_send_json(SolTileHost *host, const char *json_payload);

/* Telemetry counters for qualification receipts. */
guint sol_tile_host_canceled_navs(SolTileHost *host);
guint sol_tile_host_canceled_downloads(SolTileHost *host);
guint sol_tile_host_denied_popups(SolTileHost *host);
guint sol_tile_host_denied_prints(SolTileHost *host);
guint sol_tile_host_denied_notifications(SolTileHost *host);

/* Synchronously retires the tile, hides the widget, detaches handlers, clears rules. */
void sol_tile_host_close(SolTileHost *host);
void sol_tile_host_free(SolTileHost *host);

/* Exposed for header-audit and route-dispatch checks. */
const char *sol_tile_host_csp(void);
const char *sol_tile_host_permissions_policy(void);

typedef enum {
    SOL_TILE_ROUTE_DENIED = 0,
    SOL_TILE_ROUTE_DATA_JS,
    SOL_TILE_ROUTE_SOLSTONE_JS,
    SOL_TILE_ROUTE_PIN_STORE_JS,
    SOL_TILE_ROUTE_ASSET,
    SOL_TILE_ROUTE_NOT_FOUND,
} SolTileRouteKind;

SolTileRouteKind sol_tile_resolve_route(
    gboolean live,
    const char *method,
    const char *uri,
    const char *root_url,
    gboolean has_pin_store,
    const SolTilePackage *pkg,
    const char **static_body_out,
    const char **static_mime_out);

#endif
