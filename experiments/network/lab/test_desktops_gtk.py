#!/usr/bin/env python3
"""Map three GTK windows on a private Broadway display against a scripted lab.

Run with ~/.local/bin/tn-ipc-test experiment experiments/network/lab/test_desktops_gtk.py
"""
import base64
import json
import os
from pathlib import Path
import runpy
import signal
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

HERE = Path(__file__).resolve()
ROOT = HERE.parents[3]
LINK = json.loads((ROOT / "interop/publications.json").read_bytes())["home"]
DRAFT = "Orchard 🌳\n" * 300


def backend():
    def send(**event):
        print(json.dumps(event), flush=True)

    def show(name, ticket, control, **extra):
        frame = dict(context=name, mode="Network", title="Test", instance=1, kind="form",
                     ticket=ticket, rows=[], controls=[control], focus=0, preview=False,
                     max_edit_bytes=4000, navigating=False, notice="", **extra)
        raw = json.dumps(frame, ensure_ascii=False).encode() + b"\n"
        for i in range(0, len(raw), 257):
            send(event="output", name=name, data=base64.b64encode(raw[i:i+257]).decode())

    def expect(name, ticket, action, **fields):
        raw = b""
        while not raw.endswith(b"\n"):
            verb, sender, chunk = json.loads(input())
            assert (verb, sender) == ("input", name)
            assert len(chunk) <= 4096
            raw += base64.b64decode(chunk, validate=True)
        assert json.loads(raw) == dict(ticket=ticket, action=action, **fields)

    send(event="desktops", people={}, renderer="gtk")
    address = dict(Address=dict(id=24, label="Feed link", value=LINK))
    editor = dict(TextField=dict(id=100, label="Address", value=""))
    show("Jo", 21, editor)
    expect("Jo", 21, "back")
    show("Mira", 11, address)
    expect("Mira", 11, "copy", id=24)
    show("Mira", 12, address, copied=LINK)
    assert json.loads(input()) == ["close", "Mira"]
    show("Jo", 22, editor)
    expect("Jo", 22, "change", id=100, value=LINK)
    show("Jo", 23, dict(TextField=dict(id=100, label="Address", value=LINK)))
    assert json.loads(input()) == ["restart", "Jo"]
    # An old frame in flight must never reach the replacement window.
    show("Jo", 24, editor, copied="stale")
    send(event="restarted", name="Jo")
    show("Jo", 25, editor)
    expect("Jo", 25, "back")
    show("Lee", 31, dict(Multiline=dict(id=7, label="Note", value="")))
    expect("Lee", 31, "change", id=7, value=DRAFT)
    show("Lee", 32, dict(Multiline=dict(id=7, label="Note", value=DRAFT)))
    assert not sys.stdin.read()
    Path(os.environ["XDG_RUNTIME_DIR"], "done").touch()


def drive(name):
    sys.path.insert(0, str(ROOT / "tests/application-runtime"))
    from window import UI, GLib, JOURNAL, click

    class Scripted(UI["Desktop"]):
        def display(self, frame):
            assert frame["context"] == name
            with patch.object(self.window, "get_clipboard") as clipboard:
                super().display(dict(frame, theme=JOURNAL))
                clipboard.assert_not_called()
            GLib.idle_add(self.act)

        def act(self):
            assert self.window.get_mapped() and name in self.window.get_title()
            match self.ticket:
                case 11:
                    click(self.root, "Copy address to lab")
                case 12:
                    self.window.close()
                case 21:
                    click(self.root, "Paste lab link")
                    assert self.ticket == 21 and not UI["value"](self.targets[0])
                    click(self.root, "Back")
                case 22:
                    click(self.root, "Paste lab link")
                case 23:
                    click(self.root, "Paste lab link")
                    assert self.ticket == 23 and UI["value"](self.targets[0]) == LINK
                    click(self.root, "Restart")
                case 25:
                    click(self.root, "Back")
                case 31:
                    UI["replace"](self.targets[0], DRAFT)
                case 32:
                    assert UI["value"](self.targets[0]) == DRAFT
                    click(self.root, "Quit lab")
                case _:
                    raise AssertionError(self.ticket)

    with patch.dict(UI["main"].__globals__, Desktop=Scripted):
        UI["main"](name)


def check(directory):
    sys.path.insert(0, str(ROOT / "tests/netlab"))
    import gtk_desktops

    fonts = directory / "fonts.conf"
    fonts.write_text(f"<fontconfig><dir>/usr/share/fonts</dir><cachedir>{directory}</cachedir></fontconfig>")
    os.environ.update(XDG_RUNTIME_DIR=str(directory), GDK_BACKEND="broadway", BROADWAY_DISPLAY=":4",
                      GTK_A11Y="none", FONTCONFIG_FILE=str(fonts))
    display = directory / "display"
    daemon = subprocess.Popen(["gtk4-broadwayd", "--unixsocket", display, ":4"])
    try:
        for _ in range(200):
            assert daemon.poll() is None, "Broadway stopped"
            if display.is_socket():
                break
            time.sleep(.01)
        assert display.is_socket()
        # Use the installed-mode CLI against the disposable stand-in. Only
        # the renderer command changes so we can operate its mapped widgets.
        launcher = directory / ".local/bin/tn-net-test"
        launcher.parent.mkdir(parents=True)
        launcher.symlink_to(HERE)
        command = [str(ROOT / "tests/netlab/desktops"), "--installed", "--gtk"]

        def scripted(name):
            return [sys.executable, "-IB", HERE, "window", name]

        signal.alarm(25)
        with patch.object(gtk_desktops, "renderer", scripted), patch.object(sys, "argv", command), \
                patch.dict(os.environ, HOME=str(directory)):
            runpy.run_path(command[0], run_name="__main__")
        assert (directory / "done").exists()
        print("GTK sent Mira’s link to Jo, restarted Jo, accepted Lee’s draft and closed the lab.")
    finally:
        signal.alarm(0)
        daemon.terminate()
        daemon.wait(timeout=5)


if __name__ == "__main__":
    if sys.argv[1:] == ["desktops-gtk", "veth"]:
        backend()
    elif sys.argv[1:2] == ["window"]:
        drive(sys.argv[2])
    else:
        sys.path.insert(0, str(ROOT / "tests/fixtures"))
        from participants import require_offline
        require_offline()
        with tempfile.TemporaryDirectory() as work:
            check(Path(work))
