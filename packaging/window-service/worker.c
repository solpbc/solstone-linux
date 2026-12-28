// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 sol pbc

// A fixed role in an existing private mount and PID namespace. The mapping
// parent never receives WebKit traffic. The child re-execs without authority
// before accepting a connection. There is no caller-supplied command.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <grp.h>
#include <linux/filter.h>
#include <linux/seccomp.h>
#include <sched.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/prctl.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define BASE "/usr/lib/solstone-windows/v1"
#define ROOT "/opt/solstone-webkit"
#define WEB ROOT "/libexec/webkitgtk-6.0/WebKitWebProcess"
#define RUNTIME "/tmp/runtime/webkitgtk/"
#define CHECK(test)                                                                                \
    do {                                                                                           \
        if (!(test)) {                                                                             \
            dprintf(2, "window worker refused at %d\n", __LINE__);                                 \
            _exit(73);                                                                             \
        }                                                                                          \
    } while (0)

struct identity {
    uid_t uid;
    gid_t gid;
};
struct packet {
    char identifier[24], session[24], a11y[24];
};

static unsigned number(const char *text) {
    char *end;
    errno = 0;
    unsigned long n = strtoul(text, &end, 10);
    CHECK(!errno && *text && !*end && n <= 2147483647);
    return n;
}

static void drop(uid_t uid, gid_t gid) {
    for (int cap = 0; cap < 64; cap++) {
        int have = prctl(PR_CAPBSET_READ, cap, 0, 0, 0);
        if (have < 0) {
            CHECK(errno == EINVAL);
            break;
        }
        if (have)
            CHECK(!prctl(PR_CAPBSET_DROP, cap, 0, 0, 0));
    }
    CHECK(!setresgid(gid, gid, gid) && !setresuid(uid, uid, uid));
}

static void mapping(int dir, const char *name, const char *value) {
    int fd = openat(dir, name, O_WRONLY | O_CLOEXEC | O_NOFOLLOW);
    CHECK(fd >= 0);
    CHECK(write(fd, value, strlen(value)) == (ssize_t)strlen(value));
    CHECK(!close(fd));
}

static void verify(struct identity who) {
    uid_t x, y, z;
    gid_t a, b, c;
    CHECK(!getresuid(&x, &y, &z) && x == who.uid && y == who.uid && z == who.uid);
    CHECK(!getresgid(&a, &b, &c) && a == who.gid && b == who.gid && c == who.gid);
    CHECK(getgroups(0, NULL) == 0 && prctl(PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) == 1);
    FILE *f = fopen("/proc/self/status", "r");
    CHECK(f);
    char row[2048];
    int caps = 0;
    while (fgets(row, sizeof row, f)) {
        if (!strncmp(row, "Cap", 3)) {
            char *q = strchr(row, ':');
            CHECK(q && strtoull(q + 1, NULL, 16) == 0);
            caps++;
        }
    }
    CHECK(caps == 5);
    fclose(f);
    for (int i = 0; i < 2; i++) {
        f = fopen(i ? "/proc/self/gid_map" : "/proc/self/uid_map", "r");
        CHECK(f);
        unsigned int inner, outer, count, expected = i ? who.gid : who.uid;
        CHECK(fscanf(f, "%u%u%u", &inner, &outer, &count) == 3 && inner == expected &&
              outer == expected && count == 1);
        CHECK(fscanf(f, "%u", &inner) == EOF);
        fclose(f);
    }
}

static void map_child(struct identity who, char **args) {
    CHECK(!getuid() && !geteuid() && !setgroups(0, NULL));
    CHECK(prctl(PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) == 1);
    int s[2];
    CHECK(!socketpair(AF_UNIX, SOCK_SEQPACKET | SOCK_CLOEXEC, 0, s));
    pid_t p = fork();
    CHECK(p >= 0);
    char b;
    if (p) {
        close(0);
        close(s[1]);
        CHECK(read(s[0], &b, 1) == 1 && b == 'm');
        char path[64], user[64], group[64];
        snprintf(path, sizeof path, "/proc/%d", p);
        snprintf(user, sizeof user, "%u %u 1\n", who.uid, who.uid);
        snprintf(group, sizeof group, "%u %u 1\n", who.gid, who.gid);
        int dir = open(path, O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        CHECK(dir >= 0);
        mapping(dir, "setgroups", "deny\n");
        mapping(dir, "uid_map", user);
        mapping(dir, "gid_map", group);
        close(dir);
        drop(65534, 65534);
        CHECK(write(s[0], "g", 1) == 1);
        close(s[0]);
        int rc;
        CHECK(waitpid(p, &rc, 0) == p);
        _exit(WIFEXITED(rc) ? WEXITSTATUS(rc) : 89);
    }
    close(s[0]);
    CHECK(!unshare(CLONE_NEWUSER));
    CHECK(write(s[1], "m", 1) == 1 && read(s[1], &b, 1) == 1 && b == 'g');
    close(s[1]);
    drop(who.uid, who.gid);
    CHECK(!close_range(3, ~0U, 0));
    if (!strcmp(args[1], "host")) {
        args[0] = BASE "/service";
        args[1] = "host255";
    } else {
        args[0] = "/worker";
        args[1] = "receive";
    }
    execve(args[0], args, (char *[]){NULL});
    _exit(91);
}

static void check_probe(int control) {
    pid_t p = fork();
    CHECK(p >= 0);
    if (!p) {
        execle("/check", "/usr/bin/true", NULL, (char *[]){NULL});
        _exit(90);
    }
    int status;
    CHECK(waitpid(p, &status, 0) == p && WIFEXITED(status) && WEXITSTATUS(status) == 0);
    CHECK(write(control, "passed", 6) == 6);
    _exit(0);
}

static int bus(const char *name, const char *prefix, const char *target) {
    if (!*name)
        return 0;
    size_t len = strlen(prefix);
    CHECK(!strncmp(name, prefix, len) && strnlen(name, 24) == len + 6);
    CHECK(strspn(name + len, "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789") ==
          6);
    char src[64];
    snprintf(src, sizeof src, "/proxies/%s", name);
    struct stat st;
    CHECK(!lstat(src, &st) && S_ISSOCK(st.st_mode) && st.st_uid == getuid());
    CHECK(!symlink(src, target));
    return 1;
}

static void receive(int control, int proxy, unsigned screen) {
    CHECK(write(control, "ready", 5) == 5);
    struct sock_filter code[4096];
    struct packet data;
    struct iovec payload[] = {{&data, sizeof data}, {code, sizeof code}};
    union {
        struct cmsghdr header;
        char buf[CMSG_SPACE(3 * sizeof(int))];
    } ctrl;
    struct msghdr msg = {.msg_iov = payload,
                         .msg_iovlen = 2,
                         .msg_control = ctrl.buf,
                         .msg_controllen = sizeof ctrl};
    ssize_t len = recvmsg(control, &msg, 0);
    CHECK(len > (ssize_t)sizeof data && !(msg.msg_flags & (MSG_TRUNC | MSG_CTRUNC)));
    char *id = data.identifier;
    CHECK(!id[23] && *id && strspn(id, "0123456789") == strlen(id));
    len -= sizeof data;
    CHECK(len % sizeof(code[0]) == 0);
    struct cmsghdr *c = CMSG_FIRSTHDR(&msg);
    size_t bytes = (proxy ? 3 : 2) * sizeof(int);
    CHECK(c && c->cmsg_level == SOL_SOCKET && c->cmsg_type == SCM_RIGHTS &&
          c->cmsg_len == CMSG_LEN(bytes) && !CMSG_NXTHDR(&msg, c));
    int fds[3] = {-1, -1, -1};
    memcpy(fds, CMSG_DATA(c), bytes);
    int seals = fcntl(fds[1], F_GET_SEALS);
    int required = F_SEAL_GROW | F_SEAL_SHRINK | F_SEAL_WRITE | F_SEAL_SEAL;
    CHECK(seals >= 0 && (seals & required) == required);
    CHECK(dup3(fds[1], 61, 0) == 61);
    close(fds[1]);
    struct stat metadata;
    CHECK(!stat("/.flatpak-info", &metadata) && metadata.st_size > 0 && metadata.st_size < 4096);
    char arg[32], display[32];
    snprintf(display, sizeof display, "DISPLAY=:%u", screen);
    char *env[12] = {"HOME=/tmp/home",
                     "PATH=/usr/bin:/bin",
                     "XDG_RUNTIME_DIR=/tmp/runtime",
                     display,
                     "GDK_BACKEND=x11",
                     "LD_LIBRARY_PATH=" ROOT "/lib:" ROOT "/fallback/libjpeg.so.8:" ROOT
                     "/fallback/libxml2.so.2:" ROOT "/fallback/libmanette-0.2.so.0:" ROOT
                     "/fallback/libenchant-2.so.2:" ROOT "/fallback/libatomic.so.1",
                     "WEBKIT_GST_DISABLE_GL_SINK=1",
                     "LANG=C.UTF-8",
                     NULL};
    if (proxy) {
        int sync = number(id);
        struct stat pipe;
        CHECK(!data.session[0] && !data.a11y[0] && !fstat(fds[0], &pipe) && S_ISFIFO(pipe.st_mode));
        CHECK(sync > 6 && sync < 1024 && sync != 61);
        CHECK(dup3(fds[0], sync, 0) == sync);
        close(fds[0]);
        snprintf(arg, sizeof arg, "--args=%d", fds[2]);
    } else {
        struct sockaddr_storage sa;
        socklen_t slen = sizeof sa;
        CHECK(!getpeername(fds[0], (struct sockaddr *)&sa, &slen) && sa.ss_family == AF_UNIX);
        snprintf(arg, sizeof arg, "%d", fds[0]);
        CHECK(!mkdir(RUNTIME, 0700));
        int i = 8;
        if (bus(data.session, "bus-proxy-", RUNTIME "bus"))
            env[i++] = "DBUS_SESSION_BUS_ADDRESS=unix:path=" RUNTIME "bus";
        if (bus(data.a11y, "a11y-proxy-", RUNTIME "at-spi-bus"))
            env[i++] = "AT_SPI_BUS_ADDRESS=unix:path=" RUNTIME "at-spi-bus";
    }
    struct sock_fprog filter = {.len = len / sizeof code[0], .filter = code};
    CHECK(prctl(PR_SET_SECCOMP, SECCOMP_MODE_FILTER, &filter, 0, 0) == 0);
    CHECK(prctl(PR_GET_SECCOMP, 0, 0, 0, 0) == SECCOMP_MODE_FILTER);
    CHECK(write(control, code, len) == len);
    char ack;
    CHECK(recv(control, &ack, 1, MSG_TRUNC) == 1 && !ack);
    close(control);
    alarm(0);
    if (proxy)
        execle("/proxy", "/usr/bin/xdg-dbus-proxy", arg, NULL, env);
    else
        execle(WEB, WEB, id, arg, NULL, env);
    _exit(90);
}

int main(int argc, char **argv) {
    CHECK(argc == 8);
    unsigned screen = number(argv[2]);
    struct identity who = {number(argv[4]), number(argv[5])};
    CHECK(screen < 100 && who.uid >= 1000 && who.uid != 65534 && who.gid && who.gid != 65534);
    CHECK(!strcmp(argv[3], "journal") || !strcmp(argv[3], "tile"));
    if (strcmp(argv[1], "receive")) {
        CHECK(!strcmp(argv[1], "host") || !strcmp(argv[1], "web") || !strcmp(argv[1], "probe") ||
              !strcmp(argv[1], "proxy"));
        map_child(who, argv);
        return 1;
    }
    verify(who);
    int proxy = access("/proxy", X_OK) == 0;
    if (!proxy)
        CHECK(!mkdir("/tmp/runtime", 0700));
    CHECK(!mkdir("/tmp/home", 0700));
    int control = accept4(0, NULL, NULL, SOCK_CLOEXEC);
    CHECK(control > 2);
    alarm(6);
    close(0);
    CHECK(open("/dev/null", O_RDONLY) == 0);
    if (access("/check", X_OK) == 0)
        check_probe(control);
    receive(control, proxy, screen);
    return 1;
}
