"""Play the same selected local files or verified media cache through both guests."""
from pathlib import Path
import os
import shutil
import signal
import subprocess
import time
import sys
import tempfile

if __package__:
    from .host import Terminal, children, frame, until, watch_reads
else:
    from host import Terminal, children, frame, until, watch_reads


def trace(player, fixtures, guest, options, watched, second, *, finish_replay=True):
    with tempfile.TemporaryDirectory() as profile, watch_reads(watched) as accessed:
        args = [player / "tn-app", "--line", "--packages", fixtures,
                "--profile", profile, "--shortcut", guest, *options]
        with subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as child:
            def send(events, marker):
                child.stdin.write(events.encode())
                return until(child, marker.encode())

            try:
                out = send("enter\nactivate 1\nno\n", "Denied")
                assert second.encode() not in out and not accessed()
                send("activate 1\nyes\n", second)
                out = send("activate 101\nactivate 2\n", "y Allow once")
                assert f"Play {second}".encode() in out and os.fsencode(watched) not in out
                send("no\n", "Denied")
                assert not accessed()
                send("activate 2\nyes\n", "Playing " + second)
                assert accessed()
                send("pause\n", "Paused ")
                send("resume\n", "Playing " + second)
                send("seek 2\n", "Playing " + second + "  00:02")
                send("stop\n", "Playback stopped")
                if finish_replay:
                    send("activate 2\nyes\nwait\n", "Playback complete")
                else:
                    # The cached screening below checks end of stream once.
                    send("activate 2\nyes\n", "Playing " + second + "  00:00")
                    send("stop\n", "Playback stopped")
                child.stdin.write(b"quit\n")
                assert child.wait(timeout=5) == 0
            finally:
                if child.poll() is None:
                    child.kill()
        print(guest, options[0], "denied list and play, selected item 2, paused, sought, stopped and replayed", flush=True)


def keyboard(player, fixtures, film, second):
    def choose(t):
        t.frame(b"\r", "Browse recordings")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "> [ * 1")
        t.frame(b"\t", "Local film 2")
        t.frame(b"\r", "> [ * 2")
        t.frame(b"\t", "> [ Play selected")
        t.frame(b"\r", "Host approval", "Play Local film 2")

    args = [player / "tn-app", "--packages", fixtures,
            "--profile", film.parent / "profile", "--shortcut", "Player",
            "--film", film, "4", "--film", second, "4"]
    with Terminal(*args) as t:
        t.frame(None, "> Player")
        home, = children(t.child.pid)
        choose(t)
        worker, = set(children(t.child.pid)) - {home}
        frame(t, b"y", "Playing Local film 2  00:00")
        frame(t, b"\x1b[18~", "Paused Local film 2  00:00")
        time.sleep(1.1)
        frame(t, b"\x1b[18~", "Playing Local film 2  00:00")
        frame(t, b"\x1b[20~", "Playing Local film 2  00:02")
        assert "* 2  Local film 2" in frame(t, b"\x1b[17~", "Playback stopped")
        t.frame(b"\r", "Host approval")
        frame(t, b"y", "Playing Local film 2  00:00")
        presenter, = set(children(t.child.pid)) - {home, worker}
        decoder, = children(presenter)
        os.kill(int(worker), signal.SIGKILL)
        frame(t, None, "Worker lost")
        for pid in [worker, presenter, decoder]:
            assert not Path("/proc", pid).exists()
        t.frame(b"y", "> Player")
        assert children(t.child.pid) == [home]
        choose(t)
        frame(t, b"y", "Playing Local film 2  00:00")
        t.exit(b"\x04")

    with Terminal(*args) as t:
        t.frame(None, "> Player")
        choose(t)
        replacement = second.with_suffix(".new")
        shutil.copy(second, replacement)
        replacement.replace(second)
        with watch_reads(second) as read:
            frame(t, b"y", "Playback unavailable")
            assert not read()
        t.exit(b"\x04")
    print("Keyboard pause, second selection, seek, revision check, worker loss and restart passed")


def local(player, fixtures, film):
    other = film.with_name("second.webm")
    shutil.copyfile(film, other)
    keyboard(player, fixtures, film, other)
    for guest in ("Player", "Screenings"):
        with watch_reads(film) as wrong:
            trace(player, fixtures, guest, ["--film", film, "4", "--film", other, "4"],
                  other, "Local film 2")
            assert not wrong()


def cached(player, fixtures, library, seconds, seek, *, full):
    for guest in ("Player", "Screenings"):
        with watch_reads(library / "1/share") as wrong:
            trace(player, fixtures, guest, ["--screenings", library], library / "2/share", "The ferry",
                  finish_replay=full)
            assert not wrong()
    with tempfile.TemporaryDirectory() as profile:
        args = [player / "tn-app", "--packages", fixtures,
                "--profile", profile, "--shortcut", "Screenings", "--screenings", library]
        with Terminal(*args) as t:
            t.frame(None, "Screenings")
            t.frame(b"\r", "Browse screenings")
            t.frame(b"\r", "Host approval")
            t.frame(b"y", "Night screening", "The ferry")
            t.frame(b"\t", "The ferry")
            t.frame(b"\t", "> [ Play selected")
            t.frame(b"\r", "Host approval")
            frame(t, b"y", "Playing Night screening  00:00")
            frame(t, b"\x1b[18~", "Paused Night screening  00:00")
            frame(t, b"\x1b[18~", "Playing Night screening  00:00")
            for pos in range(2, seek + 1, 2):
                frame(t, b"\x1b[20~", f"Playing Night screening  00:{pos:02d}")
            frame(t, b"\x1b[17~", "Playback stopped")
            t.exit(b"\x04")
        with watch_reads(library / "1/share") as read, subprocess.Popen(
                [*args, "--line"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as child:
            try:
                child.stdin.write(b"enter\nactivate 1\nyes\nactivate 2\nno\n")
                until(child, b"Denied")
                assert not read()

                def position(second):
                    until(child, f"Playing Night screening  00:{second:02d} / 00:{seconds:02d}".encode())

                start = time.monotonic()
                child.stdin.write(b"activate 2\nyes\n")
                position(0)
                assert read()
                if full:
                    child.stdin.write(b"wait\n")
                    for second in range(1, seconds):
                        position(second)
                else:
                    # The UI can seek inside a cut. The source starts at the
                    # preceding boundary and the presenter skips to the target.
                    child.stdin.write(f"seek {seconds - 1}\nwait\n".encode())
                    position(seconds - 1)
                until(child, b"Playback complete")
                elapsed = time.monotonic() - start
                if full:
                    assert 37 < elapsed < 46, elapsed
                child.stdin.write(b"quit\n")
                assert child.wait(timeout=3) == 0
                mode = "continuous" if full else "seek to final second"
                print(f"Cached {seconds}-second film ({mode}) took {elapsed:.3f} s", flush=True)
            finally:
                if child.poll() is None:
                    child.kill()


if __name__ == "__main__":
    here = Path(__file__).resolve().parent
    with tempfile.TemporaryDirectory() as folder:
        film = Path(folder) / "trial"
        subprocess.run(["sh", here.parents[2] / "tests/media/short.sh", film], check=True)
        local(Path(sys.argv[1]).resolve(), here.parents[2] / "applications/guest-kit/fixtures", film / "film.webm")
