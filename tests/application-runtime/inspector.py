"""Measure the real desktop and private display pipe on a disposable network."""
import json
from pathlib import Path
import os
import signal
import select
import statistics
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

from desktop_lab import BIN, ROOT, PACKAGES, Installation, require_offline
from managers import children, inspect_choose, row
from participants import note
from presentation import Window


def resident(p):
    status = Path(f"/proc/{p.proc.pid}/status").read_text()
    return int(status.split("VmRSS:")[1].split()[0])


def trial(app, mode):
    recording = mode != "off"
    preview = mode == "preview"
    report = app.root / (mode + ".json")
    opts = ["--activity-report", report] if recording else ["--no-activity"]
    marker = "Letter for this run only"
    with Window(app, "mira", "Notes", *opts, profile=mode) as p:
        page = p.view["instance"]
        p.send("inspect")
        initial = resident(p)
        costs = []
        windows = []
        # Each change records a local draft action and outcome. Outlive the
        # 512-event buffer several times before asking for a real signature.
        for n in range(1024):
            if preview and n == 896:
                inspect_choose(p, f"Capture next Notes Submit · page {page} · 4,000 B · 60 s")
            start = time.monotonic_ns()
            p.change(7, f"{marker} {n}")
            if n >= 256:
                costs.append((time.monotonic_ns() - start) / 1e6)
            if n in (255, 511, 767, 1023):
                windows.append(resident(p))
                panel = p.view["inspector"]
                assert len(panel["rows"]) == (512 if recording else 0)
                assert marker not in str(panel)
        p.send("activate", id=9)
        p.decide()
        p.contains("Saved")
        if recording:
            panel = p.view["inspector"]
            attempt, = [r for r in panel["rows"] if r["cells"][2] == "Submit"
                        and r["cells"][4].endswith(" B")]
            p.send("inspect-choose", id=attempt["id"])
            assert (marker in str(p.view["inspector"])) == preview
            inspect_choose(p, "Open in System Manager")
            assert "preview_ms" not in p.view["inspector"] and marker not in str(p.view)
            inspect_choose(p, "Same provider")
            inspect_choose(p, "Circuit identity")
            inspect_choose(p, "Back")
            inspect_choose(p, "Back")
            assert p.view["inspector"]["selected"] == attempt["key"]
            inspect_choose(p, "Compact Inspector")
            assert marker not in str(p.view["inspector"])
    dropped = None
    if recording:
        data = report.read_bytes()
        history = json.loads(data)
        dropped = history["truncated"]
        assert dropped >= 1536 and len(history["events"]) == 512
        assert history["gaps"] == 0 and marker.encode() not in data
    print(json.dumps(dict(mode=mode, initial_kib=initial, samples_kib=windows,
                          dropped=dropped, median_ms=round(statistics.median(costs), 2),
                          p95_ms=round(statistics.quantiles(costs, n=20)[18], 2))), flush=True)


def interrupted_preview(app):
    # End after the provider accepted the record but before local confirmation.
    # The private draft and pending journal still have their ordinary purpose.
    marker = "One preview spanning no restarts"
    log = app.root / "interrupted.log"
    profile = "interrupted"
    env = dict(app.env, TN_INTERRUPT_AFTER_COMMIT="1", TN_CHECK_ACTIVITY="1",
               TN_CHECK_PENDING_NOTE="1")

    class Crash(Window):
        def __init__(self, errors):
            self.proc = subprocess.Popen(
                ["tn-app", "--packages", PACKAGES, "--profile", app.root / profile,
                 "--network", "home", "--shortcut", "Notes", self.stream],
                cwd=app.root, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=errors)
            self.shortcut = "Notes"
            self.interrupt = True

    with log.open("wb") as errors, Crash(errors) as p:
        page = p.view["instance"]
        p.send("inspect")
        inspect_choose(p, f"Capture next Notes Submit · page {page} · 4,000 B · 60 s")
        p.change(7, marker)
        p.send("activate", id=9)
        assert p.view["kind"] == "review" and "inspector" not in p.view
        p.proc.stdin.write(json.dumps(dict(ticket=p.view["ticket"], action="allow")).encode() + b"\n")
        p.proc.stdin.flush()
        assert p.proc.wait(timeout=12) == 86
    raw = log.read_text()
    assert "note-submit accepted" in raw and "session-activity " in raw and marker not in raw
    assert marker.encode() not in (app.home / "audit.jsonl").read_bytes()
    with Window(app, "mira", "Notes", profile=profile) as p:
        p.send("inspect")
        assert "preview_ms" not in p.view["inspector"] and marker not in str(p.view["inspector"])
        inspect_choose(p, "Close")
        p.send("host")
        row(p, "Reconcile save")
        p.contains("Save confirmed. Open Resources")
    print("After a lost confirmation the preview expired and the accepted save reconciled.")


def lost_worker(app):
    class LosingWindow(Window):
        def read(self):
            assert select.select([self.proc.stdout], [], [], 15)[0]
            self.view = json.loads(self.proc.stdout.readline())

    window = LosingWindow(app, "mira", "Notes", profile="lost")
    window.shortcut = None  # Record the Home worker before selecting Notes.
    with window as p:
        pid = p.proc.pid
        children = Path(f"/proc/{pid}/task/{pid}/children")
        home = set(children.read_text().split())
        p.button("Notes")
        editor, = set(children.read_text().split()) - home
        page = p.view["instance"]
        marker = "Private text for a single worker"
        p.send("inspect")
        inspect_choose(p, f"Capture next Notes Submit · page {page} · 4,000 B · 60 s")
        p.change(7, marker)
        p.send("activate", id=9)
        p.decide()
        panel = p.view["inspector"]
        submit, = [r for r in panel["rows"] if r["cells"][2] == "Submit" and r["cells"][4].endswith(" B")]
        p.send("inspect-choose", id=submit["id"])
        assert marker in str(p.view["inspector"])
        os.kill(int(editor), signal.SIGKILL)
        for _ in range(20):
            p.send("refresh")
            if "Worker lost" in p.view["notice"]:
                break
            time.sleep(0.02)
        assert "Worker lost" in p.view["notice"]
        assert "preview_ms" not in p.view.get("inspector", {}) and marker not in str(p.view)
        assert set(children.read_text().split()) == home
    print("A worker exit retired its preview while the desktop stayed open.")


def terminal_save(app, operator):
    sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
    from terminal import Terminal

    with patch.dict(os.environ, app.env, clear=True), Terminal(
            BIN / "tn-app", "--packages", PACKAGES, "--profile", app.root / "keys",
            "--network", "home", "--shortcut", "Notes", size=(32, 116)) as t:
        t.frame(None, "> Notes")
        t.frame(b"\r", "Open saved notes")
        t.frame(b"\t", "Save note")
        t.frame(b"\t", "Open saved notes")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "My notes")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Save changes", "First draft")
        t.frame(b"\x15", "Text:")
        t.frame(b"X", "Text:", "X_")
        t.frame(b"\t", "Save changes")
        t.frame(b"\r", "Host approval")
        os.kill(operator, signal.SIGSTOP)
        try:
            os.write(t.master, b"y")
            t.through(b"in progress")
            os.write(t.master, b"\r")
            t.through(b"Action #")
            t.resize(18, 52)
            t.through(b"Saving")
            os.write(t.master, b"\x1b")
            t.through(b"in progress")
        finally:
            os.kill(operator, signal.SIGCONT)
        t.frame(None, "Saved")
        t.frame(b"\x1b[24~", "Inspect · Network")
        for letter in b"Submit":
            t.frame(bytes([letter]), "Find ")

        def choose(term):
            t.frame(b"\x1b[H")
            for _ in range(100):
                text = t.frame(b"\t")
                focused = text.partition("> ")[2].split("  ")[0]
                if term == focused.strip() or (term == "Submit" and "Submit" in text.partition("> ")[2][:22]):
                    return t.frame(b"\r")
            raise AssertionError((term, text))

        choose("Submit")
        expanded = choose("Open in System Manager")
        assert "System Manager" in expanded and "Find Submit" in expanded, expanded
        choose("Same provider")
        choose("Circuit identity")
        t.frame(b"\x1b", "Provider")
        t.frame(b"\x1b", "Find Submit")
        choose("Close")
        t.exit(b"\x04")
    print("Selected an in-flight save, resized the terminal and returned to Notes.")


def main():
    require_offline()
    with tempfile.TemporaryDirectory() as root:
        app = Installation(Path(root), BIN)
        app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
        before = children()
        with app.operator(100):
            operator, = children() - before
            with app.agent(100):
                address = note(app, "mira", "home", "First draft")
            with app.agent(100, "--desktop"):
                app.tn("program", "--network", "home", "bind", "tn-app", "mira")
                app.tn("program", "--network", "home", "use", "tn-app", "mira")
                terminal_save(app, operator)
            with app.agent(100):
                assert app.tn("get", address)["value"] == "X"
                record, = app.tn("ls", "notes")["records"]
                assert record["revision"] == 2
            with app.agent(100, "--desktop"):
                interrupted_preview(app)
                lost_worker(app)
                for mode in ("off", "metadata", "preview"):
                    trial(app, mode)


if __name__ == "__main__":
    main()
