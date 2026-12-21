"""Real restricted Sessions component and headless player, synthetic provider."""
from pathlib import Path
import os
import signal
import subprocess
import sys
import tempfile

here = Path(__file__).resolve().parent
root = here.parents[1]
sys.path.insert(0, str(root / "applications/tn-app/tests"))
from terminal import Terminal

app = Path(sys.argv[1]).resolve() / "tn-app"
base = [app, "--desktop", "--packages", here / "fixtures", "--library"]
sessions = ["enter", "next", "enter", "previous", "enter"]
job = sessions + ["activate 3", "yes"]
activity = ["nav", "activate 11"]


def run(events, *args):
    return subprocess.run([*base, "--line", *args], text=True, check=True, timeout=10,
                          input="\n".join([*events, "quit", ""]), capture_output=True).stdout


out = run(sessions + ["activate 1", "enter", "activate 2", "activate 3"])
assert "Host approval" not in out and out.count("Unavailable") == 2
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

os.environ.update(SDL_VIDEODRIVER="dummy", SDL_AUDIODRIVER="dummy")
with tempfile.TemporaryDirectory() as tmp:
    film = Path(tmp) / "trial"
    subprocess.run(["sh", root / "experiments/kerux/kerux-fixture.sh", film], check=True)
    for stop in ("manual", "loss", "pending"):
        with Terminal(*base, "--film", film / "film.webm", "4", "--test-provider") as t:
            def children():
                pid = t.child.pid
                return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

            t.frame(None, "Sidebar")
            t.frame(b"\r", "> Resources")
            t.frame(b"\t", "> Applications")
            t.frame(b"\r", "> Notes")
            t.frame(b"\x1b[A", "> Sessions")
            home, = children()
            t.frame(b"\r", "Choose film")
            worker, = children() - {home}
            t.frame(b"\r", "Local film fixture")
            t.frame(b"\r", "Play")
            t.frame(b"\t", "> Play")
            t.frame(b"\r", "Host approval")
            if stop == "pending":
                os.kill(worker, signal.SIGKILL)
                t.frame(None, "Worker lost")
                t.frame(b"y", "No matching control")
                assert children() == {home}
            else:
                t.frame(b"y", "Dragon  Starting")
                t.frame(None, "Dragon  Playing")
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
