// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#pragma once

#include <glib.h>
#include <string.h>

/* Keep middot-joined status phrases together when a constrained window wraps,
 * leaving a single break opportunity immediately after " · ". Strings without
 * " · " pass through unchanged so other locales never lose wrap points. */
static inline char *glow_format_notice(const char *raw) {
    if (!raw || !*raw) return g_strdup("");
    if (!strstr(raw, " \xC2\xB7 ")) return g_strdup(raw);
    GString *out = g_string_sized_new(strlen(raw) + 16);
    for (const unsigned char *p = (const unsigned char *)raw; *p; ++p) {
        if (*p == ' ') {
            gboolean after_middot = p >= (const unsigned char *)raw + 2 &&
                                    p[-2] == 0xC2 && p[-1] == 0xB7;
            if (after_middot) g_string_append_c(out, ' ');
            else g_string_append(out, "\xC2\xA0");
        } else {
            g_string_append_c(out, (char)*p);
        }
    }
    return g_string_free(out, FALSE);
}
