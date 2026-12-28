// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

#define _GNU_SOURCE
#include "tile_seal.h"

#include <dlfcn.h>
#include <errno.h>
#include <linux/capability.h>
#include <linux/magic.h>
#include <sys/prctl.h>
#include <sys/syscall.h>
#include <sys/vfs.h>
#include <net/if.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

gboolean sol_tile_seal_ifaces_ok(const char *const *names) {
    if (!names || !names[0]) return FALSE;
    for (gsize i = 0; names[i]; i++) {
        if (strcmp(names[i], "lo") != 0) return FALSE;
    }
    return TRUE;
}

gboolean sol_tile_seal_nsswitch_ok(const char *content, gsize len) {
    return content && len == strlen(SOL_TILE_NSSWITCH) &&
           memcmp(content, SOL_TILE_NSSWITCH, len) == 0;
}

gboolean sol_tile_seal_pids_ok(guint count, const char *init_comm) {
    /* Only in its own pid namespace is bwrap pid 1; a host or container
       with few processes alone doesn't pass. */
    return count > 0 && count <= SOL_TILE_MAX_PIDS && init_comm &&
           strcmp(init_comm, "bwrap\n") == 0;
}

gboolean sol_tile_seal_init_ok(guint count, int pid, int parent, gboolean same_proc,
                               gboolean unprivileged) {
    return count == 1 && pid == 1 && parent == 0 && same_proc && unprivileged;
}

static gboolean no_authority(void) {
    uid_t user, effective, saved;
    gid_t group, egid, sgid;
    if (getresuid(&user, &effective, &saved) || user == 0 || effective != user || saved != user ||
        getresgid(&group, &egid, &sgid) || group == 0 || egid != group || sgid != group ||
        getgroups(0, NULL) != 0 || prctl(PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) != 1) return FALSE;

    struct __user_cap_header_struct header = { .version = _LINUX_CAPABILITY_VERSION_3 };
    struct __user_cap_data_struct caps[_LINUX_CAPABILITY_U32S_3] = {0};
    if (syscall(SYS_capget, &header, caps) != 0) return FALSE;
    /* Ambient capabilities are a subset of permitted and inheritable. */
    for (size_t i = 0; i < G_N_ELEMENTS(caps); i++) {
        if (caps[i].effective || caps[i].permitted || caps[i].inheritable) return FALSE;
    }
    for (int i = 0; i < 128; i++) {
        int bit = prctl(PR_CAPBSET_READ, i, 0, 0, 0);
        if (bit < 0) return i > CAP_LAST_CAP && errno == EINVAL;
        if (bit != 0) return FALSE;
    }
    return FALSE;
}

static gboolean private_init(guint count) {
    struct statfs fs;
    struct stat self, init;
    gboolean same_proc = statfs("/proc", &fs) == 0 && fs.f_type == PROC_SUPER_MAGIC &&
        stat("/proc/self", &self) == 0 && stat("/proc/1", &init) == 0 &&
        self.st_dev == init.st_dev && self.st_ino == init.st_ino;
    return sol_tile_seal_init_ok(count, getpid(), getppid(), same_proc, no_authority());
}

static guint proc_count(void) {
    GDir *dir = g_dir_open("/proc", 0, NULL);
    if (!dir) return 0;
    guint count = 0;
    const char *name;
    while ((name = g_dir_read_name(dir)) != NULL) {
        if (g_ascii_isdigit(name[0])) count++;
    }
    g_dir_close(dir);
    return count;
}

static gboolean ifaces_sealed(void) {
    struct if_nameindex *list = if_nameindex();
    if (!list) return FALSE;
    GPtrArray *names = g_ptr_array_new();
    for (struct if_nameindex *it = list; it->if_index != 0 || it->if_name != NULL; it++) {
        if (!it->if_name) break;
        g_ptr_array_add(names, it->if_name);
    }
    g_ptr_array_add(names, NULL);
    gboolean ok = sol_tile_seal_ifaces_ok((const char *const *)names->pdata);
    g_ptr_array_free(names, TRUE);
    if_freenameindex(list);
    return ok;
}

#define SEAL_WALK_DEPTH 6

/* The display sockets the seal binds back in, as paths inside the seal. */
static GPtrArray *display_sockets(const char *(*getenv_fn)(const char *)) {
    GPtrArray *allowed = g_ptr_array_new_with_free_func(g_free);
    const char *wayland = getenv_fn("WAYLAND_DISPLAY");
    const char *runtime = getenv_fn("XDG_RUNTIME_DIR");
    if (wayland && wayland[0] == '/') {
        g_ptr_array_add(allowed, g_strdup(wayland));
    } else if (wayland && *wayland && !strchr(wayland, '/') && runtime && runtime[0] == '/') {
        g_ptr_array_add(allowed, g_build_filename(runtime, wayland, NULL));
    }
    const char *display = getenv_fn("DISPLAY");
    if (display && display[0] == ':' && g_ascii_isdigit(display[1])) {
        guint64 n = g_ascii_strtoull(display + 1, NULL, 10);
        if (n < 100) g_ptr_array_add(allowed, g_strdup_printf("/tmp/.X11-unix/X%" G_GUINT64_FORMAT, n));
    }
    return allowed;
}

static gboolean allowed_socket(const char *inside, GPtrArray *allowed) {
    for (guint i = 0; i < allowed->len; i++) {
        if (strcmp(inside, allowed->pdata[i]) == 0) return TRUE;
    }
    return FALSE;
}

/* TRUE when no entry under `dir` (depth-limited) is a socket or a symlink
 * resolving to one, except the allowed display sockets. `inside` is the path
 * as seen inside the seal. */
static gboolean no_stray_sockets(const char *root, const char *inside, GPtrArray *allowed, int depth) {
    g_autofree char *full = g_build_filename(root, inside, NULL);
    GDir *dir = g_dir_open(full, 0, NULL);
    if (!dir) return TRUE; /* absent or unreadable: nothing to connect to here */
    gboolean ok = TRUE;
    const char *name;
    while (ok && (name = g_dir_read_name(dir)) != NULL) {
        g_autofree char *child_inside = g_build_filename(inside, name, NULL);
        g_autofree char *child = g_build_filename(root, child_inside, NULL);
        struct stat st;
        if (lstat(child, &st) != 0) continue;
        if (S_ISLNK(st.st_mode)) {
            struct stat target;
            if (stat(child, &target) == 0 && S_ISSOCK(target.st_mode)) ok = FALSE;
            continue;
        }
        if (S_ISSOCK(st.st_mode)) {
            if (!allowed_socket(child_inside, allowed)) ok = FALSE;
            continue;
        }
        if (S_ISDIR(st.st_mode)) {
            if (depth <= 0) ok = FALSE; /* deeper than we look: refuse, don't guess */
            else ok = no_stray_sockets(root, child_inside, allowed, depth - 1);
        }
    }
    g_dir_close(dir);
    return ok;
}

const char *sol_tile_seal_check_files(const char *root, const char *(*getenv_fn)(const char *)) {
    g_autofree char *nsswitch = g_build_filename(root, "/etc/nsswitch.conf", NULL);
    g_autofree char *nss = NULL;
    gsize len = 0;
    if (!g_file_get_contents(nsswitch, &nss, &len, NULL) || !sol_tile_seal_nsswitch_ok(nss, len))
        return "resolver";
    if (getenv_fn("DBUS_SESSION_BUS_ADDRESS")) return "session_bus";
    GPtrArray *allowed = display_sockets(getenv_fn);
    gboolean clean = no_stray_sockets(root, "/run", allowed, SEAL_WALK_DEPTH) &&
                     no_stray_sockets(root, "/tmp", allowed, SEAL_WALK_DEPTH);
    g_ptr_array_free(allowed, TRUE);
    return clean ? NULL : "socket";
}

const char *sol_tile_seal_check(void) {
    if (!ifaces_sealed()) return "network";
    g_autofree char *init_comm = NULL;
    if (!g_file_get_contents("/proc/1/comm", &init_comm, NULL, NULL)) init_comm = NULL;
    guint count = proc_count();
    if (!sol_tile_seal_pids_ok(count, init_comm) && !private_init(count)) return "pid_namespace";
    const char *marker = dlsym(RTLD_DEFAULT, "sol_block_primary_marker");
    if (!marker || strcmp(marker, SOL_TILE_PRIMARY_MARKER) != 0) return "primary_guard";
    return sol_tile_seal_check_files("/", g_getenv);
}
