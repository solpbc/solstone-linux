// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// The tile helper's own check that it runs inside the seal. It runs before GTK
// starts and before any WebView exists; any miss refuses the tile.

#ifndef SOLSTONE_TILE_SEAL_H
#define SOLSTONE_TILE_SEAL_H

#include <glib.h>

#define SOL_TILE_NSSWITCH "hosts: files dns\n"
#define SOL_TILE_PRIMARY_MARKER "sol-block-primary-1"

/* TRUE when the only network interface is loopback. `names` is NULL-terminated. */
gboolean sol_tile_seal_ifaces_ok(const char *const *names);

/* TRUE when /proc shows this many processes or fewer: the seal's own pid
 * namespace. A desktop's shared namespace always has more. */
#define SOL_TILE_MAX_PIDS 32
gboolean sol_tile_seal_pids_ok(guint count, const char *init_comm);

/* A system service can run the tile itself as the only process in a
 * private pid namespace. All identity checks must precede GTK startup. */
gboolean sol_tile_seal_init_ok(guint count, int pid, int parent, gboolean same_proc,
                               gboolean unprivileged);

/* TRUE when the bound nsswitch.conf is exactly the sealed one. */
gboolean sol_tile_seal_nsswitch_ok(const char *content, gsize len);

/* Checks a root (normally "/") and an environment lookup against the seal's
 * file and environment rules, without the interface or preload checks: the
 * sealed nsswitch.conf, no session bus address, and no socket (or symlink to
 * one) anywhere under <root>/run or <root>/tmp except the display's own.
 * Returns NULL when they hold, else a reason token. Exposed for tests. */
const char *sol_tile_seal_check_files(const char *root, const char *(*getenv_fn)(const char *));

/* Checks this process. Returns NULL when sealed, else a short reason token. */
const char *sol_tile_seal_check(void);

#endif
