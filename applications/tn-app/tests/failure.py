#!/usr/bin/python3
"""Fail a disposable worker during startup, a request, approval or feedback."""
import fcntl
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
    source = sys.stdin.buffer
    if (here / "fault").read_text() == "marker":
        os.write(1, b"TNA1")
        if source.read(1):
            (here / "leaked").touch()
        return
    os.write(1, b"TNR2")
    data = source.read(int.from_bytes(source.read(4), "little"))
    manifest = json.loads(data[68:68+int.from_bytes(data[64:68], "little")])
    nav = manifest["app"] == "Sidebar"
    fault = "ok"
    if not nav:
        assert manifest["app"] == "Player"
        (here / "pid").write_text(str(os.getpid()))
        fault = (here / "fault").read_text()
        (here / "fault").write_text("ok")
    if fault == "startup":
        time.sleep(30)
    if fault == "blocked":
        fcntl.fcntl(0, fcntl.F_SETPIPE_SZ, 4096)
    os.write(1, b"TNA1")
    while header := source.read(4):
        _, event = json.loads(source.read(int.from_bytes(header, "little")))
        proposal = None
        controls = [dict(Button=[1, "Player" if nav else "Browse recordings"])]
        state = []
        if "Open" in event:
            if fault == "blocked":
                state = [255] * 16384
            if fault == "open":
                proposal = "Recordings"
        elif "Activate" in event:
            proposal = {"Navigate": 1} if nav else "Recordings"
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
                controls *= 2
            if fault == "text":
                controls.append(dict(Label="a" * 65536))
            if fault == "malformed":
                os.write(1, b"\x06\0\0\0SECRET")
                time.sleep(30)
            if fault == "crash":
                sys.exit(1)
            if fault == "forged":
                proposal = dict(Present=dict(token=22, schema="video/webm"))
        elif "Reply" in event:
            if fault == "feedback":
                sys.exit(1)
            if fault == "feedback-effect":
                proposal = "Recordings"
            if not nav:
                controls.append(dict(Label="Recovered recording list"))
        data = json.dumps(dict(Ok=dict(state=state, controls=controls, proposal=proposal))).encode()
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
    app = Path(__file__).resolve().parents[1]
    shutil.copy(app / "linux/reviewed.json", root / "admissions.json")
    (root / "admissions.json").chmod(0o444)
    film = root / "film"
    film.touch()
    args = [host, "--packages", app.parents[1] / "experiments/local-applications/fixtures",
            "--shortcut", "Player", "--profile", root / "profile", "--film", film, "4"]

    def run(fault, commands):
        (root / "fault").write_text(fault)
        result = subprocess.run([*args, "--line"], input=commands, capture_output=True, timeout=6)
        assert not result.returncode and not result.stderr and b"SECRET" not in result.stdout, result
        if fault != "marker":
            assert not Path("/proc", (root / "pid").read_text()).exists()
        return result.stdout

    assert b"Home failed" in run("marker", b"quit\n") and not (root / "leaked").exists()
    for fault in ("startup", "open"):
        assert b"Package or restricted worker unavailable" in run(fault, b"enter\nquit\n")
    out = run("forged", b"enter\nenter\nyes\nquit\n")
    assert b"Host approval" not in out and b"Unavailable" in out
    for fault in ("partial", "drip", "oversize", "extra", "duplicate", "text", "crash",
                  "malformed", "blocked", "feedback", "feedback-effect"):
        feedback = fault.startswith("feedback")
        out = run(fault, b"enter\nenter\nyes\nyes\nenter\nenter\nyes\nquit\n")
        assert b"Worker lost" in out and b"Recovered recording list" in out, out
        assert out.count(b"Host approval") == 1 + feedback
        (root / "fault").write_text(fault)
        with Terminal(*args) as terminal:
            terminal.frame(None, "> Player")
            terminal.frame(b"\r", "Browse recordings")
            pid = int((root / "pid").read_text())
            if feedback:
                terminal.frame(b"\r", "Host approval")
            stopped = terminal.frame(b"y" if feedback else b"\r", "Worker lost")
            assert not Path(f"/proc/{pid}").exists()
            assert "Host approval" not in stopped and "SECRET" not in stopped
            terminal.frame(b"y", "> Player")
            terminal.frame(b"\r", "Browse recordings")
            terminal.frame(b"\r", "Host approval")
            terminal.frame(b"y", "Recovered recording list")
            terminal.exit(b"\x04")

    with Terminal(*args) as first:
        first.frame(None, "> Player")
        first.frame(b"\r", "Browse recordings")
        first.frame(b"\r", "Host approval")
        pid = int((root / "pid").read_text())
        with Terminal(*args[:-4], root / "second", *args[-3:]) as second:
            second.frame(None, "> Player")
            second.frame(b"\r", "Browse recordings")
            second.frame(b"\r", "Host approval")
            os.kill(pid, signal.SIGKILL)
            first.frame(None, "Worker lost")
            first.frame(b"y", "> Player")
            first.exit(b"\x04")
            second.frame(b"y", "Recovered recording list")
            second.exit(b"\x04")
