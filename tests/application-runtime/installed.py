"""Exercise fresh text and virtual-device installations without modifying either."""
import os
from pathlib import Path
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
from media.reads import watch_reads

sys.path.insert(0, str(ROOT / "applications/tn-app/tests"))
from terminal import Terminal


def children(pid):
    return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))


def gone(*pids):
    end = time.monotonic() + 2
    while any(Path(f"/proc/{p}").exists() for p in pids):
        assert time.monotonic() < end, [(p, Path(f"/proc/{p}/stat").read_text())
                                        for p in pids if Path(f"/proc/{p}").exists()]
        time.sleep(.01)


def line(home, *args, commands="quit\n"):
    return subprocess.run([home / "tn-app", *args, "--line"], input=commands, text=True,
                          capture_output=True, cwd=home, timeout=6)


def desktop(home):
    return ["--demo", "--packages", home / "packages", "--library"]


def confinement(home):
    for name, args, marker in (("tn-worker", ["--load"], b"TNR2"), ("tn-decode", [], b"TND1")):
        cmd = [home / name, *args]
        failed = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=5)
        assert failed.returncode and not failed.stdout and marker not in failed.stderr
        # A leaked write end keeps the canary pipe open even if seccomp denies writes.
        reader, writer = os.pipe()
        with os.fdopen(reader, "rb") as canary, subprocess.Popen(
                cmd, env={}, pass_fds=[writer], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE) as child:
            os.close(writer)
            try:
                assert select.select([child.stdout], [], [], 5)[0]
                assert child.stdout.read(4) == marker
                assert select.select([canary], [], [], 1)[0] and canary.read(1) == b""
                assert child.poll() is None
                fields = Path(f"/proc/{child.pid}/status").read_text().splitlines()
                status = dict(field.split(":", 1) for field in fields)
                assert int(status["NoNewPrivs"]) == 1 and int(status["Seccomp"]) == 2
                assert os.getsid(child.pid) == child.pid
            finally:
                child.kill()
    print("Both policies refused invalid input descriptors and closed inherited pipes")


def no_delivery(home, film):
    with watch_reads(film) as read:
        denied = line(home, *desktop(home), "--film", film, "4",
                      commands="enter\nnext\nenter\n" + "next\n" * 4 + "enter\nactivate 1\nenter\nactivate 2\nyes\nquit\n")
        assert not denied.returncode and "Failed" in denied.stdout, denied
        assert "Playing" not in denied.stdout and not read()


def missing_or_substituted(player, film, work):
    home = work / "faults"
    shutil.copytree(player, home)
    marker = work / "executed"
    fake = work / "fake"
    fake.write_text(f"#!/bin/sh\ntouch '{marker}'\n")
    fake.chmod(0o700)
    for name in ("tn-worker", "tn-present", "tn-decode", "tn-source", "tn-screen"):
        helper = home / name
        if name in ("tn-screen", "tn-source") and not helper.exists():
            option = "--screenings" if name == "tn-source" else "--screening-service"
            assert line(home, "--profile", work / "profile", option, work).returncode
            continue
        helper.rename(work / name)
        for substituted in (False, True):
            if substituted:
                shutil.copy(fake, helper)
            if name == "tn-worker":
                out = line(home, *desktop(home), commands="host\nquit\n")
                assert not out.returncode and "Home failed" in out.stdout and "Host settings" in out.stdout
            elif name in ("tn-screen", "tn-source"):
                option = "--screenings" if name == "tn-source" else "--screening-service"
                out = line(home, "--profile", work / "profile", option, work)
                assert out.returncode, out
            else:
                no_delivery(home, film)
            assert not marker.exists(), name
        (work / name).replace(helper)
    print("Missing and substituted helpers refused before delivery or execution")


def replaced_desktop(text, work):
    # A build may replace the host while someone is looking at Home. Linux
    # then reports a deleted executable, so the sibling inventory check
    # cannot identify a live installation, even with identical new bytes.
    home = work / "replacement"
    shutil.copytree(text, home)
    host = home / "tn-app"
    args = [host, "--profile", work / "draft", "--shortcut", "Notes"]
    with Terminal(*args) as t:
        t.frame(None, "> Notes")
        replacement = home / "next"
        shutil.copy(host, replacement)
        replacement.replace(host)
        assert os.readlink(f"/proc/{t.child.pid}/exe").endswith(" (deleted)")
        t.frame(b"\r", "Package or restricted worker unavailable")
        t.exit(b"\x04")
    with Terminal(*args) as t:
        t.frame(None, "> Notes")
        t.frame(b"\r", "Text:")
        t.exit(b"\x04")
    print("Replaced desktop refused to launch a guest. Fresh installation opened Notes")


def renewed_approval(player, film, work):
    home = work / "faults"
    args = [home / "tn-app", "--profile", work / "retry",
            "--shortcut", "Player", "--film", film, "4"]
    with Terminal(*args) as t, watch_reads(film) as read:
        t.frame(None, "> Player")
        t.frame(b"\r", "Browse recordings")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Local film 1")
        t.frame(b"\t", "> [ Play selected")
        t.frame(b"\r", "Host approval")
        # Replacing the installed package cannot change the active component.
        path = home / "packages/player.tnapp"
        path.rename(work / "original")
        shutil.copy(player / "packages/screenings.tnapp", path)
        presenter = home / "tn-present"
        presenter.rename(work / "missing")
        t.frame(b"y", "Failed")
        (work / "missing").rename(presenter)
        t.frame(b"y", "> [ Play selected")
        assert not read()
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Starting Local film 1")
        t.frame(None, "Playing Local film 1")
        assert read()
        t.frame(b"\x1b[17~", "Playback stopped")
        t.frame(b"\x1b", "> Player")
        t.frame(b"\r", "Package or restricted worker unavailable")
        t.exit(b"\x04")
    print("Device recovery required fresh consent and package replacement failed on reopen")


def presenter_loss(player, film):
    args = [player / "tn-app", "--shortcut", "Player",
            "--profile", film.parent / "profile", "--film", film, "4"]
    with Terminal(*args) as t:
        t.frame(None, "> Player")
        host = t.child.pid
        home, = children(host)
        t.frame(b"\r", "Browse recordings")
        worker, = children(host) - {home}
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Local film 1")
        t.frame(b"\t", "> [ Play selected")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Starting Local film 1")
        t.frame(None, "Playing Local film 1")
        presenter, = children(host) - {worker, home}
        decoder, = children(presenter)
        os.kill(presenter, signal.SIGKILL)
        t.frame(None, "Playback unavailable")
        gone(presenter, decoder)
        assert children(host) == {worker, home}
        t.frame(b"y", "> [ Play selected")
        assert children(host) == {worker, home}
        t.frame(b"\r", "Host approval")
        t.exit(b"\x04")
    gone(worker, home)
    print("Presenter killed, decoder and workers reaped, new approval required")


def main(text, player):
    confinement(player)
    assert not any((text / name).exists() for name in ("tn-decode", "tn-present", "tn-source", "tn-screen"))
    edited = line(text, *desktop(text), commands="enter\nnext\nenter\nenter\nchange 7 Text only\nquit\n")
    assert not edited.returncode and "Text: Text only" in edited.stdout
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        subprocess.run(["sh", ROOT / "tests/media/short.sh", work / "film"], check=True)
        film = work / "film/film.webm"
        replaced_desktop(text, work)
        no_delivery(text, film)
        missing_or_substituted(player, film, work)
        renewed_approval(player, film, work)
        presenter_loss(player, film)


if __name__ == "__main__":
    main(*[Path(path).resolve() for path in sys.argv[1:]])
