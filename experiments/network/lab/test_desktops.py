#!/usr/bin/env python3
"""Exercise the real tmux shortcuts against a pipe-only stand-in for the veth lab.

Run with ~/.local/bin/tn-ipc-test experiment experiments/network/lab/test_desktops.py
"""
import base64
import json
import os
from pathlib import Path
import pty
import select
import signal
import sys
import tempfile
import termios
import time


HERE = Path(__file__).resolve()
ROOT = HERE.parents[3]
HOME = json.loads((ROOT / "interop/publications.json").read_text())["home"]
SUBJECT = HOME.split("/")[3]
# Distinguish the value returned by the terminal from any lab shortcut.
COPIED = HOME.replace(SUBJECT, "2" + SUBJECT[1:]).encode()
PEOPLE = {
    "Mira": {"home": HOME, "reading": "Mira-reading", "directory": "Mira-directory"},
    "Jo": {"home": HOME.replace(SUBJECT, "1" + SUBJECT[1:]),
           "reading": SUBJECT, "directory": HOME.split("/")[2]},
    # Also test a synthetic 200-byte payload beside the 205-byte canonical URI.
    "Lee": {"home": HOME.replace(SUBJECT, SUBJECT[5:]),
            "reading": "Lee-reading", "directory": "Lee-directory"},
}


def backend():
    print(json.dumps({"event": "desktops", "people": PEOPLE}), flush=True)
    with (Path.home() / "keys").open("ab", buffering=0) as log:
        for line in sys.stdin:
            verb, name, *args = json.loads(line)
            if verb == "resize":
                text = f"{name} ready".encode()
            elif name == "Mira":
                assert verb == "input" and base64.b64decode(args[0], validate=True) == b"\x19"
                text = b"\033]52;c;" + base64.b64encode(COPIED) + b"\007 Copied!"
            else:
                assert (verb, name) == ("input", "Jo")
                log.write(base64.b64decode(args[0], validate=True))
                text = f" received-{log.tell()}!".encode()
            print(json.dumps({"event": "output", "name": name,
                              "data": base64.b64encode(text).decode()}), flush=True)


def expect(fd, marker):
    deadline = time.monotonic() + 5
    screen = b""
    while marker not in screen:
        if not select.select([fd], [], [], max(0, deadline - time.monotonic()))[0]:
            raise TimeoutError(f"waiting for {marker!r} with screen ending in {screen[-400:]!r}")
        screen += os.read(fd, 8192)
    assert b"\033]52;" not in screen, "lab copy reached the outer terminal"


def check(work):
    launcher = work / ".local/bin/tn-net-test"
    launcher.parent.mkdir(parents=True)
    launcher.symlink_to(HERE)
    pid, fd = pty.fork()
    if not pid:
        termios.tcsetwinsize(0, (30, 120))
        os.environ.update(HOME=str(work), TERM="xterm-256color")
        os.chdir(work)
        os.execl(ROOT / "tests/netlab/desktops", "desktops", "--installed")
    try:
        expect(fd, b"Mira ready")
        os.write(fd, b"\x19")
        expect(fd, b"Copied!")
        os.write(fd, b"\x024")
        expect(fd, b"same link to see both posts")
        os.write(fd, b"\x022")
        expect(fd, b"Jo ready")
        os.write(fd, b"\x02]")
        expected = b"\033[200~" + COPIED + b"\033[201~"
        expect(fd, f"received-{len(expected)}!".encode())
        assert (work / "keys").read_bytes() == expected
        pastes = {"M": PEOPLE["Mira"]["home"], "J": PEOPLE["Jo"]["home"],
                  "L": PEOPLE["Lee"]["home"], "R": PEOPLE["Jo"]["reading"],
                  "D": PEOPLE["Jo"]["directory"]}
        # Copy Jo from the first line using vi copy mode. A tmux paste must
        # arrive as one text edit, never as approval keys.
        os.write(fd, b"\x02[0 l\r\x02]")
        expected += b"\033[200~Jo\033[201~"
        expect(fd, f"received-{len(expected)}!".encode())
        assert (work / "keys").read_bytes() == expected
        for key in "MJLRDEH":
            # E asks the backend to resolve Jo's latest exact edition.
            expected += (b"\x1b[21~" if key == "H" else b"\x07" if key == "E" else
                         b"\033[200~" + pastes[key].encode() + b"\033[201~")
            os.write(fd, b"\x02" + key.encode())
            expect(fd, f"received-{len(expected)}!".encode())
            assert (work / "keys").read_bytes() == expected, key
        # Ctrl-L belongs to the desktop. Only the prefixed L pastes Lee's link.
        os.write(fd, b"\x0c")
        expected += b"\x0c"
        expect(fd, f"received-{len(expected)}!".encode())
        assert (work / "keys").read_bytes() == expected
        os.write(fd, b"\x02q")
        with os.fdopen(os.pidfd_open(pid)) as child:
            if not select.select([child], [], [], 5)[0]:
                raise TimeoutError("desktops failed to exit")
    except BaseException:
        os.kill(pid, signal.SIGTERM)
        raise
    finally:
        status = os.waitpid(pid, 0)[1]
        os.close(fd)
    assert status == 0, status
    print("Verified private Ctrl-Y transfer to Jo, Ctrl-L, Help, shortcuts and copy mode")


if __name__ == "__main__":
    if sys.argv[1:] == ["desktops", "veth"]:
        backend()
    else:
        with tempfile.TemporaryDirectory() as work:
            check(Path(work))
