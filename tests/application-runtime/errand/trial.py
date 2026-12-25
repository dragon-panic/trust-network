"""A new standalone guest on the frozen desktop and the independent A2UI reader."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from desktop_lab import ROOT
from presentation import Window

sys.path.insert(0, str(ROOT / "guest-kit/compat/a2ui"))
from consumer import Consumer

WASM = Path(__file__).with_name("errand.wasm")
DIGEST = "fed8a9d83cb10a4469a5b7a60f32434f8e9ef4a8f83abc98a2827d7f786f81b0"
DECLARATION = ROOT / "guest-kit/example/examples/errand.json"
ITEM = "Café"


def install(root, host):
    assert host == root / "bin/tn-app"
    assert sha256(WASM.read_bytes()).hexdigest() == DIGEST
    project = root / "developer"
    bundle = root / "errand.tnapp"

    def report(*args):
        return json.loads(subprocess.check_output([host, *args], timeout=10))

    identity = report("dev", "init", project)
    signed = report("dev", "sign", project, DECLARATION, WASM, "1", bundle)
    inspected = report("releases", "inspect", bundle)
    release = sha256(bundle.read_bytes()).hexdigest()
    assert release == signed["sha256"] == inspected["sha256"]
    declaration = inspected["declaration"]
    assert declaration == signed["declaration"]
    assert sha256(bytes(declaration["publisher"])).hexdigest() == identity["key_sha256"]
    assert bytes(declaration["sha256"]).hex() == DIGEST
    assert declaration["app"] == "Errand" and declaration["sequence"] == 1
    assert declaration["features"] == declaration["optional"] == declaration["offers"] == []
    assert "permissions" not in declaration
    assert inspected["text_adapter"] == inspected["broad_features"] == []

    subprocess.run([host, "releases", "approve", bundle, release, "application"], check=True)
    subprocess.run([host, "releases", "install", bundle], check=True)
    assert (host.parent / "packages/errand.tnapp").read_bytes() == bundle.read_bytes()
    print("Errand component", DIGEST, "disposable signed release", release, flush=True)
    return release


def check(root, host, native):
    release = install(root, host)

    def controls(desk):
        assert desk.view["release_digest"] == release and desk.view["kind"] == "form"
        return desk.view["controls"]

    # Compare native edits and activations with a separate, initially empty profile.
    with native("Errand") as desk:
        initial = controls(desk)
        desk.change(0, ITEM)
        edited = controls(desk)
        desk.button("Add to list")
        listed = controls(desk)
        assert listed == [
            {"Heading": "Shopping"},
            {"Group": {"kind": "Section", "label": "Today", "count": 3}},
            {"Group": {"kind": "List", "label": "Market", "count": 1}},
            {"Label": ITEM},
            {"Button": [42, "Edit"]},
        ]
        desk.button("Edit")
        assert controls(desk) == edited

    class Exchange(Window):
        def __init__(self):
            self.interrupt = False
            self.shortcut = "Errand"
            self.proc = subprocess.Popen(
                [host, "--profile", root / "exchange", "--shortcut", self.shortcut, "--a2ui-stream"],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE)

        def read_form(self, expected):
            form = Consumer(self.view["a2ui"])
            assert form.controls == expected == controls(self), self.view
            return form

    with Exchange() as desk:
        form = desk.read_form(initial)
        field, = form.fields.values()
        ticket = desk.view["ticket"]
        message = json.dumps(form.event(form.button("Add to list"), {field: ITEM}))
        desk.send("a2ui", value=message)
        desk.read_form(listed)
    with Exchange() as desk:
        form = desk.read_form(listed)
        desk.send("a2ui", value=json.dumps(form.event(form.button("Edit"))))
        desk.read_form(edited)
        # Add is live again, but the old callback belongs to a different session.
        desk.send("a2ui", ticket=ticket, value=message)
        desk.read_form(edited)
    with Exchange() as desk:
        desk.read_form(edited)
        # The first guest frame has exactly the same field and button as the
        # original session. A recycled frame counter would accept the old Add.
        assert desk.view["ticket"] != ticket
        desk.send("a2ui", ticket=ticket, value=message)
        desk.read_form(edited)
    print("Errand matched the independent A2UI consumer across edit, activation and restart.")


def keyboard(host, terminal):
    args = [host, "--profile", host.parent.parent / "errand-keys", "--shortcut", "Errand"]
    with terminal(*args, size=(24, 64)) as tty:
        tty.frame(None, "Errand")
        tty.frame(b"\r", "Shopping", "Item")
        for character in b"Tea":
            tty.frame(bytes([character]))
        tty.frame(b"\t", "Add to list")
        tty.frame(b"\r", "Tea", "Edit")
        tty.exit(b"\x04")
    result = subprocess.run([*args, "--line"], input="enter\nactivate 42\nquit\n", text=True,
                            capture_output=True, check=True, timeout=10)
    assert "Item: Tea" in result.stdout and "Add to list" in result.stdout, result.stdout
    print("Errand reopened a keyboard entry in line mode.")
