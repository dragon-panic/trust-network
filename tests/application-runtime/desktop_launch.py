"""Disposable desktop. Check system navigation, launch, logging and context boundaries."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

from desktop_lab import BIN, ROOT, require_offline
from desktop import session
from presentation import Window
from managers import inspect_choose, inspect_row

SYSTEM = ["Applications", "Resources", "System Manager"]


def terminal(cmd, env):
    sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
    from terminal import Terminal

    with Terminal("env", f"TN_HOME={env['TN_HOME']}", f"PATH={env['PATH']}", *cmd, size=(24, 112)) as t:
        t.frame(None, "Networks", "System", "* Applications", "System Manager")
        t.frame(b"\x1b[21~", "System Manager", "App limits")
        t.exit(b"\x04")
    output = subprocess.run([*cmd, "--line"], input="system\nback\nquit\n", text=True,
                            stdout=subprocess.PIPE, env=env, timeout=20, check=True)
    assert "Host approval" not in output.stdout and "Notes" in output.stdout, output.stdout[-1500:]


def check(root, window=Window):
    class Sidebar(window):
        def __init__(self, root, cmd, env):
            self.proc = subprocess.Popen([*cmd, self.stream], cwd=root, env=env,
                                         stdin=subprocess.PIPE, stdout=subprocess.PIPE)
            self.interrupt = False
            self.shortcut = None

    bins = root / "bin"
    shutil.copytree(BIN, bins)
    with session(root, bins) as (cmd, env):
        if window is Window:
            terminal(cmd, env)
            outside = subprocess.run([*cmd, "--profile", root / "another", "--line"], input=b"",
                                     capture_output=True, env=env, timeout=10)
            assert outside.returncode and not (root / "another").exists()
        with Sidebar(root, cmd, env) as p:
            open_apps(p, bins)


def system(p, label):
    controls = p.view["companion"]["controls"]
    expected = SYSTEM if p.view["mode"] == "Network" else [s for s in SYSTEM if s != "Resources"]
    assert [c["Button"][1] for c in controls] == expected, controls
    p.send("home-activate", id=controls[expected.index(label)]["Button"][0])


def inspect_running(p, notes, reader):
    p.send("inspect")
    draft = next(row for row in p.view["inspector"]["rows"] if row["cells"][2] == "Draft")
    p.send("inspect-choose", id=draft["id"])
    selected = p.view["inspector"]["selection_id"]
    p.send("switch-page", id=0)
    assert p.view["inspector"]["selection_id"] == selected
    assert p.view["inspector"]["selected"] == draft["key"]
    if hasattr(p, "desk"):
        p.desk.inspector.filter.set_text("Draft")
    p.send("switch-page", id=1)
    panel = p.view["inspector"]
    assert p.view["instance"] == reader and p.view["release_digest"] in panel["title"], panel["title"]
    assert panel["selection_id"] != selected and panel["parent_id"] is None
    assert panel["selected"] is None and "Notes" not in str(panel["details"])
    assert all(row["cells"][1] != "Notes" for row in panel["rows"])
    if hasattr(p, "desk"):
        assert not p.desk.inspector.filter.get_text()
    inspect_choose(p, "Overview")
    p.send("switch-page", id=1)
    panel = p.view["inspector"]
    assert panel["active"] == "Overview" and p.view["instance"] == notes
    assert [row["cells"][:2] for row in panel["rows"]] == [["Notes", str(notes)]]
    inspect_choose(p, "All activity")
    for page in (reader, notes):
        p.send("switch-page", id=1)
        assert p.view["instance"] == page and p.view["inspector"]["title"].startswith("All activity")
    inspect_choose(p, "Close")


def running_order(p, *names):
    rows = p.view["running"]
    assert [row["name"] for row in rows] == list(names), rows
    assert [row["name"] for row in rows if row["active"]] == list(names[:1]), rows
    if hasattr(p, "desk"):
        assert [i for i, (button, _) in enumerate(p.desk.running_buttons)
                if button.has_css_class("current")] == ([0] if names else [])


def switch_apps(p, catalogue):
    first = p.view["instance"]
    system(p, "Applications")
    p.send("choose", id=catalogue.index("Notes"))
    assert p.view["instance"] == first and len(p.view["running"]) == 1
    p.contains("Bring a chair")
    system(p, "Applications")
    p.send("choose", id=catalogue.index("Reader"))
    second = p.view["instance"]
    system(p, "Applications")
    p.send("choose", id=catalogue.index("Reader"))
    assert p.view["instance"] == second
    assert [(row["name"], row["page"], row["active"]) for row in p.view["running"]] == [
        ("Reader", second, True), ("Notes", first, False)]
    assert "chair" not in str(p.view["running"]) and "running" not in p.view["companion"]
    if hasattr(p, "desk"):
        switches = [switch.get_child().get_text() for switch, _ in p.desk.running_buttons]
        assert switches == ["Reader", "Notes"]
        old_close = p.desk.running_buttons[1][1]
    old = p.view["ticket"]
    p.send("switch-page", id=1)
    assert p.view["instance"] == first
    p.contains("Bring a chair")
    if hasattr(p, "desk"):
        old_close.emit("clicked")
        assert not p.actions
    p.send("close-page", ticket=old, id=1)
    assert p.view["kind"] == "form" and p.view["instance"] == first
    inspect_running(p, first, second)
    system(p, "System Manager")
    inspect_choose(p, "App limits")
    inspect_row(p, "Reader ")
    assert "one worker per app" in p.view["inspector"]["status"]
    assert [r["cells"][0] for r in p.view["inspector"]["rows"]] == [
        "CPU per 100 ms", "Background playback"]
    inspect_row(p, "CPU per 100 ms")
    inspect_row(p, "20 ms")
    inspect_choose(p, "Back")
    limits = {r["cells"][0].split()[0]: r["cells"][1:] for r in p.view["inspector"]["rows"]}
    assert limits["Reader"] == ["1/1", "20 ms", "Allowed", "Custom"]
    assert limits["Notes"] == ["1/1", "80 ms", "Allowed", "Desktop"]
    inspect_choose(p, "Activity")
    draft = next(row for row in p.view["inspector"]["rows"] if row["cells"][2] == "Draft")
    p.send("inspect-choose", id=draft["id"])
    selected = p.view["inspector"]["selection_id"]
    if hasattr(p, "desk"):
        p.desk.inspector.filter.set_text("Draft")
    running_order(p, "System Manager", "Notes", "Reader")
    # Even the page already underneath the workspace must come to the front.
    old = p.view["ticket"]
    p.send("switch-page", id=1)
    running_order(p, "Notes", "System Manager", "Reader")
    assert p.view["instance"] == first and "inspector" not in p.view
    p.contains("Bring a chair")
    p.send("close-page", ticket=old, id=0)
    running_order(p, "Notes", "System Manager", "Reader")
    p.send("switch-page", id=1)
    assert p.view["inspector"]["selection_id"] == selected
    assert p.view["inspector"]["selected"] == draft["key"]
    if hasattr(p, "desk"):
        assert p.desk.inspector.filter.get_text() == "Draft"
    p.send("switch-page", id=2)
    running_order(p, "Reader", "System Manager", "Notes")
    assert p.view["instance"] == second and "inspector" not in p.view
    if hasattr(p, "desk"):
        p.previous()
        assert p.view["inspector"]["selection_id"] == selected
        p.previous()
        running_order(p, "Reader", "System Manager", "Notes")
    p.send("switch-page", id=2)
    running_order(p, "Notes", "Reader", "System Manager")
    system(p, "System Manager")
    assert p.view["inspector"]["selection_id"] == selected
    inspect_choose(p, "Compact Inspector")
    assert p.view["release_digest"] in p.view["inspector"]["title"]
    inspect_choose(p, "Close")
    running_order(p, "Notes", "Reader")
    system(p, "System Manager")
    p.send("switch-page", id=1)
    p.send("inspect")
    compact = p.view["inspector"]["selection_id"]
    p.send("close-page", id=1)
    running_order(p, "Notes", "Reader")
    assert p.view["inspector"]["selection_id"] == compact
    inspect_choose(p, "Close")
    p.send("host")
    p.send("switch-page", id=1)
    assert p.view["instance"] == second
    p.send("close-page", id=1)
    p.contains(f"Page {first}")
    p.send("switch-page", ticket=p.view["ticket"], id=1)
    assert p.view["kind"] == "review"
    p.decide(False)
    assert len(p.view["running"]) == 2
    p.send("switch-page", id=1)
    p.send("close-page", id=1)
    p.decide()
    assert [row["page"] for row in p.view["running"]] == [first]
    p.contains("Bring a chair")
    system(p, "Applications")
    p.send("choose", id=catalogue.index("Reader"))
    assert p.view["instance"] != second
    p.send("close-page", id=0)
    p.decide()
    if p.view["title"] == "Applications":
        p.send("switch-page", id=0)
    assert p.view["instance"] == first and len(p.view["running"]) == 1
    p.contains("Bring a chair")


def open_apps(p, bins):
    members = tomllib.loads((ROOT / "applications/Cargo.toml").read_text())["workspace"]["members"]
    expected = set(members) - {"sidebar", "shortcuts"}
    pins = {row["app"]: row["sha256"] for row in json.loads((bins / "admissions.json").read_bytes())}
    assert {name.lower() for name in pins} == set(members)
    assert p.view["title"] == "Applications" and p.view["playground"]
    assert p.view["networks"] == [dict(label="Personal", current=False), dict(label="Home", current=True)]
    catalogue = p.view["rows"]
    p.send("back")
    assert p.view["rows"] == catalogue and not p.view["navigating"]
    assert not p.view["running"]
    p.send("host")
    system(p, "System Manager")
    assert p.view["inspector"]["active"] == "Running"
    running_order(p, "System Manager")
    assert p.view["running"][0]["page"] is None
    inspect_row(p, "System Manager")
    assert "no app worker" in str(p.view["inspector"]["details"])
    inspect_choose(p, "Back")
    inspect_choose(p, "Network")
    network = p.view["inspector"]["selection_id"]
    system(p, "Applications")
    assert p.view["rows"] == catalogue
    manager, = p.view["running"]
    assert not manager["active"]
    system(p, "System Manager")
    assert p.view["inspector"]["selection_id"] == network
    p.send("close-page", id=0)
    assert not p.view["running"] and "inspector" not in p.view and p.view["rows"] == catalogue
    for name in sorted(expected):
        app, = [key for key in pins if key.lower() == name]
        label = app
        assert catalogue.count(label) == 1, catalogue
        p.send("choose", id=catalogue.index(label))
        assert p.view["release_digest"] == pins[app] and p.view["controls"], p.view
        p.send("back")
        assert p.view["rows"] == catalogue
    p.send("choose", id=catalogue.index("Notes"))
    original = p.view["instance"]
    p.change(7, "Bring a chair")
    switch_apps(p, catalogue)
    p.send("activate", id=9)
    p.contains("Saved")
    if hasattr(p, "desk"):
        from window import pump
        desk = p.desk
        assert desk.sidebar_toggle.get_mapped() and desk.companion.scroll.get_mapped()
        # Broadway can map the new pane before its next layout pass.
        # Allocate the default desktop size before measuring rendered labels.
        for _ in range(3):
            desk.root.allocate(890, 740, -1, None)
            pump(60)
        for item in desk.companion.targets.values():
            caption = item.get_child()
            assert caption.get_layout().get_line_count() == 1, (caption.get_text(), caption.get_width())
        ticket = desk.ticket
        desk.sidebar_toggle.emit("clicked")
        pump(80)
        assert not desk.companion.scroll.get_mapped() and desk.sidebar_toggle.get_mapped()
        desk.companion.network_buttons[0].emit("clicked")
        assert desk.ticket == ticket and not p.actions
        p.send("host")
        p.send("back")
        assert not desk.sidebar.get_mapped() and desk.sidebar_toggle.get_mapped()
        desk.sidebar_toggle.emit("clicked")
        pump(80)
        assert desk.companion.scroll.get_mapped() and not p.actions
    system(p, "System Manager")
    inspect_choose(p, "Service usage")
    p.contains("Notes → IDS")
    p.contains(pins["Notes"])
    assert "Bring a chair" not in str(p.view) and "Switch network" not in p.view["rows"]
    inspect_choose(p, "Installed")
    p.contains("starter")
    inspect_choose(p, "Close")
    assert p.view["instance"] == original
    p.contains("Bring a chair")
    system(p, "System Manager")
    inspect_choose(p, "Activity")
    assert p.view["inspector"]["active"] == "All activity"
    assert "Bring a chair" not in str(p.view)
    p.contains("Auto-approved · Notes · Create text")
    assert "View application inventory" not in str(p.view)
    p.contains("1 accepted revisions")
    system(p, "Applications")
    assert p.view["rows"] == catalogue
    p.send("network", id=0)
    assert p.view["kind"] == "review" and "companion" not in p.view
    assert p.view["system"] == SYSTEM and p.view["networks"][1]["current"]
    p.decide(False)
    p.send("network", id=0)
    p.decide()
    assert p.view["mode"] == "Private" and p.view["networks"][0]["current"]
    assert not p.view["running"]
    system(p, "System Manager")
    inspect_choose(p, "Activity")
    assert "Auto-approved" not in str(p.view)
    p.send("network", id=1)
    p.decide()
    assert p.view["mode"] == "Network" and p.view["rows"] == catalogue
    p.send("choose", id=catalogue.index("Files"))
    p.button("Set up library")
    assert p.view["kind"] == "file" and p.view["question"]["choices"] == [["continue", "Continue"]]
    p.send("answer", answer="continue")
    p.contains("Private IDS")
    p.send("back")
    system(p, "Resources")
    p.button("List private channels")
    assert p.view["kind"] == "form" and any(c.get("Button", [None])[0] == 2 for c in p.view["controls"])
    system(p, "System Manager")
    inspect_choose(p, "Activity")
    p.contains("Files Setup")
    p.contains("List channels")
    print(f"Opened {len(expected)} applications, inspected permissions and switched networks")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory(prefix="tn-desk-") as scratch:
        check(Path(scratch))
