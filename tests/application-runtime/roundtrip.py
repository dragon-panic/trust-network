"""Synthetic services, real restricted components. Run after build-desktop.sh."""
from pathlib import Path
import os
import signal
import subprocess
import sys

here = Path(__file__).resolve().parent
sys.path.insert(0, str(here.parents[1] / "runtime/tn-app/tests"))
from terminal import Terminal

app = Path(sys.argv[1]).resolve() / "tn-app"
base = [app, "--demo", "--packages", here.parents[1] / "applications/fixtures", "--library"]
publish = ["enter", "next", "enter", "next", "enter"]
write = publish + ["activate 1"]
notes = write + ["enter", "change 7 Friday at six", "activate 9"]
saved = notes + ["yes", "activate 10"]
returned = saved + ["yes"]
empty = "list=0 read=0 write=0 pending=false"


def play(events, *options):
    out = subprocess.run([*base, *options, "--line"], text=True, check=True,
                         input="\n".join([*events, "quit", ""]), capture_output=True, timeout=15)
    assert "Worker lost" not in out.stdout and "Package or restricted" not in out.stdout
    return out.stdout


permissions = ["host", "next", "next", "enter"]
review = [*permissions, "enter"]
out = play([*notes, "yes", *review])
history = out.rsplit("Activity - Notes", 1)[-1]
assert "Notes  Save  Simulated" in history and "Notes  Draft" in history
assert "Friday at six" not in history and "write=1" in history
out = play([*notes, "no", *review])
assert "denied here" in out and empty in out
out = play([*notes, "yes", "host", "enter", "next", "enter", "yes", *review])
assert "Nightingale" in out and "0 actions" in out.rsplit("Activity - Notes", 1)[-1]
out = play([*notes, "yes", *review], "--no-activity")
assert "Session recording is off" in out and "write=1" in out


out = play([*returned, *review, "enter"])
_, heading, panel = out.rpartition("System Manager · All activity")
assert heading and "Notes · All applications" not in panel, out[-3300:]
assert "Notes" in panel and "Save" in panel and "Friday at six" not in panel, panel[-1800:]
panel = play([*returned, "inspect"]).rsplit("Inspect · Network", 1)[-1]
assert "Invoke Out · Metadata  Publisher  Out Guest(Notes)" in panel, panel[-2400:]
assert "Return Out · Identifier  Notes  Out Guest(Publisher)" in panel, panel[-2400:]
assert "Friday at six" not in panel


for home in ("sidebar", "shortcuts"):
    deny = ["previous", "enter", "no", "next"] if home == "sidebar" else []
    for editor, version, select, read, change, save, finish in [
            ("Notes", "1.2.0", [], 8, 7, 9, 10), ("Quill", "1.0.0", ["next"] * 3, 44, 41, 42, 43)]:
        events = deny + write + select + ["enter", f"change {change} Friday at six",
                  f"activate {save}", "yes", f"activate {finish}", "yes", "activate 5", "yes",
                  "activate 2", "enter", "activate 3", "enter"]
        out = play(events, "--home", home)
        assert f"{editor} {version}" in out and "Return text 3 revision 1" in out
        assert "Friday at six" in out.split("Reference returned")[-1]
        assert "Three references selected" in out and "list=0 read=1 write=1 pending=false" in out
        assert all("Friday" not in line.partition("|")[0] for line in out.splitlines() if "|" in line)
        print(home, editor, "text 3 r1, one write, one read, two selected references")

        # Start afresh through Resources. The return must identify the next
        # revision of the selected note, never a newly created item.
        events = ["enter", "enter", "activate 1", "yes", "activate 2", *select, "enter",
                  f"activate {read}", "yes", f"change {change} Friday at seven",
                  f"activate {save}", "yes", f"activate {finish}", "yes"]
        out = play(events, "--home", home)
        assert f"{editor} {version}" in out and "Friday at six" in out, out[-1800:]
        assert "Replace text 1 r1 once?" in out and "Friday at seven" in out
        assert "Return text 1 revision 2" in out and "Reference returned" in out
        assert "list=1 read=1 write=1 pending=false" in out
        print(home, editor, "selected text 1 r1, read it and returned r2")

for events in [write + ["back"], write + ["enter", "back"], notes + ["no"],
               *[publish + [f"activate {n}", "back"] for n in (2, 3, 4)]]:
    out = play(events)
    expected_calls = empty.replace("list=0", "list=1") if "activate 4" in events else empty
    assert expected_calls in out and ("Cancelled" in out or "Denied" in out)
    if "Cancelled" in out:
        expected = {"activate 2": "Choose recording", "activate 3": "Choose picture",
                    "activate 4": "Choose text"}.get(events[-2], "Write invitation")
        assert "> " + expected in out.rsplit("TN Simulation", 1)[-1]

out = play(returned + ["activate 5", "no"])
assert "Friday at six" not in out.split("Reference returned")[-1]
assert "list=0 read=0 write=1" in out
out = play(saved + ["host", "enter", "next", "enter", "yes", "back"])
assert "Nightingale" in out and "Reference returned" not in out and "write=1" in out
out = play(saved + ["no", "nav", "previous", "enter", "enter", "yes"])
assert "Edit text 3 r1" in out and "list=1 read=0 write=1" in out
out = play(notes + ["yes", "activate 9", "yes", "host", *(["next"] * 7), "enter"],
           "--lose-reply")
assert "Indeterminate" in out and "Save confirmed" in out and "write=1 pending=false" in out
out = play(["enter", "enter", "enter", "yes", "enter", "enter", "change 7 updated", "activate 9",
            "yes", "activate 10", "yes", "enter", "enter", "change 7 stale", "activate 9", "yes"])
assert "Conflict" in out and "Text: stale" in out and "write=1" in out

for kill_caller in (False, True):
    with Terminal(*base) as t:
        def children():
            pid = t.child.pid
            return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

        t.frame(None, "> Personal")
        t.frame(b"\r", "> Resources")
        home, = children()
        t.frame(b"\t", "> Applications")
        t.frame(b"\r", "> Notes")
        t.frame(b"\t", "> Publisher")
        t.frame(b"\r", "Write invitation")
        caller, = children() - {home}
        t.frame(b"\r", "Open with")
        t.frame(b"\r", "Text:")
        editor, = children() - {home, caller}
        t.frame(b"x", "Text:", "| x_")
        t.frame(b"\t", "> [ Save ]")
        t.frame(b"\r", "Host approval")
        os.kill(caller if kill_caller else editor, signal.SIGKILL)
        t.frame(None, "Caller lost" if kill_caller else "Worker lost")
        assert "Service accepted" not in t.frame(b"y", "No matching control")
        t.exit(b"\x04")
print("Chooser cancellation, refusal, loss of either worker, stale save, persona and reconciliation passed")
