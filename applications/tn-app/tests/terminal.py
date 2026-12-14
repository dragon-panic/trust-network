"""Exercise the real keyboard loop on a Linux pseudo-terminal."""
import os
import pty
import re
import select
import subprocess
import sys
import termios
import time


class Terminal:
    def __init__(self, *args):
        self.args = args or sys.argv[1:]

    def __enter__(self):
        self.master, self.slave = pty.openpty()
        self.saved = termios.tcgetattr(self.slave)
        self.resize(16, 80)
        self.child = subprocess.Popen([*self.args, "--tui"], stdin=self.slave,
                                      stdout=self.slave, stderr=self.slave)
        self.buf = b""
        return self

    def __exit__(self, *_):
        self.child.kill()
        self.child.wait()
        os.close(self.master)
        os.close(self.slave)

    def resize(self, rows, columns):
        termios.tcsetwinsize(self.slave, (rows, columns))
        self.rows = rows

    def through(self, marker):
        end = time.monotonic() + 5
        while marker not in self.buf:
            left = end - time.monotonic()
            if left <= 0 or not select.select([self.master], [], [], left)[0]:
                raise AssertionError((marker, self.buf, self.child.poll()))
            self.buf += os.read(self.master, 8192)
        result, _, self.buf = self.buf.partition(marker)
        return result

    def frame(self, keys, *expected):
        if keys:
            os.write(self.master, keys)
        raw = self.through(f"\x1b[{self.rows};1H".encode()) + self.through(b"\x1b[0m")
        text = re.sub(rb"\x1b\[[?;0-9]*[A-Za-z]", b" ", raw).decode()
        mode = "Playback" if "--file" in self.args or "--source" in self.args else "Simulation"
        assert mode in text and all(part in text for part in expected), text
        return text

    def exit(self, key):
        os.write(self.master, key)
        self.through(b"\x1b[?25h\x1b[?1049l")
        assert self.child.wait(timeout=5) == 0
        assert termios.tcgetattr(self.slave) == self.saved


if __name__ == "__main__":
    with Terminal() as t:
        t.frame(None, "Wasm fixture" if "--component" in sys.argv else "Local fixture", "Starts 0")
        assert not termios.tcgetattr(t.slave)[3] & (termios.ECHO | termios.ICANON)
        t.frame(b"\x1b[B", "> 2  The ferry")
        t.frame(b"\x0c", "> 2  The ferry", "Starts 0")
        t.resize(9, 26)
        t.frame(None, "> 2  The ferry", "Starts 0")
        t.frame(b"?", "Unknown command")
        assert "The ferry" not in t.frame(b"\r", "Play local item 2?", "Starts 0")
        t.frame(b"n", "Denied", "Starts 0")
        t.frame(b"y", "Choose Play first", "Starts 0")
        t.frame(b"u", "Unavailable")
        t.frame(b"\r", "Unavailable", "Starts 0")
        t.frame(b"u", "Presenter ready")
        t.frame(b"y", "Starts 0")
        t.frame(b"\r", "Play local item 2?")
        t.frame(b"r", "New source revision")
        t.frame(b"y", "Choose Play first", "Starts 0")
        t.resize(15, 90)
        t.frame(None, "Starts 0")
        t.frame(b"2", "> 2  The ferry")
        t.frame(b"\r", "Play local item 2?")
        t.frame(b"y", "Playing 00:00 / 04:00", "Starts 1")
        t.frame(None, "Playing 00:01 / 04:00")
        t.frame(b" ", "Paused 00:01", "Starts 1")
        t.frame(b" ", "Playing 00:01", "Starts 1")
        t.frame(b"\x1b", "Stopped", "> 2  The ferry", "Starts 1")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Playing", "Starts 2")
        assert "Playing" not in t.frame(b"\t", "Bird calls", "Ready", "Starts 2")
        t.frame(b"3", "> 3  Wood thrush")
        t.frame(b"\r", "Play local item 3?")
        t.frame(b"y", "Playing 00:00 / 00:15", "Starts 3")
        t.exit(b"\x1b[21~")

    for key in (b"q", b"\x03", b"\x04"):
        with Terminal() as t:
            t.frame(None, "Library")
            t.frame(b"\r", "Host approval")
            t.exit(key)

    # There is no visible approval at this size. A blind 'y' must have no effect.
    with Terminal() as t:
        t.frame(None, "Library")
        t.frame(b"\r", "Host approval")
        t.resize(6, 25)
        t.through(b"26x9")
        os.write(t.master, b"y")
        t.resize(12, 70)
        t.frame(None, "Host approval", "Starts 0")
        t.exit(b"q")

    # Lose the output terminal while raw input is still live on a separate fd.
    master, slave = pty.openpty()
    display, output = pty.openpty()
    try:
        saved = termios.tcgetattr(slave)
        termios.tcsetwinsize(output, (12, 80))
        child = subprocess.Popen([*sys.argv[1:], "--tui"], stdin=slave, stdout=output,
                                 stderr=subprocess.PIPE)
        try:
            assert select.select([display], [], [], 5)[0]
            os.close(display)
            assert child.wait(timeout=5) != 0
            assert termios.tcgetattr(slave) == saved
        finally:
            child.kill()
            child.wait()
    finally:
        for fd in (master, slave, output):
            os.close(fd)
