"""Check actual Linux read events, including on noatime filesystems."""
from contextlib import contextmanager
import ctypes
import os
import select


@contextmanager
def watch_reads(path):
    libc = ctypes.CDLL(None, use_errno=True)
    fd = libc.inotify_init1(os.O_CLOEXEC)
    assert fd >= 0, ctypes.get_errno()
    try:
        # IN_ACCESS only. Inspecting file metadata should not trip the watch.
        assert libc.inotify_add_watch(fd, os.fsencode(path), 1) >= 0, ctypes.get_errno()
        yield lambda: bool(select.select([fd], [], [], 0)[0])
    finally:
        os.close(fd)
