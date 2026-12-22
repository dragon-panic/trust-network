"""Shared terminal and child-process checks for the virtual device trials."""
import os
from pathlib import Path
import select
import sys
import time

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "applications/tn-app/tests"))
from terminal import Terminal
if __package__:
    from .reads import watch_reads
else:
    from reads import watch_reads

# A mistakenly installed desktop build must refuse these dummy devices.
os.environ.update(SDL_VIDEO_DRIVER="dummy", SDL_AUDIO_DRIVER="dummy")


def until(child, text, timeout=5):
    deadline = time.monotonic() + timeout
    result = b""
    while text not in result:
        left = deadline - time.monotonic()
        assert left > 0 and select.select([child.stdout], [], [], left)[0], (text, result)
        part = os.read(child.stdout.fileno(), 4096)
        assert part, (child.poll(), result)
        result += part
    return result


def frame(term, keys, status):
    for _ in range(6):
        shown = term.frame(keys)
        if status in shown:
            return shown
        keys = None
    raise AssertionError((status, shown))


def children(pid):
    return Path(f"/proc/{pid}/task/{pid}/children").read_text().split()
