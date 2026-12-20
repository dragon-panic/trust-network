"""Two-port userspace cable. Only the supervisor passes device descriptors."""
import errno
import os
import select
import sys

a, b = map(int, sys.argv[1:])
peer = {a: b, b: a}
enabled = True
while True:
    ready, _, _ = select.select([0, a, b], [], [])
    for fd in ready:
        if fd == 0:
            cmd = os.read(0, 1)
            if not cmd:
                sys.exit()
            enabled = cmd == b"1"
            os.write(1, cmd)
            continue
        try:
            packet = os.read(fd, 65536)
            if not packet:
                raise RuntimeError("device closed")
            if enabled and os.write(peer[fd], packet) != len(packet):
                raise RuntimeError("short packet")
        except OSError as error:
            # Congestion and a disabled peer drop a packet. Never queue without limit.
            if error.errno not in (errno.EAGAIN, errno.ENOBUFS, errno.EIO):
                raise
