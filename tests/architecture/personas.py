"""Exercise the local persona contract with independent Linux executables."""
from contextlib import contextmanager
from pathlib import Path
import json
import os
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import uuid

from agent import run, wire


def guid(credential):
    return str(uuid.UUID(bytes=bytes(credential["id"])))


class Trial:
    def __init__(self, bins, client, root):
        self.root = root
        self.home = root / "agent"
        self.sock = self.home / "agent.sock"
        self.agent = [bins / "tn-agent", "--home", self.home, "--console-stdin"]
        self.password = b"disposable passphrase\n"
        self.manager = [bins / "tn", "--home", self.home, "-o", "json"]
        self.policy = root / "policy.json"
        self.attachment = root / "lab/attachment.json"
        run(bins / "trust-share", "init", self.attachment.parent, "--calculator-only")
        self.pins = json.loads(self.attachment.read_bytes())["roles"]
        self.rules = [{"name": "tn", "program": str(bins / "tn"), "manager": True,
                       "allow": [{"operation": op} for op in ("list", "create", "import", "lock")]}]
        for app in ("calendar", "publisher"):
            folder = root / app
            folder.mkdir(mode=0o700)
            shutil.copy(client, folder / app)
            self.rules.append({"name": app, "program": str(folder / app), "interactive": True,
                               "allow": [{"operation": "create"}, {"operation": "connect", "scope": {
                                   "network": guid(self.pins["network"]), "service": self.pins["calculator"]}}]})
        run(*self.agent, "init", data=self.password * 2)
        with self.serve(b"yes\nyes\n"):
            self.personal = self.tn("persona", "import", "personal", root / "lab/wallets/mira.json")
            self.pen = self.tn("persona", "create", "nightingale")
            assert self.personal["id"] != self.pen["id"] and self.personal["key"] != self.pen["key"]

    def tn(self, *args):
        return json.loads(run(*self.manager, *args))

    def command(self, name, mode="--persona"):
        return [self.root / name / name, self.attachment, mode, self.sock]

    @contextmanager
    def serve(self, decisions=b"", idle=60, unattended=False):
        self.policy.write_bytes(wire.compact({"applications": self.rules}))
        with subprocess.Popen([*self.agent, "serve", "--policy", self.policy, "--idle-seconds", str(idle)],
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            try:
                proc.stdin.write(self.password + decisions)
                proc.stdin.flush()
                if not unattended:
                    proc.stdin.close()
                assert proc.stdout.readline() == b"ready\n", proc.stderr.read()
                yield proc
            finally:
                if proc.poll() is None:
                    proc.terminate()
                proc.wait(timeout=5)
                self.console = proc.stderr.read()

    @contextmanager
    def opened(self, name, expected, mode="--persona"):
        with subprocess.Popen(self.command(name, mode), cwd=self.root / name,
                              env=dict(os.environ, TN_HOME=str(self.root / name)),
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
            def read():
                assert select.select([proc.stdout], [], [], 5)[0], "application timeout"
                result = proc.stdout.readline().strip()
                assert result, proc.stderr.read()
                return result.decode()

            def attempt(role="calculator", allowed=True):
                proc.stdin.write(role.encode() + b"\n")
                proc.stdin.flush()
                assert read() == ("signed" if allowed else "denied")

            try:
                assert read() == guid(expected)
                yield attempt
                proc.stdin.write(b"close\n")
                proc.stdin.flush()
                assert proc.wait(timeout=5) == 0, proc.stderr.read()
                assert not proc.stdout.read() and not proc.stderr.read()
            finally:
                if proc.poll() is None:
                    proc.kill()

    def independent(self):
        with self.serve(b"remember personal\nremember nightingale\n"):
            with self.opened("calendar", self.personal) as calendar, self.opened("publisher", self.pen) as publisher:
                for client in (calendar, publisher):
                    client()
                    client("network", False)
                assert self.tn("app", "show", "publisher")["personas"] == ["nightingale"]
                assert self.tn("app", "show", "calendar")["active"] == "personal"
        assert all(word in self.console for word in [b"calendar", b"publisher", b"Eligible", b"nightingale", b"personal", b"connect"])
        backup = (self.home / "vault.json").read_bytes()
        assert b"nightingale" not in backup and b"publisher" not in backup
        new = b"new passphrase\n"
        run(*self.agent, "passwd", data=self.password + new * 2)
        old, self.password = self.password, new
        with self.serve():
            with self.opened("publisher", self.pen) as sign:
                sign()
                self.tn("agent", "lock")
                sign(allowed=False)
        self.password = old
        (self.home / "vault.json").write_bytes(backup)
        with self.serve(idle=2) as proc:
            with self.opened("publisher", self.pen) as sign:
                assert proc.wait(timeout=5) == 0
                sign(allowed=False)
        self.rules[2]["program"] = str(shutil.copy(self.root / "publisher/publisher", self.root / "renamed"))
        with self.serve():
            assert self.tn("app", "show", "publisher")["active"] is None
            run(self.root / "renamed", self.attachment, "--persona", self.sock, ok=False)
        assert b"Eligible" in self.console

    def choices(self):
        with self.serve(b"once new lark\n\n"):
            output = run(*self.command("publisher"), data=b"calculator\nclose\n")
            lark = self.tn("persona", "show", "lark")
            assert output.splitlines() == [guid(lark).encode(), b"signed"]
            run(*self.command("publisher"), ok=False)
            assert not self.tn("app", "show", "publisher")["personas"]
        with self.serve(idle=1, unattended=True) as proc:
            run(*self.command("publisher"), ok=False)
            assert proc.wait(timeout=4) == 0
        with self.serve(b"remember lark\n\nonce personal\n"):
            assert self.tn("app", "show", "publisher")["active"] is None
            with self.opened("publisher", lark) as first:
                run(*self.command("publisher", "--different"), ok=False)
                first()
                with self.opened("publisher", self.personal, "--different") as once:
                    first(allowed=False)
                    once()
        with self.serve():
            with self.opened("publisher", lark) as sign:
                sign()
            run(*self.command("calendar"), ok=False)
        # Neither a failed decision log nor a failed save can grant a binding.
        with self.serve(b"yes\n") as proc:
            log = self.home / "audit.jsonl"
            log.rename(self.home / "log-backup")
            log.mkdir()
            run(*self.manager, "app", "bind", "calendar", "personal", ok=False)
            assert proc.wait(timeout=5) != 0
            log.rmdir()
            (self.home / "log-backup").rename(log)
        with self.serve(b"yes\n") as proc:
            assert not self.tn("app", "show", "calendar")["personas"]
            vault = self.home / "vault.json"
            vault.rename(self.home / "backup")
            vault.mkdir()
            run(*self.manager, "app", "bind", "calendar", "personal", ok=False)
            assert proc.wait(timeout=5) != 0
            vault.rmdir()
            (self.home / "backup").rename(vault)
        with self.serve():
            assert not self.tn("app", "show", "calendar")["personas"]

    def switch(self):
        self.rules[2]["interactive"] = False
        with self.serve(b"no\n" + b"yes\n"*7):
            assert len(self.tn("app", "list")) == 3
            run(*self.manager, "app", "bind", "publisher", "nightingale", ok=False)
            run(*self.command("publisher"), ok=False)
            self.tn("app", "bind", "calendar", "personal")
            self.tn("app", "bind", "publisher", "nightingale")
            row = self.tn("app", "bind", "publisher", "personal")
            assert row["active"] == "nightingale" and len(row["personas"]) == 2
            assert [r["operation"] for r in row["effective"]] == ["connect"]
            with self.opened("calendar", self.personal) as calendar, self.opened("publisher", self.pen) as old:
                old()
                self.tn("app", "use", "publisher", "personal")
                old(allowed=False)
                with self.opened("publisher", self.personal) as current:
                    current()
                    self.tn("app", "unbind", "publisher", "personal")
                    current(allowed=False)
                run(*self.command("publisher"), ok=False)
                assert self.tn("app", "show", "publisher")["active"] is None
                self.tn("app", "use", "publisher", "nightingale")
                self.tn("app", "use", "publisher", "--clear")
                run(*self.command("publisher"), ok=False)
                calendar()
        assert b"Eligible" not in self.console

    @contextmanager
    def connection(self):
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(5)
            stream.connect(str(self.sock))
            with stream.makefile("rwb") as pipe:
                def send(value):
                    wire.send(pipe, wire.compact(value))
                    return json.loads(wire.packet(pipe))
                yield send

    def guesses(self):
        choose = {"Choose": {"different": False}}
        with self.serve(b"remember personal\n"):
            with self.connection() as send:
                assert "Err" in send(choose)
            run(*self.command("calendar", "--check-denials"))
            with self.opened("calendar", self.personal) as sign:
                sign()
        assert self.console.count(b"Eligible") == 1
        # A disposable test interpreter is an ordinary client, even with every rule.
        self.rules.append({"name": "probe", "program": str(Path(sys.executable).resolve()),
                           "interactive": True, "allow": [{"operation": op} for op in
                           ("connect", "create", "import", "list", "rotate", "register", "record")]})
        second = shutil.copy(sys.executable, self.root / "second-probe")
        self.rules.append({"name": "second", "program": str(second), "allow": [{"operation": "connect"}]})
        with self.serve(b"once nightingale\nonce personal\n"):
            for value in ["List", "Applications", {"Choose": {"different": False, "application": "calendar"}},
                          {"Manage": {"application": "publisher", "change": {"Bind": "personal"}}},
                          {"Create": {"identity": "personal", "name": "winter"}},
                          {"Import": {"identity": "new", "name": "initial", "path": "/missing"}}]:
                with self.connection() as send:
                    assert "Err" in send(value)
            body = wire.compact({"profile": "trust-internet/circuit-json-secretbox/1",
                                 "service_profile": "addition/1", "network": self.pins["network"]["id"], "service": self.pins["calculator"],
                                 "recipient": [2]*32}).decode()
            statement = {"schema": "ncs/connect/1", "body": body}
            for name in ("personal", "missing"):
                key = {"identity": name, "name": "initial", "credential": self.personal}
                with self.connection() as send:
                    assert send({"Sign": dict(statement, key=key)}) == {"Err": "agent denied connect"}
            def activate(send, credential):
                assert send(choose) == {"Ok": {"Selected": credential["id"]}}
                ready = send({"Activate": {"recognized": None}})["Ok"]["Ready"]
                token = ready.pop("handle")
                assert ready == {"credential": credential}
                return token
            with self.connection() as send:
                token = activate(send, self.pen)
                request = {"SignAs": dict(statement, handle=token)}
                replay = run(second, Path(__file__).resolve(), "--replay", self.sock, data=wire.compact(request))
                assert json.loads(replay) == {"Err": "agent denied connect"}
                assert "Signature" in send(request)["Ok"]
            with self.connection() as send:
                other = activate(send, self.personal)
                assert token != other
                assert "Err" in send({"SignAs": dict(statement, handle=token)})
                assert "Signature" in send({"SignAs": dict(statement, handle=other)})["Ok"]
            with self.connection() as send:
                assert "Err" in send({"SignAs": dict(statement, handle=other)})
        history = (self.home / "audit.jsonl").read_text()
        assert all(secret not in history for secret in ("nightingale", "personal", str(token), str(other)))


def main(bins, client, cases):
    os.environ.pop("TN_AGENT_SOCKET", None)
    for case in cases or ["independent", "choices", "switch", "guesses"]:
        with tempfile.TemporaryDirectory(prefix="personas-") as temp:
            trial = Trial(bins, client, Path(temp))
            getattr(trial, case)()
            if os.getenv("TN_TEST_DECISIONS"):
                print((trial.home / "audit.jsonl").read_text(), end="")
            else:
                print("Verified", case)


if __name__ == "__main__":
    if sys.argv[1] == "--replay":
        with socket.socket(socket.AF_UNIX) as stream:
            stream.connect(sys.argv[2])
            with stream.makefile("rwb") as pipe:
                wire.send(pipe, sys.stdin.buffer.read())
                sys.stdout.buffer.write(wire.packet(pipe))
    else:
        main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(), sys.argv[3:])
