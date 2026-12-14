"""Drive a signed component, real decoder and SDL test devices from both terminals."""
import os
from pathlib import Path
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target/tn-media/release"
sys.path.insert(0, str(ROOT / "applications/tn-app/tests"))
from terminal import Terminal
if __package__:
    from .reads import watch_reads
else:
    from reads import watch_reads

# A mistakenly installed desktop build must refuse these dummy devices.
os.environ.update(SDL_VIDEO_DRIVER="dummy", SDL_AUDIO_DRIVER="dummy")


def until(child, text):
    deadline = time.monotonic() + 5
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


def run(args, movie):
    with watch_reads(movie) as read, subprocess.Popen([*args, "--line"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE, bufsize=0) as child:
        try:
            first = until(child, b"Ready    Starts 0")
            assert b"Playback" in first and str(movie).encode() not in first
            child.stdin.write(b"select 2\nplay\nno\n")
            assert b"Play local item 2?" in until(child, b"Denied    Starts 0")
            assert not read()
            child.stdin.write(b"play\nyes\n")
            until(child, b"Playing 00:00 / 00:04    Starts 1")
            assert read()
            child.stdin.write(b"pause\n")
            until(child, b"Paused 00:00")
            child.stdin.write(b"resume\n")
            until(child, b"Playing 00:00")
            child.stdin.write(b"seek 2\n")
            until(child, b"Playing 00:02 / 00:04    Starts 1")
            assert b"> 2  Local film 2" in until(child, b"Ended    Starts 1")
            child.stdin.write(b"play\nyes\n")
            until(child, b"Playing 00:00 / 00:04    Starts 2")
            child.stdin.write(b"stop\n")
            until(child, b"Stopped    Starts 2")
            child.stdin.write(b"quit\n")
            assert child.wait(timeout=2) == 0
        finally:
            child.kill()

    with Terminal(*args) as term:
        term.frame(None, "List | Test key", "Starts 0")
        worker, = children(term.child.pid)
        term.frame(b"2", "Local film 2")
        term.frame(b"\r", "Host approval")
        frame(term, b"y", "Playing 00:00")
        frame(term, b" ", "Paused 00:00")
        frame(term, b" ", "Playing 00:00")
        frame(term, b"\x1b[C", "Playing 00:02")
        assert "> 2  Local film 2" in frame(term, b"s", "Stopped")
        term.frame(b"\r", "Host approval")
        frame(term, b"y", "Playing 00:00")
        presenter, = set(children(term.child.pid)) - {worker}
        decoder, = children(presenter)
        os.kill(int(worker), signal.SIGKILL)
        frame(term, None, "Application stopped")
        for pid in [worker, presenter, decoder]:
            assert not Path("/proc", pid).exists()
        term.frame(b"r", "Reopened local list")
        term.frame(b"y", "Choose Play first", "Starts 2")
        term.frame(b"\r", "Host approval")
        frame(term, b"y", "Playing 00:00")
        term.exit(b"q")

    with Terminal(*args) as term:
        term.frame(None, "Starts 0")
        term.frame(b"\r", "Host approval")
        replacement = movie.with_suffix(".new")
        shutil.copy(movie, replacement)
        replacement.replace(movie)
        with watch_reads(movie) as read:
            assert "Starts 0" in frame(term, b"y", "Playback unavailable")
            assert not read()
        term.exit(b"q")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        subprocess.run(["sh", ROOT / "experiments/kerux/kerux-fixture.sh", root / "film"], check=True)
        movie = root / "film/film.webm"
        files = ["--file", movie, "4"] * 2
        run([BIN / "tn-app", "--signed", HERE.parent / "fixtures/list.tnapp", *files], movie)
        print("Line and keyboard playback, seek, revision check, worker loss and restart passed")
