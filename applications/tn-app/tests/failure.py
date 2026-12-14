#!/usr/bin/python3
"""Run the real host against a disposable sibling that fails on cue."""
import json
import os
from pathlib import Path
import shutil
import signal
import struct
import subprocess
import sys
import tempfile
import time


def stand_in():
    here = Path(__file__).parent
    (here / "pid").write_text(str(os.getpid()))
    fault = (here / "fault").read_text()
    (here / "fault").write_text("ok")
    if fault == "startup":
        time.sleep(30)
    os.write(1, b"TNA1")
    source = sys.stdin.buffer
    while header := source.read(4):
        previous, event = json.loads(source.read(int.from_bytes(header, "little")))
        item = None
        if "Open" in event:
            rows, heading = event["Open"]
            view = dict(rows=rows, heading=heading, button=[10, "Play selected"], selected=1)
            if fault == "blocked":
                # Ensure the next request exceeds even a large pipe buffer.
                view["heading"] = "\x01" * 40000
        else:
            view = previous
            if "Select" in event:
                view["selected"] = event["Select"]
            if "Activate" in event:
                item = view["rows"][view["selected"] - 1]["item"]
                if fault == "partial":
                    os.write(1, b"\x20\0\0\0{")
                    time.sleep(30)
                if fault == "oversize":
                    os.write(1, b"\xff" * 4)
                    time.sleep(30)
                if fault == "drip":
                    for byte in b"\x64\0\0\0" + b" " * 100:
                        os.write(1, bytes([byte]))
                        time.sleep(.10)
                if fault == "extra":
                    os.write(1, b"\x04\0\0\0null" * 2)
                    time.sleep(30)
                if fault == "duplicate":
                    view["rows"][1] = view["rows"][0]
                if fault == "text":
                    view["heading"] = "a" * 65536
                if fault == "malformed":
                    os.write(1, b"\x06\0\0\0SECRET")
                    time.sleep(30)
                if fault == "crash":
                    sys.exit(1)
            if "Playback" in event and fault == "feedback":
                sys.exit(1)
        data = json.dumps(dict(view=view, present=item)).encode()
        sys.stdout.buffer.write(struct.pack("<I", len(data)) + data)
        sys.stdout.buffer.flush()
        if fault == "blocked":
            time.sleep(30)


if Path(__file__).name == "tn-worker":
    stand_in()
    sys.exit()

from terminal import Terminal

with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    host = root / "tn-app"
    worker = root / "tn-worker"
    shutil.copy(sys.argv[1], host)
    shutil.copy(__file__, worker)
    worker.chmod(0o700)
    args = [host, "--component"]

    def run(fault, commands):
        (root / "fault").write_text(fault)
        result = subprocess.run([*args, "--line"], input=commands, capture_output=True, timeout=4)
        assert not Path("/proc", (root / "pid").read_text()).exists()
        return result

    failed = run("startup", b"quit\n")
    assert failed.returncode and not failed.stdout
    for fault in ("partial", "drip", "oversize", "extra", "duplicate", "text", "crash", "malformed",
                  "blocked", "feedback"):
        starts = int(fault == "feedback")
        count = f"Starts {starts}"
        commands = b"play\nyes\nyes\nswitch\nrefresh\nyes\nplay\nyes\nquit\n"
        result = run(fault, commands)
        text = result.stdout.decode()
        assert not result.returncode and not result.stderr and "SECRET" not in text
        assert "Application stopped    " + count in text and "Bird calls" not in text
        assert "Choose Play first    " + count in text
        assert text.endswith(f"Simulation closed    Starts {starts + 1}\n")

        (root / "fault").write_text(fault)
        with Terminal(*args) as terminal:
            terminal.frame(None, "Starts 0")
            pid = int((root / "pid").read_text())
            if fault == "feedback":
                terminal.frame(b"\r", "Host approval")
            stopped = terminal.frame(b"y" if starts else b"\r", "Application stopped",
                                     "r restart", "Night screening", count)
            assert not Path(f"/proc/{pid}").exists()
            assert "Host approval" not in stopped and "Playing" not in stopped
            terminal.frame(b"y", "Application stopped", count)
            terminal.frame(b"r", "New source revision", count)
            terminal.frame(b"y", "Choose Play first", count)
            terminal.frame(b"\r", "Host approval")
            terminal.frame(b"y", "Playing", f"Starts {starts + 1}")
            terminal.exit(b"q")

    for playing in (False, True):
        with Terminal(*args) as first:
            first.frame(None, "Library")
            pid = int((root / "pid").read_text())
            first.frame(b"2", "The ferry")
            first.frame(b"\r", "Host approval")
            if playing:
                first.frame(b"y", "Playing")
            with Terminal(*args) as second:
                second.frame(None, "Library")
                os.kill(pid, signal.SIGKILL)
                first.frame(None, "Application stopped", "> 2  The ferry", f"Starts {int(playing)}")
                first.frame(b"y", "Application stopped", f"Starts {int(playing)}")
                first.exit(b"q")
                second.frame(b"\r", "Host approval")
                second.frame(b"y", "Playing", "Starts 1")
                second.exit(b"q")
