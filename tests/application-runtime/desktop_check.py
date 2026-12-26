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
sys.path.insert(0, str(HERE.parents[1] / "runtime/tn-app/tests"))
from terminal import Terminal

app = Path(sys.argv[1]).resolve() / "tn-app"
packages = HERE.parents[1] / "applications/fixtures"
switch = "host\nnext\nnext\nnext\nnext\nenter\nnext\nenter\n"
open_notes = "enter\nnext\nenter\nenter\n"


def run(events, directory=packages, *options):
    result = subprocess.run(
        [app, "--demo", "--packages", directory, "--line", *options],
        input=events + "quit\n", text=True, check=True, capture_output=True, timeout=12)
    assert "\x1b" not in result.stdout
    return result.stdout


trace = run("previous\nenter\nno\nenter\nyes\n", packages, "--library")
assert trace.count("Read library overview once?") == 2
assert "Library overview: 3 simulated items" in trace.split("Denied", 1)[1]
assert "list=0 read=0 write=0 pending=false" in trace
trace = run(open_notes + "change 7 Friday at six\nactivate 9\n")
assert "Text: Friday at six" in trace and "Unavailable. Draft retained" in trace
instance, generation = re.findall(r"Frame (\d+) (\d+)", trace)[-2]
trace = run(open_notes + "change 7 Friday at six\nchange 7 second\n"
            f"button {instance} {generation} 9\n")
assert "Expired or invalid control" in trace and "Draft retained" not in trace
trace = run(open_notes + "change 7 hi\x1b[2J\nnav\nchange 7 secret\nnav\n")
assert r"hi\u{1b}[2J" in trace and "secret" not in trace
assert "Go to Personal" in run(switch)
assert "Text: Shortcuts works" in run(switch + open_notes + "change 7 Shortcuts works\n")
with tempfile.TemporaryDirectory() as tmp:
    shutil.copy(packages / "shortcuts.tnapp", tmp)
    shutil.copy(packages / "resources.tnapp", tmp)
    only_home = switch.removesuffix("next\nenter\n") + "enter\n"
    assert "Go to Personal" in run(only_home, tmp)
    # Recover without Sidebar. Shortcuts has no overview, so decline the
    # Resources guest's own list request before approving a fresh activation.
    recovery = "host\nnext\nnext\nnext\nenter\n" + only_home
    request = recovery + "enter\nenter\nenter\nno\n"
    refused = run(request, tmp, "--library")
    assert "Home failed" in refused and "Go to Personal" in refused
    assert "Denied" in refused and "Edit text" not in refused
    assert "list=0 read=0 write=0 pending=false" in refused
    allowed = run(request + "enter\nyes\nhost\nprevious\nenter\n", tmp, "--library")
    assert "Edit text 1 r1" in allowed and "> Exit" in allowed
    assert "list=1 read=0 write=0 pending=false" in allowed
    data = bytearray((packages / "sidebar.tnapp").read_bytes())
    for offset in (0, 74, -1):
        damaged = data.copy()
        damaged[offset] ^= 1
        (Path(tmp) / "sidebar.tnapp").write_bytes(damaged)
        assert "Home failed" in run("", tmp)

with tempfile.TemporaryDirectory() as profile:
    with Terminal(app, "--profile", profile, "--packages", packages, "--shortcut", "Notes",
                  "--shortcut", "Publisher", "--shortcut", "Quill") as t:
        t.frame(None, "Networks", "* Personal", "> Notes")
        t.frame(b"\r", "* Notes", "Text:")
        t.frame(b"\x0e", "> * Personal", "* Notes")
        t.frame(b"\t", "> * Notes")
        assert "Publisher" not in t.frame(b"\t", "* Notes", "> Quill")
        t.exit(b"\x04")

with tempfile.TemporaryDirectory() as profile:
    for retired in ("Observer", "Applications", "NetworkManager"):
        result = subprocess.run(
            [app, "--profile", profile, "--packages", packages, "--shortcut", retired, "--line"],
            input="quit\n", text=True, capture_output=True, timeout=12)
        assert result.returncode != 0 and "Unknown shortcut" in result.stderr, result

    with Terminal(app, "--profile", profile, "--packages", packages,
                  "--home", "shortcuts", "--shortcut", "Notes", size=(24, 48)) as t:
        t.frame(None, "> Go to Notes", "Review", "Go to Permissions", "Go to System Manager")
        t.frame(b"\t", "> Go to Applications")
        t.frame(b"\t", "> Go to Permissions")
        t.frame(b"\t", "> Go to System Manager")
        t.frame(b"\r", "System Manager · Running", "> [Running]", "Network", "Activity")
        t.frame(b"\t", "> Installed")
        t.frame(b"\r", "System Manager · Installed", "starter")
        t.frame(b"\x1b", "> [Running]")
        t.frame(b"\x1b", "> Go to System Manager")
        t.exit(b"\x04")

# Offer the same starting shortcuts on every launch. The participant's
# arrangement should win, and removing a shortcut must leave the app usable.
with tempfile.TemporaryDirectory() as tmp:
    for package in ("sidebar.tnapp", "notes.tnapp"):
        shutil.copy(packages / package, tmp)
    args = [app, "--packages", tmp, "--profile", Path(tmp) / "profile",
            "--shortcut", "Permissions", "--shortcut", "Notes"]
    with Terminal(*args) as t:
        t.frame(None, "> Permissions", "System Manager")
        home = t.frame(b"\r", "* Permissions", "On this device", "> [ Manage local rules ]",
                       "Review this session", "[ By application ]", "[ By service ]", "[ By item ]",
                       "[ Inspect Trust ]", "Playback and jobs")
        assert "[ Publisher ]" not in home and "[ Directory ]" not in home
        assert "Last text request" not in home
        t.frame(b"\r", "Local rules", "No active rules")
        t.frame(b"\x1b", "> [ Manage local rules ]")
        t.frame(b"\t", "> [ Active now ]")
        t.frame(b"\r", "Activity - Active now")
        t.frame(b"\x1b", "> [ Active now ]")
        t.frame(b"\t", "> [ By application ]")
        apps = t.frame(b"\r", "* Permissions", "Permissions / By application", "[ Notes ]",
                       "[ Publisher ]", "[ Reader and Gazette ]")
        assert "[ Directory ]" not in apps
        t.frame(b"\t", "> [ Notes ]")
        t.frame(b"\r", "Activity - Notes")
        t.frame(b"\x1b", "> [ Notes ]")
        t.frame(b"\x1b", "> [ By application ]")
        t.frame(b"\t", "> [ By service ]")
        services = t.frame(b"\r", "Permissions / By service", "[ Archive suppliers ]",
                           "[ Identity data services ]", "[ Identity resolution ]", "[ Signing agent ]")
        assert "[ Notes ]" not in services
        t.frame(b"\t", "> [ Directory ]")
        t.frame(b"\r", "Activity - Directory")
        t.frame(b"\x1b", "> [ Directory ]")
        t.frame(b"\x1b", "> [ By service ]")
        t.frame(b"\t", "> [ By item ]")
        t.frame(b"\r", "No item observations available")
        t.frame(b"\x1b", "> [ By item ]")
        t.frame(b"\t", "> [ Inspect Trust ]")
        t.frame(b"\r", "System Manager ·", "Trust")
        t.frame(b"\x1b", "> [ Inspect Trust ]")
        t.frame(b"\x1b", "> Permissions")
        t.frame(b"\x05", "Organize sidebar", "> 1. Permissions", "2. Notes", "4. System Manager")
        t.frame(b"\r", "Move down")
        t.frame(b"\t", "> Move down")
        t.frame(b"\r", "1. Notes", "> 2. Permissions")
        t.exit(b"\x04")

    with Terminal(*args) as t:
        t.frame(None, "> Notes", "Permissions")
        t.frame(b"\x05", "> 1. Notes")
        t.frame(b"\t", "> 2. Permissions")
        t.frame(b"\r", "Remove from sidebar")
        t.frame(b"\t", "> Move down")
        t.frame(b"\t", "> Remove from sidebar")
        t.frame(b"\r", "2. Applications", "3. System Manager", "> + Permissions")
        t.frame(b"\r", "> Add to sidebar")
        t.frame(b"\x1b", "> + Permissions")
        t.exit(b"\x04")

    with Terminal(*args) as t:
        assert "Permissions" not in t.frame(None, "> Notes", "System Manager")
        t.frame(b"\x0f", "Host settings", "Permissions")
        t.frame(b"\x1b", "> Notes")
        t.frame(b"\t", "> Applications")
        t.frame(b"\r", "> Notes", "Permissions", "System Manager", "Organize sidebar")
        t.frame(b"\t", "> Permissions")
        t.frame(b"\r", "> [ Manage local rules ]")
        t.frame(b"\x1b", "> Permissions")
        t.frame(b"\t", "> System Manager")
        t.frame(b"\r", "System Manager · Running", "> [Running]")
        t.frame(b"\x1b", "> System Manager")
        t.frame(b"\t", "> Organize sidebar")
        t.frame(b"\r", "> 1. Notes")
        t.frame(b"\t", "> 2. Applications")
        t.frame(b"\t", "> 3. System Manager")
        t.frame(b"\t", "> + Permissions")
        t.frame(b"\r", "> Add to sidebar")
        t.frame(b"\r", "> 4. Permissions")
        t.exit(b"\x04")

with Terminal(app, "--demo", "--packages", packages) as t:
    def children():
        pid = t.child.pid
        return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

    assert "Sidebar" not in t.frame(None, "> Personal")
    t.frame(b"\r", "> Resources")
    home, = children()
    t.frame(b"\t", "> Applications")
    t.frame(b"\r", "> Notes")
    t.frame(b"\r", "> Text:", "| _", "[ Save ]", "Ctrl-U", "Clear")
    editor, = children() - {home}
    for key in b"Friday at six":
        t.frame(bytes([key]), "Text:")
    t.frame(b"\t", "Friday at six", "> [ Save ]")
    t.frame(b"\r", "Unavailable. Draft retained")
    os.kill(editor, signal.SIGSTOP)
    t.frame(b"\r", "Worker lost")
    t.frame(b"\r", "Friday at six")
    replacement, = children() - {home}
    assert replacement != editor
    os.kill(home, signal.SIGKILL)
    t.frame(None, "Home failed", "Friday at six")
    t.frame(b"\x0f", "Host settings")
    t.frame(b"\x1b", "Friday at six")
    t.frame(b"\x1b[21~", "Host settings")
    t.exit(b"\x04")
print("Restricted Home replacement, editor input, expired controls and stalled worker recovery passed")
