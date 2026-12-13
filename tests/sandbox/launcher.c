// Install a reviewed binary outside the checkout. No workspace program or
// caller-supplied argument runs before Bubblewrap has applied the filter.
#define _GNU_SOURCE
#include <err.h>
#include <errno.h>
#include <fcntl.h>
#include <seccomp.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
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

    char *options[] = {
        "/usr/bin/bwrap", "--unshare-all", "--unshare-user", "--disable-userns",
        "--new-session", "--die-with-parent", "--cap-drop", "ALL",
        "--proc", "/proc", "--dev", "/dev", "--remount-ro", "/dev",
        "--ro-bind", "/usr", "/usr",
        "--symlink", "usr/bin", "/bin", "--symlink", "usr/sbin", "/sbin",
        "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64",
        "--ro-bind-fd", source(REGISTRY, 1), "/registry",
        TREE("applications"), TREE("capabilities"), TREE("crates"), TREE("services"),
        TREE("src"), TREE("tests"), TREE("tools"), TREE("features"), TREE("interop"),
        TREE("experiments"), TREE("docs"), FILE_DATA("Cargo.toml"), FILE_DATA("Cargo.lock"),
        FILE_DATA("README.md"),
        "--tmpfs", "/work/target", "--symlink", "/work/target/tmp", "/tmp",
        "--remount-ro", "/", "--chdir", "/work", "--clearenv",
        "--setenv", "HOME", "/work/target/home",
        "--setenv", "CARGO_HOME", "/work/target/cargo",
        "--setenv", "CARGO_NET_OFFLINE", "true",
        "--setenv", "TMPDIR", "/work/target/tmp",
        "--setenv", "PATH", "/usr/bin:/bin",
        "--setenv", "LANG", "C.UTF-8",
        "--setenv", "PYTHONDONTWRITEBYTECODE", "1",
        "--seccomp", filter(), "--", "/usr/bin/python3", "tests/sandbox/run.py",
    };
    size_t n = sizeof options / sizeof options[0];
    char *args[sizeof options / sizeof options[0] + 64];
    for (size_t i = 0; i < n; ++i)
        args[i] = options[i];
    for (int i = 1; i < argc; ++i)
        args[n++] = argv[i];
    args[n] = NULL;
    char *env[] = {"PATH=/usr/bin:/bin", NULL};
    execve(args[0], args, env);
    err(1, "starting bubblewrap");
}
