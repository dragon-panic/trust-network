"""Inspect two independent desktop processes, real workers and simulated saves."""
import fcntl
from hashlib import sha256
import json
from pathlib import Path
import select
import os
import re
import signal
import subprocess
import sys
import time
import tempfile

from desktop_lab import BIN, PACKAGES, ROOT, require_offline
from presentation import Window
from managers import inspect_choose, inspect_row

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
        self.row("Desktop budget")
        assert not self.view["controls"] and "companion" not in self.view

    def leave(self):
        self.send("back")
        self.send("back")

    def children(self):
        pid = self.proc.pid
        return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))


def resident(pid):
    pages = int(Path(f"/proc/{pid}/statm").read_text().split()[1])
    return pages * os.sysconf("SC_PAGE_SIZE") / (1 << 20)


def cpu_seconds(pid):
    return int(Path(f"/proc/{pid}/schedstat").read_text().split()[0]) / 1e9


def compare_release(desk):
    def panel():
        return desk.view["inspector"]

    def click(label):
        command, = [t for t in panel()["tools"] if t["label"] == label]
        desk.send("inspect-choose", id=command["id"])

    def release():
        row, = [r["cells"] for r in panel()["rows"] if r["cells"][0] == "Notes"]
        return row

    def page(instance):
        row, = [r for r in panel()["rows"] if r["cells"][0].endswith(f"Page {instance}")]
        return row

    def check_memory():
        for instance, pid in workers.items():
            cells = page(instance)["cells"]
            assert not cells[2] and not cells[4]
            assert abs(float(cells[3].removesuffix(" MiB")) - resident(pid)) < .1, cells

    home, = desk.children()
    workers = {}
    desk.button("Applications")
    start = time.monotonic()
    for i in range(2):
        if i:
            desk.send("nav")
            desk.button("Applications")
        desk.row("Notes")
        pid, = desk.children() - {home} - set(workers.values())
        workers[desk.view["instance"]] = pid
        for n in range(64):
            desk.change(7, f"Editor {i}, draft {n}")
    assert len(workers) == 2
    # Launch belongs to the first CPU interval. Read both Linux counters
    # independently, before the next interval can replace the displayed one.
    time.sleep(max(0, start + 1.05 - time.monotonic()))
    desk.send("host")
    desk.row("System Manager")
    elapsed = time.monotonic() - start
    assert panel()["active"] == "Running" and panel()["workspace"]
    assert desk.children() == {home, *workers.values()}
    expected = 100 * sum(map(cpu_seconds, workers.values())) / elapsed
    measured = float(release()[2])
    assert measured > 0 and abs(measured - expected) < max(0.3, expected * .1), (measured, expected)
    rss = sum(map(resident, workers.values()))
    assert abs(float(release()[3].removesuffix(" MiB")) - rss) < .1, (release(), rss)
    print(f"Two Notes pages · {measured}% CPU vs {expected:.2f}% sampled · {rss:.1f} MiB RSS")
    click("Expand pages")
    check_memory()
    first = next(iter(workers))
    desk.send("inspect-choose", id=page(first)["id"])
    click("Suspend page and stop its playback")
    click("Back")
    before = {pid: cpu_seconds(pid) for pid in workers.values()}
    time.sleep(1.05)
    click("Refresh")
    assert release()[2] == "0.0", release()
    assert before == {pid: cpu_seconds(pid) for pid in workers.values()}
    assert page(first)["cells"][1] == "Suspended"
    check_memory()
    assert desk.children() == {home, *workers.values()}
    desk.send("inspect-choose", id=page(first)["id"])
    click("Resume this page")
    assert desk.view["instance"] == first
    desk.contains("Editor 0, draft 63")
    # A lower ceiling preserves both pages. Only the next Notes launch
    # is refused. A different release still has the desktop budget.
    desk.send("host")
    desk.row("App limits")
    inspect_row(desk, "Notes ")
    assert "Notes " in panel()["title"]
    assert panel()["rows"][0]["cells"] == ["Worker limit", "Use desktop", "2/10 in use"]
    inspect_row(desk, "Worker limit")
    one, = [r for r in panel()["rows"] if r["cells"][0] == "1"]
    old = desk.view["ticket"]
    desk.send("inspect-choose", id=one["id"])
    assert panel()["rows"][0]["cells"] == ["Worker limit", "1", "2/1 in use"]
    inspect_row(desk, "CPU per")
    inspect_row(desk, "20 ms")
    inspect_row(desk, "Background playback")
    inspect_row(desk, "Off")
    click("Back")
    assert next(r for r in panel()["rows"] if r["cells"][0].startswith("Notes "))["cells"][1:] == [
        "2/1", "20 ms", "Off", "Custom"]
    assert desk.children() == {home, *workers.values()}
    click("Close")
    desk.send("nav")
    desk.button("Applications")
    desk.row("Notes")
    desk.contains("App worker limit reached")
    assert desk.children() == {home, *workers.values()}
    desk.row("Quill")
    assert desk.view["title"] == "Quill"
    desk.send("host")
    desk.row("System Manager")
    inspect_row(desk, "Quill")
    click("Edit app limits")
    desk.send("inspect-choose", ticket=old, id=one["id"])
    assert [r["cells"][1] for r in panel()["rows"]] == ["Use desktop"] * 3
    inspect_choose(desk, "App limits")
    inspect_row(desk, "Notes ")
    assert panel()["rows"][1]["cells"] == ["CPU per 100 ms", "20 ms", "Up to 20 ms"]
    click("Use desktop defaults")
    assert [r["cells"][1] for r in panel()["rows"]] == ["Use desktop"] * 3
    click("Close")
    assert desk.view["title"] == "Quill"
    desk.send("nav")
    desk.button("Applications")
    desk.row("Notes")
    assert desk.view["title"] == "Notes" and len(desk.children()) == 5
    print("Two Notes pages shared one limit. Quill stayed independent and reset allowed a third Notes page.")


with Desktop() as desk:
    compare_release(desk)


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
    assert "Favor Notes" not in str(a.view) and "all apps" in a.view["title"]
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
    t.frame(b"\x1b[Z", "> Desktop budget")
    t.frame(b"\r", "Demand", "reserved", "grant", "used", "Resident", "CPU limit delay")
    t.frame(b"\x1b", "Host settings")
    for _ in range(4):
        t.frame(b"\x1b[Z")
    t.frame(b"\x1b[Z", "> App limits")
    t.frame(b"\r", "System Manager · App limits", "> Notes")
    t.frame(b"\r", "Notes", "> Worker limit")
    t.frame(b"\r", "> Use desktop")
    t.frame(b"\t", "> 1")
    t.frame(b"\r", "Worker limit · 1 · 1/1 in use")
    t.exit(b"\x04")
print("Stopped worker hit the deadline. Only the completed edit survived restart.")


class LocalDesktop(Desktop):
    def __init__(self, profile):
        self.proc = subprocess.Popen(
            [BIN / "tn-app", "--profile", profile, "--packages", PACKAGES,
             "--shortcut", "Notes", self.stream], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.interrupt = False
        self.shortcut = "Notes"

    def inspect_action(self, name):
        panel = self.view["inspector"]
        command, = [c for c in panel["tools"] + panel["destinations"] if c["label"] == name]
        self.send("inspect-choose", id=command["id"])

    def notes_usage(self, total):
        while True:
            panel = self.view["inspector"]
            for r in panel["rows"]:
                cells = r["cells"]
                if cells[0].split()[0] == "Notes":
                    assert cells[4] == f"{total / 1024:.1f} KiB", (cells, total)
                    return cells
            self.inspect_action("More")


# Use a private on-disk profile. Compare the actual signed package and the
# committed encrypted draft with the table before and after worker exit.
with tempfile.TemporaryDirectory() as tmp, LocalDesktop(tmp) as desk:
    desk.change(7, "a")
    name = sha256(b"new").hexdigest()
    draft, = (Path(tmp) / "work/private").glob("*/" + name)
    small = draft.stat().st_blocks
    desk.change(7, "Sparrows in the yard. " * 170)
    assert draft.stat().st_blocks > small
    package = (PACKAGES / "notes.tnapp").stat().st_blocks * 512
    occupied = package + draft.stat().st_blocks * 512
    desk.send("host")
    desk.row("System Manager")
    assert desk.notes_usage(occupied)[3].endswith(" MiB")
    desk.inspect_action("Close")
    desk.send("back")
    assert len(desk.children()) == 1
    desk.send("host")
    desk.row("System Manager")
    desk.inspect_action("Installed")
    assert desk.notes_usage(occupied)[2:4] == ["—", "—"]
    draft.unlink()
    desk.inspect_action("Refresh")
    assert desk.notes_usage(package)[2:4] == ["—", "—"]
    print(f"Notes kept {occupied - package} B of draft blocks after close. Refresh saw their removal.")
