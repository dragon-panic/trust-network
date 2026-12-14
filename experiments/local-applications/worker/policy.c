// Linux trial for the synchronous workers. Install after native startup
// and before reading any input. Failure is terminal.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <seccomp.h>
#include <signal.h>
#include <sys/mman.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/stat.h>
#include <unistd.h>

static int limit(int resource, rlim_t value) {
    struct rlimit bound = {value, value};
    return setrlimit(resource, &bound);
}

static int pipe_fd(int fd) {
    struct stat info;
    return fstat(fd, &info) == 0 && S_ISFIFO(info.st_mode);
}

int tn_restrict_worker(void) {
#ifdef TN_MEDIA
    // If the presenter is forcibly terminated, a stalled decoder may never
    // notice a broken pipe on its own.
    pid_t parent = getppid();
    if (prctl(PR_SET_PDEATHSIG, SIGKILL) || getppid() != parent)
        return -1;
    // Move the dedicated PCM pipe away from stderr before any media work.
    if (!pipe_fd(2) || dup3(2, 3, O_CLOEXEC) < 0 || close(2))
        return -1;
    const int first_unused = 4;
#else
    const int first_unused = 2;
#endif
    if (!pipe_fd(0) || !pipe_fd(1) || setsid() < 0 ||
        close_range(first_unused, ~0U, 0) || chdir("/") ||
        prctl(PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) ||
        prctl(PR_SET_DUMPABLE, 0, 0, 0, 0) ||
        limit(RLIMIT_CORE, 0) || limit(RLIMIT_FSIZE, 0) ||
        limit(RLIMIT_CPU, 10) || limit(RLIMIT_AS, 256 * 1024 * 1024))
        return -1;

    scmp_filter_ctx policy = seccomp_init(SCMP_ACT_ERRNO(EPERM));
    if (!policy || seccomp_attr_set(policy, SCMP_FLTATR_CTL_TSYNC, 1))
        return -1;
    const int local[] = {
        SCMP_SYS(brk), SCMP_SYS(munmap), SCMP_SYS(madvise),
        SCMP_SYS(futex), SCMP_SYS(getrandom), SCMP_SYS(clock_gettime),
        SCMP_SYS(rt_sigaction), SCMP_SYS(rt_sigprocmask),
        SCMP_SYS(rt_sigreturn), SCMP_SYS(sigaltstack),
        SCMP_SYS(exit), SCMP_SYS(exit_group)
    };
    for (size_t i = 0; i < sizeof local / sizeof *local; ++i)
        if (seccomp_rule_add(policy, SCMP_ACT_ALLOW, local[i], 0))
            return -1;

#ifdef TN_MEDIA
    if (seccomp_rule_add(policy, SCMP_ACT_ALLOW, SCMP_SYS(write), 1,
                         SCMP_A0(SCMP_CMP_EQ, 3)))
        return -1;
#endif
    // No descriptor creation. Memory comes from anonymous mappings.
    if (seccomp_rule_add(policy, SCMP_ACT_ALLOW, SCMP_SYS(read), 1,
                         SCMP_A0(SCMP_CMP_EQ, 0)) ||
        seccomp_rule_add(policy, SCMP_ACT_ALLOW, SCMP_SYS(write), 1,
                         SCMP_A0(SCMP_CMP_EQ, 1)) ||
        seccomp_rule_add(policy, SCMP_ACT_ALLOW, SCMP_SYS(mmap), 2,
                         SCMP_A2(SCMP_CMP_MASKED_EQ, PROT_EXEC, 0),
                         SCMP_A3(SCMP_CMP_MASKED_EQ, MAP_ANONYMOUS, MAP_ANONYMOUS)))
        return -1;
    const int modes[] = {
        PROT_NONE, PROT_READ, PROT_READ | PROT_WRITE,
#ifndef TN_MEDIA
        // Only Cranelift needs to publish completed code pages.
        PROT_READ | PROT_EXEC,
#endif
    };
    for (size_t i = 0; i < sizeof modes / sizeof *modes; ++i)
        if (seccomp_rule_add(policy, SCMP_ACT_ALLOW, SCMP_SYS(mprotect), 1,
                             SCMP_A2(SCMP_CMP_EQ, modes[i])))
            return -1;
    if (seccomp_load(policy))
        return -1;
    seccomp_release(policy);
    return 0;
}
