"""Real restricted Sessions component and headless player, synthetic provider."""
from pathlib import Path
import os
import signal
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
root = here.parents[1]
sys.path.insert(0, str(root / "runtime/tn-app/tests"))
from terminal import Terminal

app = Path(sys.argv[1]).resolve() / "tn-app"
base = [app, "--demo", "--packages", here.parents[1] / "applications/fixtures", "--library"]
sessions = ["enter", "next", "enter", *(["next"] * 4), "enter"]
job = sessions + ["activate 3", "yes"]
activity = ["nav", "activate 11"]


def run(events, *args):
    return subprocess.run([*base, "--line", *args], text=True, check=True, timeout=10,
                          input="\n".join([*events, "quit", ""]), capture_output=True).stdout


out = run(sessions + ["activate 1", "enter", "activate 2", "activate 3"])
assert "Host approval" not in out and out.count("Unavailable") == 2
out = run(sessions + ["activate 3", "no"] + activity, "--test-provider")
assert "Denied" in out and "No job for this persona" in out
out = run(job + activity + ["back"] + activity + ["disconnect", "enter", "reconnect", "enter",
          "next", "enter", "previous", "enter"], "--test-provider")
assert "Provider offline. Status unknown" in out and out.count("Provider: running") >= 3
assert "Provider: cancellation accepted" in out and "Provider: cancelled" in out
out = run(job + activity + ["expire", "enter"], "--test-provider")
assert "Provider: expired" in out
out = run(job + ["host", "enter", "next", "enter", "activate 11", "next", "enter",
          "host", "enter", "enter", "activate 11"], "--test-provider")
assert "No job for this persona" in out and "Provider: running" in out
assert "Provider: cancellation accepted" not in out

active = ["host", "next", "next", "enter", *(["next"] * 6), "enter"]
out = run(job + ["back"] + active, "--test-provider")
assert "Provider accepted job" in out and "Provider: running" not in out
out = run(job + activity + ["disconnect"] + active, "--test-provider")
assert "Status unknown" in out.rsplit("Activity - Active now", 1)[-1]
out = run(job + activity + ["next", "enter"] + active, "--test-provider")
assert "Provider: cancellation accepted" in out.rsplit("Activity - Active now", 1)[-1]


os.environ.update(SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="dummy")
with tempfile.TemporaryDirectory() as tmp:
    film = Path(tmp) / "trial"
    subprocess.run(["sh", root / "tests/media/short.sh", film], check=True)
    out = run(sessions + ["activate 1", "enter", "activate 2", "no"],
              "--film", film / "film.webm", "4")
    assert "Denied" in out and "Starting" not in out and "Playing" not in out
    out = run(sessions + ["activate 1", "enter", "activate 2", "yes", "wait"],
              "--film", film / "film.webm", "4")
    assert "Playing Local film 1" in out and "Playback complete" in out, out
    out = run(sessions + ["activate 1", "enter", "activate 2", "yes",
                          "host", "previous", "previous", "enter", "next", "enter",
                          "back", "back", "nav", "next", "enter", "wait"],
              "--film", film / "film.webm", "4")
    assert "Owns playback" in out and "Background playback off" in out, out[-2400:]
    assert "Playback complete" not in out
    # Change only Sessions. The desktop remains on Automatic.
    out = run(sessions + ["activate 1", "enter", "activate 2", "yes",
                          "host", *(["previous"] * 5), "enter", "enter",
                          "next", "next", "enter", "next", "enter",
                          "back", "back", "nav", "next", "enter", "wait"],
              "--film", film / "film.webm", "4")
    assert "Automatic" in out and "Background playback · Off" in out, out[-3000:]
    assert "Background playback off" in out and "Playback complete" not in out, out[-3000:]
    for stop in ("manual", "loss", "pending"):
        with Terminal(*base, "--film", film / "film.webm", "4", "--test-provider") as t:
            def children():
                pid = t.child.pid
                return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

            t.frame(None, "> Personal")
            t.frame(b"\r", "> Resources")
            t.frame(b"\t", "> Applications")
            t.frame(b"\r", "> Notes")
            for label in ("Publisher", "Quill", "Caller", "Sessions"):
                t.frame(b"\t", "> " + label)
            home, = children()
            t.frame(b"\r", "Choose film")
            worker, = children() - {home}
            t.frame(b"\r", "Local film fixture")
            t.frame(b"\r", "Play")
            t.frame(b"\t", "> [ Play")
            t.frame(b"\r", "Host approval")
            if stop == "pending":
                os.kill(worker, signal.SIGKILL)
                t.frame(None, "Worker lost")
                t.frame(b"y", "No matching control")
                assert children() == {home}
            else:
                t.frame(b"y", "Dragon  Starting")
                t.frame(None, "Dragon  Playing")
                def control(key, state):
                    frame = t.frame(key)
                    for _ in range(6):
                        if state in frame:
                            return
                        frame = t.frame(None)
                    raise AssertionError(frame)

                if stop == "manual":
                    control(b"\x1b[18~", "Paused")
                    control(b"\x1b[18~", "Playing")
                    control(b"\x1b[20~", "Playing Local film 1  00:02")
                    control(b"\x1b[19~", "Playing Local film 1  00:00")
                t.frame(b"\x1bOQ", "> Applications", "Playing")
                t.frame(b"\t", "> Services", "Playing")
                t.frame(b"\r", "Identity Data Service", "Playing")
                t.frame(b"\x1b", "Sessions", "Playing")
                if stop == "manual":
                    t.frame(b"\x1b[17~", "Playback stopped")
                else:
                    os.kill(worker, signal.SIGKILL)
                    t.frame(None, "Worker lost")
                assert not (children() - {home, worker})
            t.exit(b"\x04")
print("Job ownership, expiry, reconnect, playback navigation, manual stop and worker loss passed")
