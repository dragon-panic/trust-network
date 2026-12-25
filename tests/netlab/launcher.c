// The installed executable contains the entire setup program. Never import
// checkout code into the process holding network administration rights.
#define _GNU_SOURCE
#include <err.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <linux/openat2.h>
#include <sys/syscall.h>
#include <seccomp.h>
#include <stdint.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>
#include "netlab.h"

static void check(int status) {
    if (status < 0) {
        errno = -status;
        err(1, "network lab seccomp");
    }
}

// AF_UNIX for the signing agent and IPv4 UDP for the isolated links.
// The supervisor passes the sealed filter to each Bubblewrap child.
static void filter(void) {
    int fd = memfd_create("lab-filter", MFD_ALLOW_SEALING);
    if (fd != 3)
        errx(1, "expected filter descriptor 3");
    scmp_filter_ctx ctx = seccomp_init(SCMP_ACT_ALLOW);
    if (!ctx)
        errx(1, "seccomp initialization");
    uint32_t deny = SCMP_ACT_ERRNO(EPERM);
    _Static_assert(AF_UNIX == 1 && AF_INET == 2, "Linux socket families");
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1, SCMP_A0(SCMP_CMP_LT, AF_UNIX)));
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 1, SCMP_A0(SCMP_CMP_GT, AF_INET)));
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(socketpair), 1, SCMP_A0(SCMP_CMP_NE, AF_UNIX)));
    // Only the low four bits encode the socket type. Require SOCK_DGRAM.
    for (unsigned bit = 1; bit <= 8; bit <<= 1)
        check(seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 2,
                               SCMP_A0(SCMP_CMP_EQ, AF_INET),
                               SCMP_A1(SCMP_CMP_MASKED_EQ, bit, (~SOCK_DGRAM) & bit)));
    // Protocol zero selects UDP for a datagram socket. Exclude other protocols.
    for (int i = 1; i < IPPROTO_UDP; ++i)
        check(seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 2,
                               SCMP_A0(SCMP_CMP_EQ, AF_INET), SCMP_A2(SCMP_CMP_EQ, i)));
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(socket), 2,
                           SCMP_A0(SCMP_CMP_EQ, AF_INET), SCMP_A2(SCMP_CMP_GT, IPPROTO_UDP)));
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(io_uring_setup), 0));
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(io_uring_enter), 0));
    check(seccomp_rule_add(ctx, deny, SCMP_SYS(io_uring_register), 0));
    check(seccomp_export_bpf(ctx, fd));
    seccomp_release(ctx);
    if (lseek(fd, 0, SEEK_SET) < 0 ||
        fcntl(fd, F_ADD_SEALS, F_SEAL_WRITE | F_SEAL_SHRINK | F_SEAL_GROW | F_SEAL_SEAL) < 0)
        err(1, "sealing seccomp filter");
}

// Open fixed build products without following any symlinks. Only the
// capability-free child will ever execute or interpret the mounted files.
static void workload(int expected, const char *path, int mode) {
    struct open_how how = {.flags = O_PATH, .resolve = RESOLVE_NO_SYMLINKS};
    int fd = syscall(SYS_openat2, AT_FDCWD, path, &how, sizeof(how));
    struct stat info;
    if (fd < 0 || fstat(fd, &info) < 0)
        err(1, "missing lab workload %s", path);
    if (fd != expected || !S_ISREG(info.st_mode) || info.st_uid != getuid() ||
        !(info.st_mode & mode) || (info.st_mode & (S_ISUID | S_ISGID)))
        errx(1, "invalid lab workload");
}

int main(int argc, char **argv) {
    int gtk = argc >= 2 && (!strcmp(argv[1], "desktops-gtk") || !strcmp(argv[1], "desktops-gtk-check"));
    if (argc < 2 || argc > 3 || (strcmp(argv[1], "probe") && strcmp(argv[1], "lab")
                                && strcmp(argv[1], "direct") && strcmp(argv[1], "quic")
                                && strcmp(argv[1], "note") && strcmp(argv[1], "relay")
                                && strcmp(argv[1], "screen-a") && strcmp(argv[1], "screen-b")
                                && strcmp(argv[1], "screen-exit")
                                && strcmp(argv[1], "capacity") && strcmp(argv[1], "race")
                                && strcmp(argv[1], "desktops") && strcmp(argv[1], "desktops-check")
                                && strcmp(argv[1], "console") && !gtk)
        || (argc == 3 && strlen(argv[2]) > 32))
        errx(2, "usage: tn-net-test probe|lab|direct|quic|note|relay|console|screen-a|screen-b|screen-exit|capacity|race|desktops|desktops-check|desktops-gtk|desktops-gtk-check [veth|tun|tap|mixed|mediumA,mediumB,mediumC]");
    if (!getuid() || getuid() != geteuid() || getgid() != getegid())
        errx(1, "run as an ordinary user");
    if (chdir("/") || close_range(3, ~0U, 0))
        err(1, "isolating launcher");
    umask(0077);
    filter();
    if (gtk || !strcmp(argv[1], "desktops") || !strcmp(argv[1], "desktops-check")) {
        workload(4, ROOT "/target/release/tn", S_IXUSR);
        workload(5, ROOT "/target/release/tn-node", S_IXUSR);
        workload(6, ROOT "/target/release/tn-agent", S_IXUSR);
        workload(7, gtk ? ROOT "/target/netlab/tn-app" : ROOT "/target/release/tn-app", S_IXUSR);
        workload(8, ROOT "/target/release/tn-worker", S_IXUSR);
        workload(9, ROOT "/target/release/admissions.json", S_IRUSR);
        workload(10, ROOT "/target/debug/examples/desktop-link", S_IXUSR);
        workload(11, ROOT "/tests/netlab/workloads/desktops.py", S_IRUSR);
#define PACKAGE(n, name) workload(n, ROOT "/applications/fixtures/" name ".tnapp", S_IRUSR)
        PACKAGE(12, "sidebar");
        PACKAGE(13, "shortcuts");
        PACKAGE(14, "notes");
        PACKAGE(15, "resources");
        PACKAGE(16, "publisher");
        PACKAGE(17, "reader");
        PACKAGE(18, "gazette");
        PACKAGE(19, "chat");
#undef PACKAGE
    } else if (!strcmp(argv[1], "quic")) {
        workload(4, ROOT "/target/debug/examples/direct-link", S_IXUSR);
    } else if (!strcmp(argv[1], "screen-a") || !strcmp(argv[1], "screen-b")
               || !strcmp(argv[1], "screen-exit") || !strcmp(argv[1], "capacity") || !strcmp(argv[1], "race")) {
        workload(4, ROOT "/target/debug/examples/workshop-screen", S_IXUSR);
        workload(5, ROOT "/tests/media/webm.py", S_IRUSR);
    } else if (!strcmp(argv[1], "note")) {
        workload(4, ROOT "/target/debug/acceptance/tn", S_IXUSR);
        workload(5, ROOT "/target/debug/acceptance/tn-node", S_IXUSR);
        workload(6, ROOT "/target/debug/acceptance/tn-agent", S_IXUSR);
        workload(7, ROOT "/target/debug/acceptance/note-reader", S_IXUSR);
        workload(8, ROOT "/tests/netlab/workloads/note.py", S_IRUSR);
        workload(9, ROOT "/target/debug/acceptance/manifest.json", S_IRUSR);
    } else if (!strcmp(argv[1], "relay") || !strcmp(argv[1], "console")) {
        workload(4, ROOT "/target/debug/tn", S_IXUSR);
        workload(5, ROOT "/target/debug/tn-node", S_IXUSR);
        workload(6, ROOT "/target/debug/tn-agent", S_IXUSR);
        workload(7, ROOT "/target/debug/examples/note-reader", S_IXUSR);
        workload(8, ROOT "/tests/netlab/workloads/note.py", S_IRUSR);
        workload(9, ROOT "/target/debug/examples/live-relay", S_IXUSR);
    }
    char *args[] = {
        "/usr/bin/unshare", "--user", "--map-root-user", "--net", "--pid",
        "--fork", "--kill-child", "--mount-proc", "--",
        "/usr/bin/python3", "-ISB", "-c", supervisor, machine, wire,
        argv[1], argc == 3 ? argv[2] : "veth", NULL
    };
    char *env[] = {"PATH=/usr/bin:/usr/sbin", "LANG=C.UTF-8", NULL};
    execve(args[0], args, env);
    err(1, "starting private network lab");
}
