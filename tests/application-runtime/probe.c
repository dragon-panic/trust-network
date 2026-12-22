// Stand-in for a compromised engine. Exercise exactly the policy linked
// into the worker. The surrounding test sandbox already denies IP sockets.
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>

int tn_restrict_worker(void);

#define DENIED(call) do { if ((call) != -1 || errno != EPERM) return __LINE__; } while (0)

int main(int argc, char **argv) {
    if (argc != 3)
        return 1;
    int inherited = atoi(argv[2]);
    char byte;
    int file = open(argv[1], O_RDONLY);
    int sock = socket(AF_UNIX, SOCK_STREAM, 0);
    if (inherited < 3 || read(inherited, &byte, 1) != 1 || byte != 'A' ||
        file < 0 || sock < 0)
        return 2;
    close(file);
    close(sock);
    pid_t pid = fork();
    if (pid == 0)
        _exit(0);
    if (pid < 0 || waitpid(pid, NULL, 0) != pid)
        return 3;

    if (tn_restrict_worker())
        return 4;
    DENIED(open(argv[1], O_RDONLY));
    DENIED(open("/proc/self/maps", O_RDONLY));
    DENIED(open("/dev/tty", O_RDONLY));
    DENIED(read(inherited, &byte, 1));
    DENIED(write(2, "test", 4));
    DENIED(socket(AF_UNIX, SOCK_STREAM, 0));
    DENIED(socket(AF_INET, SOCK_STREAM, 0));
    DENIED(socket(AF_INET6, SOCK_STREAM, 0));
    DENIED(dup(1));
    DENIED(fork());
    char *args[] = {"/usr/bin/true", NULL};
    DENIED(execve(args[0], args, args + 1));
#ifdef TN_MEDIA
    void *page = mmap(NULL, 4096, PROT_READ | PROT_WRITE,
                      MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (page == MAP_FAILED || write(3, "pcm", 3) != 3)
        return __LINE__;
    DENIED(mprotect(page, 4096, PROT_READ | PROT_EXEC));
    if (mmap(NULL, 4096, PROT_READ | PROT_EXEC, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0)
        != MAP_FAILED || errno != EPERM)
        return __LINE__;
#endif
    void *large = mmap(NULL, 300 * 1024 * 1024, PROT_READ | PROT_WRITE,
                       MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (large != MAP_FAILED || errno != ENOMEM)
        return 5;
    if (read(0, &byte, 1) != 1 || byte != 'B')
        return 6;
    return write(1, "confined", 8) != 8;
}
