"""Inspect two independent desktop processes, real workers and simulated saves."""
import fcntl
import json
from pathlib import Path
import select
import os
import re
import signal
import subprocess
import sys

from desktop_lab import BIN, PACKAGES, ROOT, require_offline
from presentation import Window

sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
from terminal import Terminal

require_offline()
base = [BIN / "tn-app", "--demo", "--packages", PACKAGES, "--library"]
limits = ["host", "previous", "previous", "enter"]
notes = ["enter", "next", "enter", "enter"]


def run(events, *options):
    return subprocess.run([*base, "--line", *options], text=True, check=True, timeout=20,
                          input="\n".join([*events, "quit", ""]), capture_output=True).stdout


# Policy changes consume no approval. Keep the private text through a
# cancelled review, then reconcile the one accepted but interrupted save.
out = run([*notes, "change 7 The winter mill", "activate 9", *limits, "next", "enter",
           "back", "back", "yes", "activate 9", "yes", *limits, "back", "back",
           "host", *["next"] * 7, "enter"], "--lose-reply")
assert "Indeterminate" in out and "Save outcome unknown" in out, out[-2500:]
assert out.count("Save confirmed") == 1 and "write=1 pending=false" in out
assert "2/3 workers" in out and "CPU limit delay" in out and "pipe " in out
assert re.search(r"Resident [1-9]\d* KiB .*mapped [1-9]\d* KiB", out)
print("Terminal retained the draft, rejected an old answer and recovered one accepted save.")


class Desktop(Window):
    def __init__(self):
        self.proc = subprocess.Popen([*base, self.stream], stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE)
        self.interrupt = False
        self.shortcut = None

    def row(self, name):
        matches = [i for i, row in enumerate(self.view["rows"]) if row.startswith(name)]
        assert len(matches) == 1, (name, self.view)
        self.send("choose", id=matches[0])

    def limits(self):
        self.send("host")
        self.row("App limits")
        assert not self.view["controls"] and "companion" not in self.view

    def leave(self):
        self.send("back")
        self.send("back")

    def children(self):
        pid = self.proc.pid
        return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))


with Desktop() as a, Desktop() as b:
    for desk in (a, b):
        desk.button("Applications")
        desk.row("Notes")
        assert desk.view["title"] == "Notes", desk.view
        assert len(desk.children()) == 2
    a.change(7, "Only on the first desktop")
    instance = a.view["instance"]
    a.limits()
    a.row("Economical")
    a.row("Custom · one fewer")
    a.row("Favor Notes")
    a.contains("Weight 2")
    a.contains("2/2 workers")
    a.contains("Allow 1 more")
    assert "Only on the first" not in json.dumps(a.view)
    b.limits()
    b.contains("2/10 workers")
    b.row("Performance")
    b.contains("2/18 workers")
    b.row("Automatic")
    b.contains("2/10 workers")
    b.leave()
    assert "Only on the first" not in json.dumps(b.view)
    a.leave()
    assert a.view["instance"] == instance
    a.contains("Only on the first desktop")
    a.send("nav")
    a.button("Applications")
    a.row("Quill")
    a.contains("Need 1 worker")
    assert len(a.children()) == 2 and a.view["title"] == "Applications", a.view
    a.limits()
    a.row("Custom · allow one more")
    a.leave()
    a.row("Quill")
    assert a.view["title"] == "Quill" and len(a.children()) == 3
    original = a.children()
    a.limits()
    a.contains("3/3 workers")
    a.row("Custom · one fewer")
    a.contains("3/2 workers")
    a.leave()
    assert a.children() == original
    a.send("back")
    a.send("back")
    a.contains("Only on the first desktop")
    assert a.view["instance"] == instance and len(a.children()) == 2
    # Tighten the worker budget below current use, leave a long review
    # blocked in a one-page pipe and keep the other editor busy on the same
    # logical CPU. Neither an extra frame nor an approval can slip through.
    a.limits()
    a.row("Custom · one fewer")
    a.row("Custom · 10 ms less")
    a.row("Custom · 10 ms less")
    a.contains("2/1 workers")
    a.contains("20 ms CPU")
    a.leave()
    shared = {min(os.sched_getaffinity(0))}
    for desk in (a, b):
        for pid in desk.children() | {desk.proc.pid}:
            os.sched_setaffinity(pid, shared)
    a.change(7, "The mill " * 430)
    capacity = fcntl.fcntl(a.proc.stdout, fcntl.F_SETPIPE_SZ, 4096)
    request = dict(ticket=a.view["ticket"], action="activate", id=9)
    a.proc.stdin.write(json.dumps(request).encode() + b"\n")
    a.proc.stdin.flush()
    assert select.select([a.proc.stdout], [], [], 5)[0]
    for n in range(64):
        b.change(7, f"Other editor {n}")
    a.read()
    assert len(json.dumps(a.view, separators=(",", ":"), ensure_ascii=False).encode()) > capacity
    old = a.view["ticket"]
    a.decide(False)
    a.send("allow", ticket=old)
    a.contains("Draft retained")
    a.send("activate", id=9)
    a.decide()
    a.contains("Saved")
print("Simultaneous desktops kept independent pools. Shrink blocked admission without eviction.")

# A stalled guest must not strand a trusted decision or steal a new
# generation's control. Back and a new launch recover its last private edit.
with Terminal(*base, size=(35, 110)) as t:
    t.frame(None, "> Personal")
    t.frame(b"\r", "> Resources")
    pid = t.child.pid

    def children():
        return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

    home, = children()
    t.frame(b"\t", "> Applications")
    t.frame(b"\r", "> Notes")
    t.frame(b"\r", "Text:")
    t.frame(b"x", "x_")
    worker, = children() - {home}
    os.kill(worker, signal.SIGSTOP)
    t.frame(b"y", "Worker lost", "> Notes")
    assert children() == {home}
    t.frame(b"\r", "x_")
    t.frame(b"\x0f", "Host settings", "App limits")
    t.frame(b"\x1b[Z", "> Exit")
    t.frame(b"\x1b[Z", "> App limits")
    t.frame(b"\r", "Demand", "reserved", "grant", "used", "Resident", "CPU limit delay")
    t.exit(b"\x04")
print("Stopped worker hit the deadline. Only the completed edit survived restart.")
