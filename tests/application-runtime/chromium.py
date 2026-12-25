"""Optional offline Chromium check for the Rust window channel."""
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import select
import signal
import sys
import tempfile
import time

from desktop_lab import BIN, PACKAGES, require_offline
import presentation


class Pipe:
    """One outstanding DevTools request over private child descriptors."""
    def __init__(self, send, receive):
        self.send = send
        self.receive = receive
        self.sequence = 0
        self.pending = b""

    def call(self, method, session=None, **params):
        self.sequence += 1
        request = dict(id=self.sequence, method=method, params=params)
        if session:
            request["sessionId"] = session
        data = json.dumps(request, ensure_ascii=False).encode() + b"\0"
        assert len(data) <= 512 * 1024
        deadline = time.monotonic() + 8
        while data:
            assert select.select([], [self.send], [], max(0, deadline-time.monotonic()))[1]
            data = data[os.write(self.send, data):]
        while time.monotonic() < deadline:
            while b"\0" not in self.pending:
                assert select.select([self.receive], [], [], max(0, deadline-time.monotonic()))[0]
                more = os.read(self.receive, 32768)
                if not more:
                    raise RuntimeError("Chromium closed its private pipe")
                self.pending += more
                assert len(self.pending) <= 256 * 1024
            part, _, self.pending = self.pending.partition(b"\0")
            response = json.loads(part)
            if "id" not in response:
                continue
            assert response["id"] == self.sequence and "result" in response, response.get("error")
            return response["result"]
        raise TimeoutError(method)


@contextmanager
def chromium():
    # Chromium consumes NUL-separated DevTools messages on fd 3 and replies on fd 4.
    with tempfile.TemporaryDirectory() as work:
        executable = "/usr/lib/chromium/chromium"
        args = [executable, "--headless", "--remote-debugging-pipe", "--user-data-dir=" + work,
                "--no-first-run", "--no-default-browser-check", "--disable-background-networking",
                "--disable-component-update", "--disable-extensions", "--disable-sync",
                "--disable-gpu", "--disable-dev-shm-usage", "about:blank"]
        reader, send = os.pipe()
        receive, writer = os.pipe()
        env = dict(HOME=work, XDG_RUNTIME_DIR=work, LANG="C.UTF-8", PATH="/usr/bin")
        try:
            pid = os.posix_spawn(executable, args, env,
                                 file_actions=[(os.POSIX_SPAWN_DUP2, reader, 3),
                                               (os.POSIX_SPAWN_DUP2, writer, 4)])
        finally:
            os.close(reader)
            os.close(writer)
        try:
            os.set_blocking(send, False)
            yield Pipe(send, receive)
        finally:
            os.close(send)
            os.close(receive)
            for _ in range(100):
                if os.waitpid(pid, os.WNOHANG)[0]:
                    break
                time.sleep(.01)
            else:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)


HERE = Path(__file__).resolve().parent
VIEW = (HERE / "chromium-view.js").read_text()
PAGE = """<!doctype html><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'none';
    style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-src 'none'">
<title>Local application</title>
<style>
body { background:#faf9f3; color:#21362e; height:100dvh; margin:0; display:flex;
       flex-direction:column; font:16px system-ui; overflow-wrap:anywhere }
header, footer { padding:12px; background:#e6eee2 }
h1, p { margin:6px 16px }
main { overflow:auto; padding:18px; white-space:pre-wrap }
main button, label, input, textarea, small { display:block }
textarea { min-height:8em }
input, textarea { width:98%; font:inherit }
button { padding:8px 16px; margin:4px; border-radius:6px }
button.protected { color:#fff; background:#145640; font:bold 17px system-ui }
:focus-visible { outline:3px solid #cc6328 }
</style><body></body>"""


@contextmanager
def browser():
    with chromium() as pipe:
        print(pipe.call("Browser.getVersion")["product"], flush=True)
        target = pipe.call("Target.createTarget", url="about:blank")["targetId"]
        session = pipe.call("Target.attachToTarget", targetId=target, flatten=True)["sessionId"]
        pipe.call("Network.enable", session)
        pipe.call("Network.setBlockedURLs", session, urls=["*"])
        tree = pipe.call("Page.getFrameTree", session)["frameTree"]["frame"]
        assert tree["url"] == "about:blank"
        pipe.call("Page.setDocumentContent", session, frameId=tree["id"], html=PAGE)
        world = pipe.call("Page.createIsolatedWorld", session, frameId=tree["id"])["executionContextId"]

        def invoke(source, args):
            reply = pipe.call("Runtime.callFunctionOn", session, executionContextId=world,
                              functionDeclaration=source, arguments=args, returnByValue=True)
            assert "exceptionDetails" not in reply, reply.get("exceptionDetails")
            return reply["result"]["value"]

        assert invoke(VIEW, []) is True
        functions = {"show": "function(frame){return globalThis.show(frame)}",
                     "exercise": "function(action){return globalThis.exercise(action)}"}
        yield lambda key, data: invoke(functions[key], [dict(value=data)])


@contextmanager
def model():
    import gi
    gi.require_version("JavaScriptCore", "4.1")
    from gi.repository import JavaScriptCore as JS

    context = JS.Context.new()
    setup = (HERE / "chromium-model.js").read_text() + "\n" + VIEW + "\ninstall()"
    assert context.evaluate(setup, -1).to_boolean(), context.get_exception()

    def call(key, data):
        arg = JS.Value.new_from_json(context, json.dumps(data))
        answer = context.get_value(key).function_call([arg])
        if exception := context.get_exception():
            raise ValueError(exception.get_message())
        return json.loads(answer.to_json(0))

    yield call


def trial(driver):
    first = True

    class Window(presentation.Window):
        def __enter__(self):
            self.renderer = driver()
            try:
                self.call = self.renderer.__enter__()
            except BaseException:
                self.proc.kill()
                self.proc.wait()
                raise
            try:
                return super().__enter__()
            except BaseException:
                self.renderer.__exit__(*sys.exc_info())
                raise

        def __exit__(self, *exc):
            try:
                return super().__exit__(*exc)
            finally:
                self.renderer.__exit__(*exc)

        def read(self):
            assert select.select([self.proc.stdout], [], [], 25)[0], "window timeout"
            data = self.proc.stdout.readline(384 * 1024)
            assert data.endswith(b"\n")
            self.view = json.loads(data)
            assert not {"state", "proposal", "handle", "credential"} & self.view.keys()
            if self.view["kind"] == "form" and self.shortcut is not None:
                assert self.view["release_digest"] in releases, self.view["release_digest"]
            # Tickets are opaque u64 values. Don't round-trip through JS numbers.
            frame = dict(self.view, ticket=str(self.view["ticket"]))
            assert self.call("show", frame) is None, "redraw emitted an action"

        def send(self, action, ticket=None, **fields):
            if ticket is not None:
                return super().send(action, ticket, **fields)
            if action == "allow":
                time.sleep(.53)
            result = self.call("exercise", dict(action=action, **fields))
            assert result == dict(ticket=str(self.view["ticket"]), action=action, **fields)
            assert len(json.dumps(result).encode()) < 32 * 1024
            result["ticket"] = int(result["ticket"])
            super().send(**result)

    def open_window(app, person, shortcut, *args, **kwargs):
        nonlocal first
        if first:
            first = False
            probe = Window(app, person, shortcut)
            probe.__enter__()
            try:
                probe.button("Personal feed")
                assert probe.view["kind"] == "review"
                # Simulate renderer loss at a protected decision. Drop the
                # renderer's context and signal EOF to the host without a reply.
                del probe.call
                probe.renderer.__exit__(None, None, None)
                probe.proc.stdin.close()
                assert probe.proc.wait(timeout=8) == 0 and not probe.proc.stdout.read()
            finally:
                if probe.proc.poll() is None:
                    probe.proc.kill()
                    probe.proc.wait()
            for name in ("tn-publications", "tn-works"):
                assert not app.tn("ls", name)["records"]
            print("Renderer loss during review closed the host without a write.", flush=True)
        return Window(app, person, shortcut, *args, **kwargs)

    releases = set()
    for path in [BIN / "tn-app", BIN / "tn-worker", HERE / "chromium-view.js",
                 *(PACKAGES / (name + ".tnapp") for name in ("sidebar", "publisher", "reader"))]:
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        print(path.name, digest, flush=True)
        if path.suffix == ".tnapp":
            releases.add(digest)
    with driver() as call:
        # No guest words, duplicate captions or queued clicks can confer authority.
        frame = dict(kind="form", language="es", direction="ltr", ticket=str(2**63 + 1),
                     title="Prueba", context="Mira", mode="Trial", notice="", theme={},
                     focus=0, rows=[], max_edit_bytes=4,
                     controls=[{"Button": [4, "Ir"]}, {"Button": [7, "Ir"]},
                               {"TextField": dict(id=8, label="Texto", value="")}])
        assert call("show", frame) is None
        assert call("exercise", dict(action="change", id=8, value="🌹a")) is None
        event = dict(action="activate", id=7)
        assert call("exercise", event) == dict(event, ticket=frame["ticket"])
        assert call("exercise", event) is None
        frame.update(kind="review", controls=[], rows=["<b>Sin autorización</b>"],
                     ticket="2", deny_label="Cancelar", allow_label=None)
        assert call("show", frame) is None
        assert call("exercise", dict(action="allow")) is None
        assert call("exercise", dict(action="deny")) == dict(ticket="2", action="deny")
    import a2ui_import
    a2ui_import.window(Window)
    with tempfile.TemporaryDirectory() as tmp:
        presentation.trial(Path(tmp), open_window)


if __name__ == "__main__":
    require_offline()
    if sys.argv[1:] == ["--model"]:
        print("JavaScriptCore widget model only. No browser or layout.", flush=True)
        trial(model)
    else:
        trial(browser)
