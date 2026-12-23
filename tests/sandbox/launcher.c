// Install a reviewed binary outside the checkout. No workspace program or
// caller-supplied argument runs before Bubblewrap has applied the filter.
#define _GNU_SOURCE
#include <err.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/openat2.h>
#include <seccomp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

#ifndef WORKSPACE
#error "Set WORKSPACE to the absolute repository root"
#endif
#ifndef REGISTRY
#error "Set REGISTRY to the cached Cargo registry directory"
#endif

static void check(int result, const char *what) {
    if (result < 0) {
        errno = -result;
        err(1, "%s", what);
    }
}

static char *number(int fd) {
    char *text;
    if (asprintf(&text, "%d", fd) < 0)
        err(1, "format descriptor");
    return text;
}

static char *filter(void) {
    int fd = memfd_create("ipc-only", 0);
    if (fd < 0)
        err(1, "memfd_create");
    scmp_filter_ctx ctx = seccomp_init(SCMP_ACT_ALLOW);
    if (!ctx)
        errx(1, "seccomp_init failed");

    // A network namespace alone still has loopback. Permit only Unix
    // sockets, including pairs. Exclude asynchronous socket creation.
    uint32_t deny = SCMP_ACT_ERRNO(EPERM);
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1,
                           SCMP_A0(SCMP_CMP_NE, AF_UNIX)), "socket");
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(socketpair), 1,
                           SCMP_A0(SCMP_CMP_NE, AF_UNIX)), "socketpair");
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(io_uring_setup), 0), "io_uring_setup");
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(io_uring_enter), 0), "io_uring_enter");
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(io_uring_register), 0), "io_uring_register");
    check(seccomp_export_bpf(ctx, fd), "export filter");
    seccomp_release(ctx);
    if (lseek(fd, 0, SEEK_SET) < 0)
        err(1, "rewind filter");
    return number(fd);
}

// Pin each source directory before handing it to Bubblewrap. In particular,
// a symlink in the checkout must never select a different host directory.
static char *source(const char *path, int directory) {
    int flags = directory ? O_DIRECTORY : O_NONBLOCK;
    int fd = open(path, O_RDONLY | O_NOFOLLOW | flags);
    struct stat info;
    if (fd < 0 || fstat(fd, &info) < 0)
        err(1, "%s", path);
    if (!directory && !S_ISREG(info.st_mode))
        errx(1, "expected a regular file at %s", path);
    return number(fd);
}

#define TREE(name) "--ro-bind-fd", source(WORKSPACE "/" name, 1), "/work/" name
#define FILE_DATA(name) "--ro-bind-data", source(WORKSPACE "/" name, 0), "/work/" name

// Pin only the fixed acceptance programs and their manifest. Reject
// symlinks even in intermediate components of the host target path.
static const char *programs[] = {
    "spec", "service-fixture", "trust-share", "tn", "tn-app", "tn-agent", "tn-node",
    "tn-recovery", "outside-client", "note-reader", "manifest.json"
};

static const char *applications[] = {
    "spec", "service-fixture", "trust-share", "tn", "tn-agent", "tn-node", "tn-app",
    "tn-app-text", "tn-worker", "tn-decode", "tn-present", "tn-screen", "tn-source",
    "tn-compat", "tn-present-display", "tn-present-fault", "tn-decode-compare",
    "admissions.json", "manifest.json"
};

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))

static void bind_programs(char **args, size_t *n, int apps) {
    const char **names = apps ? applications : programs;
    size_t count = apps ? COUNT(applications) : COUNT(programs);
    const char *folder = apps ? WORKSPACE "/target/debug/applications"
                              : WORKSPACE "/target/debug/acceptance";
    const char *build = apps ? "build_spec.py --apps" : "build_spec.py";
    struct open_how how = {
        .flags = O_DIRECTORY | O_RDONLY | O_CLOEXEC,
        .resolve = RESOLVE_NO_SYMLINKS,
    };
    int dir = syscall(SYS_openat2, AT_FDCWD, folder, &how, sizeof(how));
    if (dir < 0)
        err(1, "open programs (run python3 tests/sandbox/%s)", build);
    for (size_t i = 0; i < count; ++i) {
        int fd = openat(dir, names[i], O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
        struct stat st;
        if (fd < 0 || fstat(fd, &st))
            err(1, "open %s (run python3 tests/sandbox/%s)", names[i], build);
        if (!S_ISREG(st.st_mode) || st.st_uid != getuid() || (st.st_mode & 0022))
            errx(1, "unsafe acceptance file %s", names[i]);
        char *dest;
        if (asprintf(&dest, "/work/target/bin/%s", names[i]) < 0)
            err(1, "format program path");
        args[(*n)++] = "--ro-bind-fd";
        args[(*n)++] = number(fd);
        args[(*n)++] = dest;
    }
    close(dir);
}

int main(int argc, char **argv) {
    if (argc > 64)
        errx(2, "too many test selectors");
    if (close_range(3, ~0U, 0) < 0)
        err(1, "close inherited descriptors");
    umask(0077);
    int input = open("/dev/null", O_RDONLY);
    if (input < 0 || dup2(input, STDIN_FILENO) < 0)
        err(1, "disconnect host input");
    if (input > STDERR_FILENO)
        close(input);

    int first = 1;
    while (first < argc && !strcmp(argv[first], "--timings"))
        ++first;
    int spec = first < argc && !strcmp(argv[first], "spec");
    int apps = first < argc && !strcmp(argv[first], "apps");
    char *options[] = {
        "/usr/bin/bwrap", "--unshare-all", "--unshare-user", "--disable-userns",
        "--new-session", "--die-with-parent", "--cap-drop", "ALL",
        "--proc", "/proc", "--dev", "/dev", "--remount-ro", "/dev",
        "--ro-bind", "/usr", "/usr",
        "--symlink", "usr/bin", "/bin", "--symlink", "usr/sbin", "/sbin",
        "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
        TREE("applications"), TREE("guest-kit"), TREE("runtime"),
        TREE("capabilities"), TREE("crates"), TREE("services"),
        TREE("src"), TREE("tests"), TREE("tools"), TREE("features"), TREE("interop"),
        TREE("docs"), FILE_DATA("Cargo.toml"), FILE_DATA("Cargo.lock"),
        FILE_DATA("README.md"),
        "--tmpfs", "/work/target", "--symlink", "/work/target/tmp", "/tmp",
        "--chdir", "/work", "--clearenv",
        "--setenv", "HOME", "/work/target/home",
        "--setenv", "CARGO_HOME", "/work/target/cargo",
        "--setenv", "CARGO_NET_OFFLINE", "true",
        "--setenv", "TMPDIR", "/work/target/tmp",
        "--setenv", "PATH", "/usr/bin:/bin",
        "--setenv", "LANG", "C.UTF-8",
        "--setenv", "PYTHONDONTWRITEBYTECODE", "1",
    };
    size_t n = sizeof options / sizeof options[0];
    // Allow for either program set, seven fixed arguments, selectors and NULL.
    size_t max_files = COUNT(applications) > COUNT(programs) ? COUNT(applications) : COUNT(programs);
    char *args[COUNT(options) + 3 * max_files + 7 + 64];
    for (size_t i = 0; i < n; ++i)
        args[i] = options[i];
    if (spec || apps) {
        bind_programs(args, &n, apps);
    } else {
        args[n++] = "--ro-bind-fd";
        args[n++] = source(REGISTRY, 1);
        args[n++] = "/registry";
        if (first < argc && !strcmp(argv[first], "experiment")) {
            args[n++] = "--ro-bind-fd";
            args[n++] = source(WORKSPACE "/experiments", 1);
            args[n++] = "/work/experiments";
        }
    }
    args[n++] = "--remount-ro";
    args[n++] = "/";
    args[n++] = "--seccomp";
    args[n++] = filter();
    args[n++] = "--";
    args[n++] = "/usr/bin/python3";
    args[n++] = "tests/sandbox/run.py";
    for (int i = 1; i < argc; ++i)
        args[n++] = argv[i];
    args[n] = NULL;
    char *env[] = {"PATH=/usr/bin:/bin", NULL};
    execve(args[0], args, env);
    err(1, "starting bubblewrap");
}
