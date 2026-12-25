"""An independent local producer. The only exchange with tn-app is JSON on two pipes."""
from contextlib import contextmanager, ExitStack
import json
import os
import select
import subprocess
import sys

from desktop_lab import BIN, ROOT

KIT = ROOT / "guest-kit/compat/a2ui"
sys.path.insert(0, str(KIT))
sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
from upstream.validate import validate_message
from terminal import Terminal


def load(name):
    return json.loads((KIT / name).read_bytes())


SHOP = load("shopping.json")
ITEM = SHOP["edits"]["_01"]
NOTE = SHOP["edits"]["_1"]
MILLS = load("graphics/text.json")
FORD = load("graphics/selected.json")


class Producer:
    def __init__(self, stack, initial):
        reader, self.send = os.pipe()
        self.receive, writer = os.pipe()
        for fd in (reader, self.send, self.receive, writer):
            stack.callback(os.close, fd)
        self.fds = reader, writer
        self.args = [BIN / "tn-app", "a2ui", "--input", str(reader), "--output", str(writer)]
        self.write(initial)

    def write(self, message):
        data = json.dumps(message, ensure_ascii=False).encode() + b"\n"
        assert len(data) <= 4096
        written = os.write(self.send, data)
        assert written == len(data)

    def quiet(self):
        if select.select([self.receive], [], [], 0)[0]:
            raise AssertionError(("Unexpected producer event", os.read(self.receive, 4096)))

    def reply(self, expected, updates):
        data = b""
        while not data.endswith(b"\n"):
            assert select.select([self.receive], [], [], 5)[0], "Missing A2UI action"
            data += os.read(self.receive, 4096)
            assert len(data) <= 32768
        event = json.loads(data)
        validate_message(event)  # Includes RFC 3339 timestamp syntax and calendar validity.
        event["action"]["timestamp"] = expected["action"]["timestamp"]
        assert event == expected, event
        self.write(updates)

    def start(self, flag, *, stderr=None):
        return subprocess.Popen([*self.args, flag], pass_fds=self.fds,
                                stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr)


@contextmanager
def producer(initial):
    with ExitStack() as stack:
        peer = Producer(stack, initial)
        yield peer
        peer.quiet()


def line(initial, commands, expected, updates, *, rejected=False):
    with producer(initial) as peer, peer.start("--line", stderr=subprocess.PIPE) as proc:
        try:
            proc.stdin.write(commands.encode())
            proc.stdin.flush()
            peer.reply(expected, updates)
            output, diagnostic = proc.communicate(b"quit\n", timeout=5)
            if rejected:
                assert proc.returncode and b"Unsupported or invalid A2UI update" in diagnostic, diagnostic
            else:
                assert proc.returncode == 0, diagnostic
            return output.decode()
        finally:
            proc.kill()


def retire():
    # Delete the live surface, then reuse its ID on a fresh display. Even the
    # exact same first frame must not accept the first display's callback.
    with producer(SHOP["initial"]) as peer, peer.start("--view-stream") as proc:
        try:
            view = json.loads(proc.stdout.readline())
            delayed = json.dumps(dict(ticket=view["ticket"], action="activate", id=2)).encode() + b"\n"
            proc.stdin.write(delayed)
            proc.stdin.flush()
            expected = load("shopping.json")["action"]
            expected["action"]["context"] = {"what": "Pears", "details": ""}
            peer.reply(expected, [SHOP["delete"]])
            assert proc.wait(timeout=5) == 0 and not proc.stdout.read()
        finally:
            proc.kill()
    with producer(SHOP["initial"]) as peer, peer.start("--view-stream") as proc:
        try:
            first = json.loads(proc.stdout.readline())
            assert first["controls"] == view["controls"] and first["ticket"] != view["ticket"]
            proc.stdin.write(delayed)
            proc.stdin.flush()
            assert select.select([proc.stdout, peer.receive], [], [], 5)[0] == [proc.stdout]
            assert json.loads(proc.stdout.readline())["controls"] == first["controls"]
            # A disconnect retires the remaining input without another action.
            proc.stdin.close()
            assert proc.wait(timeout=5) == 0 and not proc.stdout.read()
        finally:
            proc.kill()


def console():
    retire()
    commands = (f'change 0 Wrong list\ncancel\nchange 0 {ITEM}\n'
                f'change-json 1 {json.dumps(NOTE)}\nredraw\nactivate 2\nactivate 2\n')
    output = line(SHOP["initial"], commands, SHOP["action"], SHOP["updates"])
    assert "Added Café" in output and "Add to list" not in output.split("Added Café", 1)[1], output
    # The first update would change the status. A subsequent cross-surface write
    # must reject the whole reply, even with a repeated activation queued.
    bad = load("shopping.json")["updates"]
    bad[1]["updateComponents"]["surfaceId"] = "7"
    assert "Added Café" not in line(SHOP["initial"], commands, SHOP["action"], bad, rejected=True)
    assert "Watermill at the ford" in line(MILLS, "activate 1\n", FORD, [])
    # Reusing the same external ID cannot redirect a queued activation.
    replacement = next(c for c in load("graphics/text.json")["createSurface"]["components"]
                       if c["id"] == "ford")
    replacement["action"]["event"]["name"] = "replace"
    patch = dict(version="1.0", updateComponents=dict(surfaceId="valley", components=[replacement]))
    output = line(MILLS, "activate 1\nactivate 1\nenter\n", FORD, [patch])
    assert "Expired or invalid control" in output and "[3] Watermill at the ford" in output, output
    for flag in ("--line", "--tui"):
        with producer(load("graphics/map.json")) as peer:
            result = subprocess.run([*peer.args, flag], pass_fds=peer.fds, input=b"quit\n",
                                    capture_output=True, timeout=5)
            assert result.returncode and b"Unsupported or invalid A2UI surface" in result.stderr, result
            assert b"Watermill" not in result.stdout

    def paste(text):
        return b"\x1b[200~" + text.encode() + b"\x1b[201~"

    with producer(SHOP["initial"]) as peer, Terminal(
            *peer.args, pass_fds=peer.fds, size=(32, 80)) as tty:
        tty.frame(None, "Pears", "At the market", "Add to list")
        tty.frame(b"\x15")
        tty.frame(paste(ITEM), ITEM)
        tty.frame(b"\t", "Instructions")
        tty.frame(paste(NOTE), "Two bags")
        tty.frame(b"\t", "Add to list")
        peer.quiet()
        os.write(tty.master, b"\r")
        peer.reply(SHOP["action"], SHOP["updates"])
        assert "Add to list" not in tty.frame(None, "Added Café")
        tty.exit(b"\x04")
    with producer(MILLS) as peer, Terminal(*peer.args, pass_fds=peer.fds) as tty:
        tty.frame(None, "Ridge windmill")
        tty.frame(b"\t", "Watermill at the ford")
        os.write(tty.master, b"\r\r")
        peer.reply(FORD, [patch])
        tty.frame(None, "Watermill at the ford")
        peer.quiet()
        tty.exit(b"\x04")
    print("A2UI line and keyboard edits, list selection and unsupported drawing refusal passed.")


def window(renderer):
    class Local(renderer):
        def __init__(self, peer):
            self.peer = peer
            self.shortcut = self.pending = None
            self.interrupt = False
            self.proc = peer.start("--view-stream")

        def read(self):
            if self.pending is not None:
                self.peer.reply(*self.pending)
                self.pending = None
            super().read()
            assert self.view["kind"] == "form" and self.view["local_form"]
            assert not self.view.get("release_digest")
            assert self.view["mode"] == "Local" and self.view["context"] == "No service access"
            self.peer.quiet()

    with producer(SHOP["initial"]) as peer, Local(peer) as display:
        controls = display.view["controls"]
        assert controls[1:3] == [{"Label": "Milk"}, {"Label": "Tea"}], controls
        display.change(0, SHOP["cancel"]["_01"])
        display.send("back")
        assert display.view["controls"] == controls
        display.change(1, NOTE)
        display.change(0, ITEM)
        assert {"Label": ITEM} in display.view["controls"]
        old = display.view["ticket"]
        display.pending = SHOP["action"], SHOP["updates"]
        display.button("Add to list")
        updated = display.view["controls"]
        assert {"Status": "Added Café"} in updated and updated.count({"Label": ITEM}) == 2
        assert not any("Button" in c for c in updated)
        display.send("activate", id=2, ticket=old)
        assert display.view["controls"] == updated

    with producer(MILLS) as peer, Local(peer) as display:
        display.pending = FORD, []
        display.button("Watermill at the ford")
        display.contains("Ridge windmill")

    # The shortcut receives no draft. Its reply changes the destination
    # without replacing the field. A later Post must not inherit the edit.
    roles = load("roles.json")
    feed = next(c for c in roles["createSurface"]["components"] if c["id"] == "feed")
    patch = dict(version="1.0", updateComponents=dict(
        surfaceId="7", components=[dict(feed, destination="feed:Market")]))
    with producer(roles) as peer, Local(peer) as display:
        display.change(2, "Private draft")
        visit = dict(surfaceId="7", sourceComponentId="go", name="visit", context={},
                     timestamp="2026-12-24T12:00:00Z")
        display.pending = dict(version="1.0", action=visit), [patch]
        display.button("Press office")
        field, = [c["Multiline"] for c in display.view["controls"] if "Multiline" in c]
        assert field["value"] == "Meet at the mill" and field["id"] != 2
        post = dict(visit, sourceComponentId="send", name="post", context={"body": "Meet at the mill"})
        display.pending = dict(version="1.0", action=post), []
        display.button("Post publicly to Personal feed")

    # Even with the same caption and action name as the host's review,
    # the button can only tell this producer which component was selected.
    imitation = load("graphics/text.json")
    controls = {c["id"]: c for c in imitation["createSurface"]["components"]}
    controls["fordName"]["text"] = "Allow"
    controls["ford"]["action"]["event"]["name"] = "allow"
    expected = load("graphics/selected.json")
    expected["action"]["name"] = "allow"
    with producer(imitation) as peer, Local(peer) as display:
        before = display.view["controls"]
        display.send("allow", ticket=display.view["ticket"])
        assert display.view["controls"] == before
        display.pending = expected, []
        display.button("Allow")
        assert display.view["controls"] == before
    print(renderer.__name__, "round-tripped A2UI edits, cancellation, reply, stale input and list selection.")
