"""Exercise real pinned packages and the installed restricted worker on Linux."""
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "applications/tn-app/tests"))
from terminal import Terminal

app = Path(sys.argv[1]).resolve() / "tn-app"
packages = HERE / "fixtures"
switch = "host\nnext\nnext\nnext\nnext\nenter\nnext\nenter\n"
open_notes = "enter\nnext\nenter\nenter\n"


def run(events, directory=packages):
    result = subprocess.run(
        [app, "--desktop", "--packages", directory, "--line"],
        input=events + "quit\n", text=True, check=True, capture_output=True, timeout=12)
    assert "\x1b" not in result.stdout
    return result.stdout


trace = run(open_notes + "change 7 Friday at six\nactivate 9\n")
assert "Text: Friday at six" in trace and "Unavailable. Draft retained" in trace
instance, generation = re.findall(r"Frame (\d+) (\d+)", trace)[-2]
trace = run(open_notes + "change 7 Friday at six\nchange 7 second\n"
            f"button {instance} {generation} 9\n")
assert "Expired or invalid control" in trace and "Draft retained" not in trace
trace = run(open_notes + "change 7 hi\x1b[2J\nnav\nchange 7 secret\nnav\n")
assert "hi?[2J" in trace and "secret" not in trace
assert "Go to Personal" in run(switch)
assert "Text: Shortcuts works" in run(switch + open_notes + "change 7 Shortcuts works\n")
with tempfile.TemporaryDirectory() as tmp:
    shutil.copy(packages / "shortcuts.tnapp", tmp)
    assert "Go to Personal" in run(switch, tmp)
    data = bytearray((packages / "sidebar.tnapp").read_bytes())
    for offset in (0, 74, -1):
        damaged = data.copy()
        damaged[offset] ^= 1
        (Path(tmp) / "sidebar.tnapp").write_bytes(damaged)
        assert "Home failed" in run("", tmp)

with Terminal(app, "--desktop", "--packages", packages) as t:
    def children():
        pid = t.child.pid
        return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

    t.frame(None, "Sidebar")
    t.frame(b"\r", "> Resources")
    home, = children()
    t.frame(b"\t", "> Applications")
    t.frame(b"\r", "> Notes")
    t.frame(b"\r", "> Text:")
    editor, = children() - {home}
    for key in b"Friday at six":
        t.frame(bytes([key]), "Text:")
    t.frame(b"\t", "Friday at six", "> Save")
    t.frame(b"\r", "Unavailable. Draft retained")
    os.kill(editor, signal.SIGSTOP)
    t.frame(b"\r", "Worker lost")
    t.frame(b"\r", "Friday at six")
    replacement, = children() - {home}
    assert replacement != editor
    os.kill(home, signal.SIGKILL)
    t.frame(None, "Home failed", "Friday at six")
    t.frame(b"\x1b[21~", "Host settings")
    t.exit(b"\x04")
print("Restricted Home replacement, editor input, expired controls and stalled worker recovery passed")
