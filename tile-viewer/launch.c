// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc
//
// Starts the tile window inside its seal. Only the app's inherited stdio is
// accepted; nothing about a tile enters argv.
//
//   (no arguments)     run the tile window, sealed
//   --check            exit 0 only if a sealed tile window can start here. Prints
//                      "missing NAME" for each library or helper this computer
//                      lacks, or "blocked" where no sandbox can start
//   --verify-runtime   check the installed files against the build's digests
//
// The seal: no network but loopback, no name service but files and DNS (which
// then has nowhere to go), its own pid namespace, nothing under /run, a minimal
// /dev, a read-only root, and a private /tmp and $HOME, keeping only the display
// socket. The PRIMARY guard is always preloaded. Before it starts GTK, the tile
// window checks what it can see from inside: only loopback, its own pid
// namespace, the fixed name service, no bus, no socket under /run or /tmp but
// the display's, and the guard. The rest is this program's bwrap argv.
//
// This is a compiled program, not a script, because a distribution's AppArmor
// profile may grant it the user namespace the seal needs. The kernel attaches
// that profile to the file it maps, so nothing can swap the code afterwards
// (a script is reopened by path). The dynamic loader still reads LD_* before
// main, but the profile maps only the system's own shared libraries. main then
// clears the environment, closes inherited files and resets signals before
// anything else, and nothing the caller sets names a path the seal mounts:
// the files come from /proc/self/exe and the home directory from passwd.
//
// Exit status: 0 ok, 1 the installed files don't match, 2 bad arguments,
// 3 no seal here, 4 the desktop session isn't one the seal can keep.

#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <pwd.h>
#include <signal.h>
#include <sys/personality.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/utsname.h>
#include <sys/wait.h>
#include <unistd.h>

#include "launch_binding.h"

#define FIXED "/opt/solstone-webkit"
#define SELF_SUFFIX "/bin/solstone-linux-tile"
#define MAX_ARGS 96
#define MAX_OUTPUT (32 * 1024 * 1024)
#define SEAL_HOME "/tmp/home"
#define SEAL_XAUTH "/tmp/.Xauthority"

static char *const no_env[] = {NULL};
static char *const trace_env[] = {"LD_TRACE_LOADED_OBJECTS=1", NULL};

// The only variables read, saved before the environment is cleared.
enum { V_RUNTIME, V_STATE, V_DISPLAY, V_WAYLAND, V_XAUTH, V_COUNT };
static const char *const read_vars[V_COUNT] = {
    "XDG_RUNTIME_DIR", "XDG_STATE_HOME", "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY",
};
// Passed into the seal as they are.
static const char *const pass_vars[] = {
    "LANG", "LC_ALL", "LC_MESSAGES", "LC_CTYPE", "XDG_SESSION_TYPE", "XDG_CURRENT_DESKTOP", "GTK_THEME",
};
#define PASS_COUNT (sizeof pass_vars / sizeof pass_vars[0])
static char *var[V_COUNT];
static char *pass[PASS_COUNT];

// A locale or theme name: never a path.
static int plain_value(const char *s) {
    size_t n = strlen(s);
    if (n == 0 || n > 64 || strstr(s, "..")) return 0;
    for (size_t i = 0; i < n; i++) {
        char c = s[i];
        if (!((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') ||
              c == '_' || c == '.' || c == '@' || c == ':' || c == '-'))
            return 0;
    }
    return 1;
}

// Before anything else: stdio open, every other inherited file closed, signals
// at their defaults, and no inherited personality flags.
static void start_clean(void) {
    for (int fd = 0; fd <= 2; fd++) {
        if (fcntl(fd, F_GETFD) < 0) {
            int null = open("/dev/null", O_RDWR);
            if (null != fd) exit(1);
        }
    }
    if (close_range(3, ~0U, 0) != 0) {
        for (int fd = 3; fd < 4096; fd++) close(fd);
    }
    sigset_t none;
    sigemptyset(&none);
    sigprocmask(SIG_SETMASK, &none, NULL);
    for (int sig = 1; sig < NSIG; sig++) signal(sig, SIG_DFL);
    // A tool that exits early must not take the launcher with it.
    signal(SIGPIPE, SIG_IGN);
    personality(PER_LINUX);
}

static char *dup_or_null(const char *s) {
    if (!s || !*s) return NULL;
    char *d = strdup(s);
    if (!d) exit(1);
    return d;
}

static char *join(const char *a, const char *b) {
    size_t la = strlen(a), lb = strlen(b);
    char *s = malloc(la + lb + 1);
    if (!s) exit(1);
    memcpy(s, a, la);
    memcpy(s + la, b, lb + 1);
    return s;
}

static int is_digits(const char *s, size_t min, size_t max) {
    size_t n = strlen(s);
    if (n < min || n > max) return 0;
    for (size_t i = 0; i < n; i++)
        if (s[i] < '0' || s[i] > '9') return 0;
    return 1;
}

// Share the journal launcher's lock and floor, even for an account that
// only opens tiles. Check mode may inspect state but never creates it.
static int admit_generation(const char *state, long generation, int record) {
    if (state[0] != '/') return 0;
    char *dir = join(state, "/solstone-linux/journal-window");
    int lock = -1;
    if (record) {
        for (char *p = dir + 1; ; p++) {
            if (*p && *p != '/') continue;
            char c = *p;
            *p = 0;
            if (mkdir(dir, 0700) != 0 && errno != EEXIST) return 0;
            *p = c;
            if (!c) break;
        }
        lock = open(join(dir, "/lock"), O_WRONLY | O_CREAT | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC, 0600);
        struct stat st;
        if (lock < 0 || fstat(lock, &st) || !S_ISREG(st.st_mode) || flock(lock, LOCK_EX)) return 0;
    }
    char *path = join(dir, "/minimum-generation");
    long previous = 0;
    int fd = open(path, O_RDONLY | O_NONBLOCK | O_NOFOLLOW | O_CLOEXEC);
    if (fd < 0) {
        if (errno != ENOENT) return 0;
    } else {
        struct stat st;
        char line[32];
        if (fstat(fd, &st) || !S_ISREG(st.st_mode) || st.st_size < 2 || st.st_size > 19 ||
            read(fd, line, sizeof line) != st.st_size || line[st.st_size - 1] != '\n') return 0;
        close(fd);
        line[st.st_size - 1] = 0;
        if (!is_digits(line, st.st_size - 1, 18)) return 0;
        previous = atol(line);
        if (previous > generation) return 0;
    }
    if (record && previous < generation) {
        char *temp = join(dir, "/generation.XXXXXX");
        fd = mkstemp(temp);
        if (fd < 0) return 0;
        int wrote = dprintf(fd, "%ld\n", generation);
        if (close(fd) || wrote <= 0 || rename(temp, path)) {
            unlink(temp);
            return 0;
        }
    }
    if (lock >= 0) close(lock);
    return 1;
}

// Run a fixed tool with no environment. Its stdin gets `input` (or /dev/null),
// its stdout is captured into `out` when given. Returns the exit status, or -1.
static int run_env(const char *const argv[], const char *dir, const char *input, char **out,
                   char *const env[]) {
    int in_pipe[2] = {-1, -1}, out_pipe[2] = {-1, -1};
    if (input && pipe2(in_pipe, O_CLOEXEC) != 0) return -1;
    if (out && pipe2(out_pipe, O_CLOEXEC) != 0) return -1;
    pid_t pid = fork();
    if (pid < 0) return -1;
    if (pid == 0) {
        int null = open("/dev/null", O_RDWR | O_CLOEXEC);
        if (null < 0) _exit(127);
        if (dup2(input ? in_pipe[0] : null, 0) < 0) _exit(127);
        if (dup2(out ? out_pipe[1] : null, 1) < 0) _exit(127);
        if (dup2(null, 2) < 0) _exit(127);
        if (dir && chdir(dir) != 0) _exit(127);
        signal(SIGPIPE, SIG_DFL);
        execve(argv[0], (char *const *)argv, env);
        _exit(127);
    }
    if (input) {
        close(in_pipe[0]);
        size_t left = strlen(input);
        const char *p = input;
        while (left > 0) {
            ssize_t n = write(in_pipe[1], p, left);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) break;
            p += n;
            left -= (size_t)n;
        }
        close(in_pipe[1]);
    }
    if (out) {
        close(out_pipe[1]);
        size_t len = 0, cap = 4096;
        int truncated = 0;
        char *buf = malloc(cap);
        char sink[4096];
        if (!buf) exit(1);
        for (;;) {
            if (len + 1 >= cap && cap < MAX_OUTPUT) {
                cap *= 2;
                char *grown = realloc(buf, cap);
                if (!grown) exit(1);
                buf = grown;
            }
            // Past the limit, read on to the end so the tool isn't cut off.
            int full = len + 1 >= cap;
            ssize_t n = full ? read(out_pipe[0], sink, sizeof sink)
                             : read(out_pipe[0], buf + len, cap - len - 1);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) break;
            if (full) truncated = 1;
            else len += (size_t)n;
        }
        buf[len] = '\0';
        close(out_pipe[0]);
        *out = buf;
        if (truncated) {
            int status;
            waitpid(pid, &status, 0);
            return -1;
        }
    }
    int status;
    while (waitpid(pid, &status, 0) < 0)
        if (errno != EINTR) return -1;
    return WIFEXITED(status) ? WEXITSTATUS(status) : -1;
}

static int run(const char *const argv[], const char *dir, const char *input, char **out) {
    return run_env(argv, dir, input, out, no_env);
}

static const char *first_executable(const char *const paths[]) {
    for (size_t i = 0; paths[i]; i++)
        if (access(paths[i], X_OK) == 0) return paths[i];
    return NULL;
}

// The binding block: "generation=N\nwayland=Q\n" then sha256sum lines.
static const char *binding_digests(long *generation, int *wayland) {
    const char *p = SOLSTONE_TILE_BINDING;
    if (sscanf(p, "generation=%ld\nwayland=%d\n", generation, wayland) != 2) exit(1);
    for (int lines = 0; lines < 2; lines++) {
        p = strchr(p, '\n');
        if (!p) exit(1);
        p++;
    }
    return p;
}

// Print each library the loader could not find. Returns how many lines it printed.
static int print_missing(char *linked) {
    int count = 0;
    for (char *line = strtok(linked, "\n"); line; line = strtok(NULL, "\n")) {
        if (!strstr(line, "=> not found")) continue;
        const char *name = line + strspn(line, " \t");
        printf("missing %.*s\n", (int)strcspn(name, " \t"), name);
        count++;
    }
    fflush(stdout);
    return count;
}

static int is_socket(const char *path) {
    struct stat st;
    return stat(path, &st) == 0 && S_ISSOCK(st.st_mode);
}

// Bubblewrap refuses to mount over a symlink. Fedora's authselect
// layout has one known destination for the same read-only file.
static const char *resolver_mount(void) {
    static const char direct[] = "/etc/nsswitch.conf";
    static const char fedora[] = "/etc/authselect/nsswitch.conf";
    struct stat st;
    if (lstat(direct, &st) != 0) return NULL;
    if (S_ISREG(st.st_mode)) return direct;
    char target[sizeof fedora];
    if (!S_ISLNK(st.st_mode) ||
        readlink(direct, target, sizeof target) != (ssize_t)sizeof fedora - 1 ||
        memcmp(target, fedora, sizeof fedora - 1) != 0 ||
        lstat("/etc/authselect", &st) != 0 || !S_ISDIR(st.st_mode) ||
        lstat(fedora, &st) != 0 || !S_ISREG(st.st_mode)) return NULL;
    return fedora;
}

// Whether this runs under an AppArmor profile, which can only be the package's.
static int confined;

// Where the installed files are: from the file the kernel actually ran.
static char *find_root(int verify) {
    // AppArmor's own label; unreadable where AppArmor isn't running (another
    // LSM's label is in /proc/self/attr/current, so that one is never read).
    char label[256] = "unconfined";
    int fd = open("/proc/self/attr/apparmor/current", O_RDONLY | O_CLOEXEC);
    if (fd >= 0) {
        ssize_t n = read(fd, label, sizeof label - 1);
        close(fd);
        if (n > 0) {
            label[n] = '\0';
            label[strcspn(label, "\n")] = '\0';
        } else {
            strcpy(label, "unconfined");
        }
    }
    confined = strcmp(label, "unconfined") != 0;
    char exe[PATH_MAX];
    ssize_t n = readlink("/proc/self/exe", exe, sizeof exe - 1);
    if (n <= 0) exit(1);
    exe[n] = '\0';
    size_t len = (size_t)n, suffix = strlen(SELF_SUFFIX);
    if (len <= suffix || strcmp(exe + len - suffix, SELF_SUFFIX) != 0) exit(1);
    exe[len - suffix] = '\0';
    if (strcmp(exe, "/usr") == 0) return strdup(FIXED);
    // Under a profile, only the package's own files. Verifying only reads the
    // files beside the program that ran and starts nothing, so it runs under
    // any label (a container's or a confined shell's).
    if (!verify && confined) exit(1);
    return join(exe, FIXED);
}

// WebKit starts a sandbox of its own inside the seal, and aborts when it can't.
// Ubuntu's rule for bwrap allows the first and refuses the second. The package's
// AppArmor profile allows both.
static int sandboxes_nest(const char *sha) {
    // The outer one leaves /proc writable, as the seal does: the inner one needs it.
    const char *nested[] = {"/usr/bin/bwrap", "--dev-bind", "/", "/", "--",
                            "/usr/bin/bwrap", "--ro-bind", "/", "/", "--", sha, "--version", NULL};
    return confined || run(nested, NULL, NULL, NULL) == 0;
}

static const char *argv_buf[MAX_ARGS];
static size_t argc_buf;

static void arg(const char *a) {
    if (argc_buf + 1 >= MAX_ARGS) exit(1);
    argv_buf[argc_buf++] = a;
    argv_buf[argc_buf] = NULL;
}

int main(int argc, char **argv) {
    start_clean();
    for (size_t i = 0; i < V_COUNT; i++) var[i] = dup_or_null(getenv(read_vars[i]));
    for (size_t i = 0; i < PASS_COUNT; i++) {
        const char *value = getenv(pass_vars[i]);
        pass[i] = value && plain_value(value) ? dup_or_null(value) : NULL;
    }
    if (clearenv() != 0) return 1;
    umask(022);

    enum { OPEN, CHECK, VERIFY } mode = OPEN;
    if (argc == 2 && strcmp(argv[1], "--check") == 0) mode = CHECK;
    else if (argc == 2 && strcmp(argv[1], "--verify-runtime") == 0) mode = VERIFY;
    else if (argc != 1) return 2;

    char *root = find_root(mode == VERIFY);
    if (!root) return 1;
    if (access(join(root, "/bin/tile"), X_OK) != 0) return 1;
    long generation;
    int wayland_qualified;
    const char *digests = binding_digests(&generation, &wayland_qualified);
    const char *sha_paths[] = {"/usr/bin/sha256sum", "/bin/sha256sum", NULL};
    const char *sha = first_executable(sha_paths);
    if (!sha) return 1;
    const char *sha_argv[] = {sha, "--strict", "--check", "--status", NULL};
    int verified = run(sha_argv, root, digests, NULL);
    // A failed verifier tells us nothing about sandbox availability.
    if (verified != 0) return 1;
    if (mode == VERIFY) return 0;

    const char *resolver = resolver_mount();
    if (!resolver) return 3;

    // The home directory the seal hides, from passwd: an environment value
    // would choose where the seal mounts a directory the caller can write.
    struct passwd *pw = getpwuid(getuid());
    if (!pw || !pw->pw_dir) return 4;
    // Resolved, so the checks below hold for the directory itself.
    char *home = realpath(pw->pw_dir, NULL);
    struct stat home_st;
    if (!home || strcmp(home, "/") == 0) return 4;
    if (stat(home, &home_st) != 0 || !S_ISDIR(home_st.st_mode) || home_st.st_uid != getuid()) return 4;
    const char *system_dirs[] = {"/usr", "/lib", "/lib64", "/bin", "/sbin", "/opt", "/etc", "/proc",
                                 "/sys", "/dev", "/run", "/tmp", "/boot", "/snap", NULL};
    for (size_t i = 0; system_dirs[i]; i++) {
        size_t n = strlen(system_dirs[i]);
        if (strncmp(home, system_dirs[i], n) == 0 && (home[n] == '\0' || home[n] == '/')) return 4;
    }

    // The engine's security generation is shared with the journal window: a
    // withdrawn engine opens neither.
    char *state = var[V_STATE] ? var[V_STATE] : join(home, "/.local/state");
    struct stat st;
    if (!admit_generation(state, generation, 0)) return 1;

    int bwrap = access("/usr/bin/bwrap", X_OK) == 0;
    if (!bwrap && mode != CHECK) return 3;

    struct utsname un;
    if (uname(&un) != 0) return 1;
    const char *cache_arch, *loader;
    if (strcmp(un.machine, "x86_64") == 0) {
        cache_arch = "x86-64";
        loader = "/lib64/ld-linux-x86-64.so.2";
    } else if (strcmp(un.machine, "aarch64") == 0) {
        cache_arch = "AArch64";
        loader = "/lib/ld-linux-aarch64.so.1";
    } else {
        return 1;
    }
    // Libraries the host may lack: the engine's own copy is used instead.
    const char *ldconfig_paths[] = {"/usr/sbin/ldconfig.real", "/sbin/ldconfig.real",
                                    "/usr/sbin/ldconfig", "/sbin/ldconfig", NULL};
    const char *ldconfig = first_executable(ldconfig_paths);
    if (!ldconfig) return 1;
    const char *ldconfig_argv[] = {ldconfig, "-p", NULL};
    char *cache = NULL;
    if (run(ldconfig_argv, NULL, NULL, &cache) != 0) return 1;
    char *libs = strdup(FIXED "/lib");
    char *local_libs = join(root, "/lib");
    const char *sonames[] = {"libjpeg.so.8", "libxml2.so.2", "libmanette-0.2.so.0",
                             "libenchant-2.so.2", "libatomic.so.1"};
    for (size_t i = 0; i < sizeof sonames / sizeof *sonames; i++) {
        int found = 0;
        for (char *line = cache; line && *line && !found;) {
            char *end = strchr(line, '\n');
            if (end) *end = '\0';
            const char *name = line + strspn(line, " \t");
            size_t nlen = strcspn(name, " \t");
            if (nlen == strlen(sonames[i]) && strncmp(name, sonames[i], nlen) == 0 &&
                strstr(line, cache_arch))
                found = 1;
            if (end) *end = '\n';
            line = end ? end + 1 : NULL;
        }
        if (!found) {
            libs = join(join(libs, ":" FIXED "/fallback/"), sonames[i]);
            local_libs = join(join(join(local_libs, ":"), join(root, "/fallback/")), sonames[i]);
        }
    }

    // Name everything that keeps the window from opening at once, before the session
    // matters.
    if (mode == CHECK) {
        if (!bwrap) puts("missing bwrap");
        // Tracing lists every library. `--list` stops at the first missing one.
        const char *trace_argv[] = {loader, "--library-path", local_libs, join(root, "/bin/tile"), NULL};
        char *linked = NULL;
        int traced = run_env(trace_argv, NULL, NULL, &linked, trace_env);
        int lacks = linked ? print_missing(linked) : 0;
        if (!bwrap) return 3;
        if (lacks || traced != 0) return 1;
    }

    // The display: a Wayland socket, or a local X display (never TCP).
    char runtime[64];
    snprintf(runtime, sizeof runtime, "/run/user/%u", (unsigned)getuid());
    if (!var[V_RUNTIME] || strcmp(var[V_RUNTIME], runtime) != 0) return 4;
    if (stat(runtime, &st) != 0 || !S_ISDIR(st.st_mode)) return 4;
    char *wayland = NULL;
    if (var[V_WAYLAND] && wayland_qualified == 1) {
        const char *w = var[V_WAYLAND];
        if (strncmp(w, "wayland-", 8) != 0 || !is_digits(w + 8, 1, 2)) return 4;
        wayland = join(join(runtime, "/"), w);
        if (!is_socket(wayland)) return 4;
    }
    // Until the PRIMARY guard is measured clean on Wayland itself (set at
    // build time), a Wayland session runs the window on XWayland, where the
    // guard holds. Without XWayland the X11 checks below refuse.
    char *x11 = NULL, *xauth = NULL;
    const char *display = var[V_DISPLAY];
    if (!wayland) {
        if (!display || display[0] != ':') return 4;
        char number[3];
        const char *dot = strchr(display + 1, '.');
        size_t nlen = dot ? (size_t)(dot - display - 1) : strlen(display + 1);
        if (nlen < 1 || nlen > 2) return 4;
        memcpy(number, display + 1, nlen);
        number[nlen] = '\0';
        if (!is_digits(number, 1, 2) || (dot && !is_digits(dot + 1, 1, 1))) return 4;
        x11 = join("/tmp/.X11-unix/X", number);
        if (!is_socket(x11)) return 4;
        xauth = var[V_XAUTH];
        if (!xauth) {
            char *fallback = join(home, "/.Xauthority");
            if (stat(fallback, &st) == 0 && S_ISREG(st.st_mode)) xauth = fallback;
        }
        if (xauth) {
            // A cookie file only: never a directory or a link bound back in.
            struct stat lst;
            if (xauth[0] != '/') return 4;
            if (stat(xauth, &st) != 0 || !S_ISREG(st.st_mode)) return 4;
            if (lstat(xauth, &lst) != 0 || S_ISLNK(lst.st_mode)) return 4;
        }
    }

    // A missing display or library cannot be repaired by sandbox setup.
    if (!sandboxes_nest(sha)) {
        if (mode == CHECK) puts("blocked");
        return 3;
    }

    // The seal.
    arg("/usr/bin/bwrap");
    arg("--die-with-parent"); arg("--new-session");
    arg("--unshare-net"); arg("--unshare-ipc"); arg("--unshare-pid"); arg("--clearenv");
    arg("--ro-bind"); arg("/"); arg("/");
    arg("--dev"); arg("/dev");
    arg("--dev-bind-try"); arg("/dev/dri"); arg("/dev/dri");
    arg("--proc"); arg("/proc");
    if (strcmp(root, FIXED) != 0) {
        arg("--tmpfs"); arg("/opt");
        arg("--ro-bind"); arg(root); arg(FIXED);
    }
    // All of /run goes: the session and system buses, systemd --user, the
    // resolver, mDNS, printing and anything else that listens there. A
    // read-only bind would not stop connect() on a socket.
    arg("--tmpfs"); arg("/run");
    arg("--tmpfs"); arg("/tmp");
    arg("--tmpfs"); arg(home);
    arg("--dir"); arg(SEAL_HOME);
    arg("--ro-bind"); arg(join(root, "/tile/nsswitch.conf")); arg(resolver);
    for (size_t i = 0; i < PASS_COUNT; i++) {
        if (!pass[i]) continue;
        arg("--setenv"); arg(pass_vars[i]); arg(pass[i]);
    }
    arg("--setenv"); arg("HOME"); arg(SEAL_HOME);
    arg("--setenv"); arg("PATH"); arg("/usr/bin:/bin");
    arg("--setenv"); arg("XDG_RUNTIME_DIR"); arg(runtime);
    arg("--setenv"); arg("LD_LIBRARY_PATH"); arg(libs);
    arg("--setenv"); arg("LD_PRELOAD"); arg(FIXED "/tile/libsol_block_primary.so");
    // The bundled WebKitGTK engine is built against GStreamer 1.20 headers,
    // before GST_VIDEO_FORMAT_DMA_DRM existed. Disabling the GL video sink
    // negotiates linear frames on newer host VA-API stacks while keeping
    // hardware decode.
    arg("--setenv"); arg("WEBKIT_GST_DISABLE_GL_SINK"); arg("1");
    if (x11) {
        arg("--setenv"); arg("GDK_BACKEND"); arg("x11");
        if (xauth) {
            arg("--ro-bind"); arg(xauth); arg(SEAL_XAUTH);
            arg("--setenv"); arg("XAUTHORITY"); arg(SEAL_XAUTH);
        }
        arg("--ro-bind"); arg(x11); arg(x11);
        arg("--setenv"); arg("DISPLAY"); arg(display);
    }
    if (wayland) {
        arg("--ro-bind"); arg(wayland); arg(wayland);
        arg("--setenv"); arg("WAYLAND_DISPLAY"); arg(wayland);
    }
    arg("--");
    arg(FIXED "/bin/tile");
    if (mode == CHECK) arg("--probe");

    if (mode == CHECK) {
        char *answer = NULL;
        int sealed = run(argv_buf, NULL, "", &answer) == 0;
        size_t alen = answer ? strlen(answer) : 0;
        while (alen > 0 && answer[alen - 1] == '\n') answer[--alen] = '\0';
        return sealed && answer && strcmp(answer, "sealed") == 0 ? 0 : 3;
    }

    // Held shared while the window runs, so an engine update waits for it.
    int lock = open(join(root, "/runtime.json"), O_RDONLY);
    if (lock < 0) return 1;
    while (flock(lock, LOCK_SH) != 0)
        if (errno != EINTR) return 1;
    if (!admit_generation(state, generation, 1)) return 1;
    execve(argv_buf[0], (char *const *)argv_buf, no_env);
    return 3;
}
