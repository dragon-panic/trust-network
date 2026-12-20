"""Run Mira's local note journey with disposable homes and finite approvals."""
from contextlib import contextmanager
from hashlib import sha256
import json
import os
from pathlib import Path
import secrets
import select
import socket
import subprocess
import tempfile


def require_offline():
    for family in (socket.AF_INET, socket.AF_INET6):
        for kind in (socket.SOCK_STREAM, socket.SOCK_DGRAM):
            try:
                with socket.socket(family, kind):
                    raise SystemExit("Run tn-ipc-test experiment experiments/network/local.py with IP sockets disabled")
            except PermissionError:
                pass


class Installation:
    def __init__(self, root, bins):
        self.root = root
        self.home = root / "client"
        self.env = dict(os.environ, TN_HOME=str(self.home), PATH=f"{bins}:{os.environ['PATH']}")
        self.env.pop("TN_AGENT_SOCKET", None)
        self.password = secrets.token_hex(24).encode() + b"\n"

    def run(self, *args, data=b""):
        return subprocess.run(["tn", *args], cwd=self.root, env=self.env, input=data,
                              stdout=subprocess.PIPE, timeout=30, check=True).stdout

    def tn(self, *args, data=b""):
        return json.loads(self.run("-o", "json", *args, data=data))

    @contextmanager
    def console(self, command, answers, stop):
        with subprocess.Popen([*command, "--console-stdin"], cwd=self.root, env=self.env,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE) as proc:
            try:
                proc.stdin.write(answers)
                proc.stdin.close()
                assert select.select([proc.stdout], [], [], 20)[0], "startup timeout"
                assert b"ready" in proc.stdout.readline(), "console failed to start"
                yield
                self.tn(*stop)
                assert proc.wait(timeout=10) == 0
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()

    def operator(self, approvals=0):
        return self.console(["tn", "start"], b"yes\n" * approvals, ["stop"])

    def agent(self, approvals=0):
        return self.console(["tn-agent", "serve"], self.password + b"yes\n" * approvals, ["agent", "lock"])


def trial(root, bins, consumer, routed):
    app = Installation(root, bins)
    for command in ("init", "start", "status", "stop", "network enroll", "collection create"):
        assert b"Usage:" in app.run(*command.split(), "--help")
    args = ["--routed"] if routed else []
    pins = app.tn("init", "--network", "home", "--console-stdin", *args, data=app.password * 2)
    assert bool(pins["network"].get("local_routes")) == routed
    address = "notes/" + sha256(b"Friday").hexdigest()
    with app.operator(2), app.agent(3):
        status = app.tn("status")
        assert status["status"] == "ready"
        app.tn("persona", "create", "personal")
        app.tn("network", "enroll", "personal", "--network", "home")
        app.tn("persona", "use", "personal", "--network", "home")
        who = app.tn("whoami")
        assert who["context"] == "personal@home"
        app.tn("collection", "create", "notes", "--schema", "personal/note/1")
        assert not app.tn("collections")["incomplete"]
        app.tn("service", "add", "desk", status["storage"], "--profile", "ids/2")
        app.tn("service", "default", "desk", "--profile", "ids/2")
        app.tn("app", "remember", "tn")
        app.tn("app", "default", "tn", "--schema", "personal/note/1")
        desk = app.tn("service", "show", "desk", "--refresh")
        assert desk["status"] == "verified"
        if routed:
            assert json.loads(desk["endpoint"])["method"] == "tn-route/1"
            assert str(root) not in desk["endpoint"]
        preview = ["service", "preview", "notes", "--schema", "personal/note/1"]
        assert not app.tn(*preview)["executed"]
        assert app.tn(*preview, "--execute")["executed"]
        (root / "friday.txt").write_bytes(b"Meet at the orchard")
        app.tn("put", address, "friday.txt", "--schema", "personal/note/1", "--expected", "0")
        assert b"Meet at the orchard" in app.run("get", address)
        original = app.tn("describe", "item", address)["evidence"]
    assert app.tn("status")["status"] == "stopped"
    with app.operator(), app.agent():
        assert app.tn("status")["network"] == pins["network"]
        assert app.tn("whoami") == who
        assert app.tn("context", "show")["last_check"]["desk"] == "verified"
        assert app.tn("context", "export", "--include", "services,apps")["preferences"]["apps"] == ["tn"]
        assert app.tn("get", address)["value"] == "Meet at the orchard"
        assert app.tn("describe", "item", address)["evidence"] == original
        public = root / "attachment.json"
        public.write_bytes((app.home / "operator/network/attachment.json").read_bytes())
        subprocess.run([consumer, public, "--personal", who["identity"]], check=True, timeout=15)
        print("Verified personal@home after restart. Same note, signature and IDS receipt.")


if __name__ == "__main__":
    require_offline()
    bins = Path("target/debug").resolve()
    outside = bins.parent / "sdk-consumer"
    subprocess.run(["cargo", "build", "--locked", "--offline", "--manifest-path",
                    "tests/architecture/consumer/Cargo.toml", "--target-dir", outside], check=True)
    for routed in (False, True):
        with tempfile.TemporaryDirectory() as folder:
            trial(Path(folder), bins, outside / "debug/outside-client", routed)
