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
    def __init__(self, *args, pass_fds=(), size=(16, 80)):
        self.args = args or sys.argv[1:]
        self.pass_fds = pass_fds
        self.size = size

    def __enter__(self):
        self.master, self.slave = pty.openpty()
        self.saved = termios.tcgetattr(self.slave)
        self.resize(*self.size)
        self.child = subprocess.Popen([*self.args, "--tui"], stdin=self.slave,
                                      stdout=self.slave, stderr=self.slave, pass_fds=self.pass_fds)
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
        mode = "Simulation"
        if self.args[1:2] == ("a2ui",):
            mode = "Local"
        elif "--demo" not in self.args:
            mode = "Network" if "--network" in self.args else "Private"
        assert mode in text and all(part in text for part in expected), text
        return text

    def exit(self, key):
        os.write(self.master, key)
        self.through(b"\x1b[?25h\x1b[?1049l")
        assert self.child.wait(timeout=5) == 0
        assert termios.tcgetattr(self.slave) == self.saved


if __name__ == "__main__":
    args = [*sys.argv[1:], "--demo"]
    for key in (b"\x03", b"\x04"):
        with Terminal(*args) as t:
            t.frame(None, "> Personal")
            assert not termios.tcgetattr(t.slave)[3] & (termios.ECHO | termios.ICANON)
            t.frame(b"\r", "> Resources")
            t.frame(b"\r", "> Friday note")
            t.frame(b"\r", "Host approval")
            t.exit(key)

    # Lose the output terminal while raw input is still live on a separate fd.
    master, slave = pty.openpty()
    display, output = pty.openpty()
    try:
        saved = termios.tcgetattr(slave)
        termios.tcsetwinsize(output, (12, 80))
        child = subprocess.Popen([*args, "--tui"], stdin=slave, stdout=output,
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
