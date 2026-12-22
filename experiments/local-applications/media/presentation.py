#!/usr/bin/python3
"""Unattended presentation with SDL virtual devices and controlled decoder failures."""
from pathlib import Path
import os
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time

def stand_in():
    root = Path(__file__).parent
    fault = (root / "fault").read_text()
    (root / "pid").write_text(str(os.getpid()))
    if fault == "policy":
        sys.exit(1)
    os.write(1, b"TND1")
    if fault == "hang":
        time.sleep(30)
    if fault == "crash":
        sys.exit(1)
    if fault == "partial":
        os.write(1, bytes(200))
        sys.exit(0)
    for index in range(26):
        stamp = (index * 40).to_bytes(4, "little")
        sys.stdout.buffer.write(stamp + bytes(86400))
        sys.stdout.buffer.flush()
        os.write(2, (stamp if fault != "clock" else b"BAD!") + bytes(3840))
    sys.exit(0)


if Path(__file__).name == "tn-decode":
    stand_in()


sys.dont_write_bytecode = True
from reads import watch_reads

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target/tn-media/release"


def line(child):
    assert select.select([child.stdout], [], [], 4)[0], "missing host report"
    return child.stdout.readline().strip()


def start(exe, path, seconds=4):
    return subprocess.Popen([exe, path, str(seconds)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.DEVNULL, bufsize=0, cwd=path.parent,
                            env={"SDL_VIDEO_DRIVER":"dummy","SDL_AUDIO_DRIVER":"dummy"})


def trial(exe, path):
    with start(exe, path) as child:
        assert line(child) == b"READY"
        begin = time.monotonic()
        child.stdin.write(b"g")
        assert line(child) == b"PLAYING 0"
        child.stdin.write(b"p")
        assert line(child) == b"PAUSED 0"
        assert not select.select([child.stdout], [], [], 1.2)[0]
        child.stdin.write(b"r")
        assert line(child) == b"PLAYING 0"
        for sec in range(1, 4):
            assert line(child) == f"PLAYING {sec}".encode()
        assert line(child) == b"ENDED" and child.wait(timeout=1) == 0
        elapsed = time.monotonic() - begin
        assert 4.7 < elapsed < 6.5, elapsed
        print(f"Four seconds of playback and 1.2 s paused took {elapsed:.3f} s")


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    subprocess.run(["sh", ROOT / "experiments/kerux/kerux-fixture.sh", work / "film"], check=True)
    path = work / "film/film.webm"
    exe = work / "tn-present"
    sibling = work / "tn-decode"
    shutil.copy(ROOT / "target/tn-media/faults/release/tn-present", exe)
    shutil.copy(__file__, sibling)
    sibling.chmod(0o700)
    desktop = ROOT / "target/tn-media/desktop/release/tn-present"
    with watch_reads(path) as read, start(desktop, path) as child:
        # The desktop build must refuse virtual outputs before opening the source.
        assert line(child) == b"FAILED" and child.wait(timeout=1) == 1
        assert not read()
    for fault in ["policy", "hang", "crash", "partial", "clock", "excess"]:
        (work / "fault").write_text(fault)
        with watch_reads(path) as read, start(exe, path, 1) as child:
            if fault != "policy":
                assert line(child) == b"READY"
                child.stdin.write(b"g")
            reports = []
            while data := line(child):
                reports.append(data)
            assert reports[-1] == b"FAILED" and child.wait(timeout=1) == 1, (fault, reports)
            assert not Path("/proc", (work / "pid").read_text()).exists()
            if fault == "policy":
                assert not read()
            elif fault == "hang":
                assert read()
    (work / "fault").write_text("hang")
    with start(exe, path) as child:
        assert line(child) == b"READY"
        child.stdin.write(b"g")
        time.sleep(.1)
        child.stdin.write(b"q")
        assert child.wait(timeout=.5) == 0
        assert not Path("/proc", (work / "pid").read_text()).exists()

    shutil.copy(BIN / "tn-decode", sibling)
    for cancel in ("quit", "loss", "eof", "window"):
        with start(exe, path) as child:
            assert line(child) == b"READY"
            child.stdin.write(b"g")
            assert line(child) == b"PLAYING 0"
            pid, = Path(f"/proc/{child.pid}/task/{child.pid}/children").read_text().split()
            if cancel == "loss":
                os.kill(int(pid), signal.SIGKILL)
                assert line(child) == b"FAILED"
            elif cancel == "window":
                child.stdin.write(b"w")
                assert line(child) == b"CLOSED"
            elif cancel == "quit":
                child.stdin.write(b"q")
            else:
                child.stdin.close()
            assert child.wait(timeout=1) == int(cancel == "loss")
            assert not Path("/proc", pid).exists()
    trial(exe, path)
    print("Policy refusal, blocked decoder, cancellation, invalid output and recovery passed")
