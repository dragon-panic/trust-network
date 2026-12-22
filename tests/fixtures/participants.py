"""Disposable participant installations, enrollment and finite agent approvals."""
from contextlib import contextmanager
from hashlib import sha256
import json
import os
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
                    raise SystemExit("Run through tn-ipc-test with IP sockets disabled")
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
    def console(self, args, answers, stop):
        with tempfile.TemporaryFile() as script, tempfile.TemporaryFile() as log:
            script.write(answers)
            script.seek(0)
            with subprocess.Popen([*args, "--console-stdin"], cwd=self.root, env=self.env,
                                  stdin=script, stdout=subprocess.PIPE, stderr=log) as proc:
                try:
                    assert select.select([proc.stdout], [], [], 20)[0], "startup timeout"
                    line = proc.stdout.readline()
                    assert b"ready" in line, line
                    yield line
                    self.tn(*stop)
                    assert proc.wait(timeout=10) == 0
                except BaseException:
                    log.seek(0)
                    print(log.read()[-1300:].decode(errors="replace"))
                    raise
                finally:
                    if proc.poll() is None:
                        proc.kill()
                        proc.wait()

    def operator(self, approvals=0, *options):
        return self.console(["tn", "start", *options], b"yes\n" * approvals, ["stop"])

    def agent(self, approvals=0, *options):
        return self.console(["tn-agent", "serve", *options], self.password + b"yes\n" * approvals,
                            ["agent", "lock"])


def install(root, bins, name):
    location = root / name
    location.mkdir(mode=0o700)
    app = Installation(location, bins)
    app.tn("init", "--network", name, "--console-stdin", data=app.password * 2)
    return app


def join(source, target, name, *options):
    offer = source.tn("network", "invite", name, *options)
    inspected = target.tn("network", "join", "--inspect", "--link", offer["link"])
    assert inspected["fingerprint"] == offer["fingerprint"]
    result = target.tn("network", "join", "--name", name, "--link", offer["link"],
                       "--fingerprint", offer["fingerprint"])
    assert not result["enrolled"]
    return offer


def note(app, name, network, value):
    app.tn("persona", "create", name)
    app.tn("network", "enroll", name, "--network", network)
    app.tn("context", "use", f"{name}@{network}")
    app.tn("collection", "create", "notes", "--schema", "personal/note/1")
    assert not app.tn("collections")["incomplete"]
    address = "notes/" + sha256(b"Friday").hexdigest()
    (app.root / "entry").write_text(value)
    app.tn("put", address, "entry", "--schema", "personal/note/1", "--expected", "0")
    assert app.tn("get", address)["value"] == value
    return address


def grant(app, network, address, subject):
    for service in (app.tn("whoami")["network"], app.tn("status")["storage"]):
        app.tn("network", "permit", network, subject, service)
    app.tn("access", "lookup", "notes", subject, "--allow")
    return app.tn("access", "grant", address, subject, "--through", "2100000000")["grant"]


@contextmanager
def agent(tn, home, decisions, *options):
    """Disposable fixture. All scripted approvals end before interactive browsing."""
    command = [tn.with_name("tn-agent"), "--home", home, "--console-stdin"]
    secret = secrets.token_hex(32).encode() + b"\n"
    subprocess.run([*command, "init"], input=secret * 2, check=True, stderr=subprocess.PIPE)
    with subprocess.Popen([*command, "serve", *options], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as process:
        try:
            process.stdin.write(secret + decisions)
            process.stdin.close()
            assert process.stdout.readline() == b"ready\n", process.stderr.read()
            yield
        finally:
            process.terminate()
