"""Exercise the local persona contract with independent Linux executables."""
from contextlib import ExitStack, contextmanager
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
                                   "issuer": self.pins["network"], "service": self.pins["calculator"]}}]})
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
                assert self.tn("program", "show", "publisher")["personas"] == ["nightingale"]
                assert self.tn("program", "show", "calendar")["active"] == "personal"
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
            assert self.tn("program", "show", "publisher")["active"] is None
            run(self.root / "renamed", self.attachment, "--persona", self.sock, ok=False)
        assert b"Eligible" in self.console

    def observed(self):
        self.rules[1]["allow"].append({"operation": "record", "scope": {"schema": "personal/note/1"}})

        def notes(expected, reason):
            app = self.tn("program", "show", "calendar")
            review = app["review"]
            by_kind = {s["request"]: s for s in review["requests"]}
            assert by_kind["Note"] == {"request": "Note", "supported": True, "rules": [3],
                                       "confirmation": True, "availability": expected, "reason": reason}
            assert by_kind["Introduction"]["rules"] == [2]
            assert not by_kind["Introduction"]["confirmation"]
            assert by_kind["Order"]["availability"] == "Denied"
            assert not by_kind["CollectionReader"]["supported"]
            return review["activated"]

        with self.serve(b"remember personal\nyes\nno\n"):
            assert notes("Unknown", "NoSession") == 0
            with self.opened("calendar", self.personal):
                assert notes("Available", "RuleMatches") == 1
                summary = run(*self.manager[:-2], "program", "show", "calendar")
                assert b"Active handles" in summary and b"requires approval" in summary
                run(*self.command("calendar", "--editors"))
        # A remembered default still exists after restart, the handles do not.
        with self.serve():
            assert self.tn("program", "show", "calendar")["active"] == "personal"
            assert notes("Unknown", "NoSession") == 0
        log = (self.home / "audit.jsonl").read_bytes()
        events = [json.loads(line) for line in log.splitlines()]
        records = [e for e in events if e["operation"] == "record"]
        assert [e["confirmation"] for e in records] == [True, False]
        assert all(e["application"] == self.rules[1]["program"] and e["request"] is None
                   and e["peer"] == "Other" for e in records)

    def controls(self):
        calendar = self.rules[1]
        # Both introductions pass the configured allowlist.
        calendar["allow"][1] = {"operation": "connect"}
        calendar["controls"] = [
            {"decision": "block", "rule": {"operation": "connect", "scope": {"service": self.pins["network"]}}},
            {"decision": "ask", "rule": {"operation": "connect"}},
            {"decision": "allow", "rule": {"operation": "connect"}},
        ]
        with self.serve(b"remember personal\nonce\n\nsession\n"):
            with self.opened("calendar", self.personal) as sign:
                view = self.tn("program", "show", "calendar")["review"]
                assert view["requests"][0]["reason"] == "TargetControls"
                assert view["controls"][0]["decision"] == "block"
                sign("network", False)
                sign()
                sign(allowed=False)
                sign()
                sign()
            with self.opened("calendar", self.personal) as again:
                again()
        assert self.console.count(b"Type once or session") == 3
        with self.serve():
            with self.opened("calendar", self.personal) as sign:
                sign(allowed=False)
        assert b"Type once or session" in self.console and b"Eligible" not in self.console
        # The operator remembers the destination, but still confirms each signature.
        calendar["controls"][1:] = [
            {"decision": "allow", "rule": {"operation": "connect", "scope": {"service": self.pins["calculator"]}}}
        ]
        calendar["confirm_connect"] = True
        with self.serve(b"no\nyes\n"):
            with self.opened("calendar", self.personal) as sign:
                sign(allowed=False)
                sign()
        assert b"Type once or session" not in self.console and self.console.count(b"Type yes") == 2
        events = [json.loads(line) for line in (self.home / "audit.jsonl").read_bytes().splitlines()]
        calls = [e for e in events if e["operation"] == "connect"]
        assert [e["decision"] for e in calls] == [
            "deny", "allow", "deny", "allow", "allow", "allow", "deny", "deny", "allow"]
        assert [e["confirmation"] for e in calls] == [None] * 7 + [False, True]

    def choices(self):
        with self.serve(b"once new lark\n\n"):
            output = run(*self.command("publisher"), data=b"calculator\nclose\n")
            lark = self.tn("persona", "show", "lark")
            assert output.splitlines() == [guid(lark).encode(), b"signed"]
            run(*self.command("publisher"), ok=False)
            assert not self.tn("program", "show", "publisher")["personas"]
        with self.serve(idle=1, unattended=True) as proc:
            run(*self.command("publisher"), ok=False)
            assert proc.wait(timeout=4) == 0
        with self.serve(b"remember lark\n\nonce personal\n"):
            assert self.tn("program", "show", "publisher")["active"] is None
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
            run(*self.manager, "program", "bind", "calendar", "personal", ok=False)
            assert proc.wait(timeout=5) != 0
            log.rmdir()
            (self.home / "log-backup").rename(log)
        with self.serve(b"yes\n") as proc:
            assert not self.tn("program", "show", "calendar")["personas"]
            vault = self.home / "vault.json"
            vault.rename(self.home / "backup")
            vault.mkdir()
            run(*self.manager, "program", "bind", "calendar", "personal", ok=False)
            assert proc.wait(timeout=5) != 0
            vault.rmdir()
            (self.home / "backup").rename(vault)
        with self.serve():
            assert not self.tn("program", "show", "calendar")["personas"]

    def switch(self):
        self.rules[2]["interactive"] = False
        with self.serve(b"no\n" + b"yes\n"*7):
            assert len(self.tn("program", "list")) == 3
            # Bundle management cannot consume the pending agent decision.
            run(*self.manager, "app", "bind", "publisher", "nightingale", ok=False)
            run(*self.manager, "program", "bind", "publisher", "nightingale", ok=False)
            run(*self.command("publisher"), ok=False)
            self.tn("program", "bind", "calendar", "personal")
            self.tn("program", "bind", "publisher", "nightingale")
            row = self.tn("program", "bind", "publisher", "personal")
            assert row["active"] == "nightingale" and len(row["personas"]) == 2
            assert [r["operation"] for r in row["effective"]] == ["connect"]
            with self.opened("calendar", self.personal) as calendar, self.opened("publisher", self.pen) as old:
                old()
                self.tn("program", "use", "publisher", "personal")
                old(allowed=False)
                # Two guest editors use independent handles under one executable.
                with self.opened("publisher", self.personal) as notes, self.opened("publisher", self.personal) as quill:
                    notes()
                    quill()
                    assert self.tn("program", "show", "publisher")["review"]["activated"] == 2
                    self.tn("program", "unbind", "publisher", "personal")
                    notes(allowed=False)
                    quill(allowed=False)
                    assert self.tn("program", "show", "publisher")["review"]["activated"] == 0
                    assert self.tn("program", "show", "calendar")["active"] == "personal"
                    calendar()
                run(*self.command("publisher"), ok=False)
                assert self.tn("program", "show", "publisher")["active"] is None
                self.tn("program", "use", "publisher", "nightingale")
                self.tn("program", "use", "publisher", "--clear")
                run(*self.command("publisher"), ok=False)
                calendar()
        assert b"Eligible" not in self.console

    @contextmanager
    def connection(self):
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(5)
            stream.connect(str(self.sock))
            with stream.makefile("rwb", buffering=0) as pipe:
                def send(value):
                    wire.send(pipe, wire.compact(value))
                    packet = wire.packet(pipe)
                    if packet is None:
                        raise EOFError("agent closed the connection")
                    return json.loads(packet)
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
                          {"Create": {"identity": "other", "name": "initial", "fresh": [2]*16}},
                          {"Import": {"identity": "new", "name": "initial", "path": "/missing"}}]:
                with self.connection() as send:
                    assert "Err" in send(value)
            body = wire.compact({"profile": "trust-internet/circuit-json-secretbox/1",
                                 "service_profile": "addition/1", "network": self.pins["network"], "service": self.pins["calculator"],
                                 "recipient": [2]*32}).decode()
            statement = {"schema": "ncs/connect/2", "body": body}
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

    def networks(self):
        self.rules.append({"name": "host", "program": str(Path(sys.executable).resolve()),
                           "interactive": True, "allow": [{"operation": "connect"}]})
        home = self.pins["network"]
        workshop = dict(home, key=self.pins["calculator"]["key"])
        assert home["key"] != workshop["key"]

        def select_persona(send, issuer, credential):
            assert send({"Choose": {"different": False, "network": issuer}}) == {
                "Ok": {"Selected": credential["id"]}}
            ready = send({"Activate": {"recognized": credential}})["Ok"]["Ready"]
            assert ready["credential"] == credential
            return ready["handle"]

        def check(send, handle, issuer, other):
            for destination in (other, issuer):
                route = {"issuer": destination, "provider": None}
                reply = send({"PrepareTask": {"handle": handle, "task": {"Read": route}}})
                assert ("Ok" in reply) == (destination == issuer)
                # Keep the calculator credential identical so only the network key differs.
                for profile, service in (("identity-directory/1", destination),
                                         ("addition/1", self.pins["calculator"])):
                    body = {"profile": wire.PROFILE, "service_profile": profile,
                            "network": destination, "service": service, "recipient": [2] * 32}
                    request = dict(handle=handle, schema="ncs/connect/2", body=wire.compact(body).decode())
                    reply = send({"SignAs": request})
                    assert ("Ok" in reply) == (destination == issuer)

        # A successful unscoped choice must never answer the first scoped request.
        with self.serve(b"remember personal\n\nremember personal\nremember nightingale\n"):
            with self.connection() as send:
                handle = select_persona(send, None, self.personal)
                route = {"issuer": home, "provider": None}
                assert "Err" in send({"PrepareTask": {"handle": handle, "task": {"Read": route}}})
            with self.connection() as send:
                assert "Err" in send({"Choose": {"network": home, "different": False}})
            with self.connection() as a:
                first = select_persona(a, home, self.personal)
                with self.connection() as b:
                    second = select_persona(b, workshop, self.pen)
                    check(a, first, home, workshop)
                    check(b, second, workshop, home)
                    assert "Err" in b({"Check": {"handle": first}})
        assert self.console.count(b"Eligible") == 4

        with self.serve():
            for issuer, expected in ((workshop, self.pen), (home, self.personal)):
                with self.connection() as send:
                    select_persona(send, issuer, expected)
        assert b"Eligible" not in self.console

    def tasks(self):
        """One verified peer keeps two child connections during a persona change."""
        from concurrent.futures import ThreadPoolExecutor
        self.rules.append({"name": "host", "program": str(Path(sys.executable).resolve()),
                           "interactive": True, "allow": [{"operation": "connect"},
                           {"operation": "record", "scope": {"schema": "personal/note/1"}}]})
        issuer, ids = self.pins["network"], self.pins["calculator"]
        route = {"issuer": issuer, "provider": ids}
        item = {"collection": {"subject": self.personal["id"], "collection": wire.guid()},
                "key": wire.digest(b"Friday")}
        value = b"private Friday note"
        record = {"item": item, "schema": "personal/note/1", "revision": 2,
                  "content": {"Value": list(value)},
                  "inline": {"length": len(value), "sha256": wire.digest(value)}}
        edit = {"Edit": {"route": route, "record": wire.digest(wire.compact(record))}}
        lookup = {"profile": "trust-internet/circuit-json-secretbox-restricted/1",
                  "service_profile": "identity-directory/1", "network": issuer,
                  "service": issuer, "recipient": [2] * 32}
        data = dict(lookup, service_profile="ids/2", service=ids)

        def select_persona(send, credential, different=False):
            assert send({"Choose": {"network": issuer, "different": different}}) == {"Ok": {"Selected": credential["id"]}}
            ready = send({"Activate": {"recognized": None}})["Ok"]["Ready"]
            assert ready["credential"] == credential
            return ready["handle"]

        def task(parent, token, child, scope):
            ticket = parent({"PrepareTask": {"handle": token, "task": scope}})["Ok"]["TaskTicket"]
            attach = {"ActivateTask": {"ticket": ticket}}
            ready = child(attach)["Ok"]["Ready"]
            assert ready["credential"] == self.personal
            with self.connection() as replay:
                assert "Err" in replay(attach)
            return ready["handle"]

        def sign(token, body):
            schema = "ncs/connect/2" if "recipient" in body else "ids/record/2"
            return {"SignAs": {"handle": token, "schema": schema, "body": wire.compact(body).decode()}}

        @contextmanager
        def peer():
            # The agent reads the first request immediately on accept.
            # Connect at first use so a child cannot stall its own parent.
            with ExitStack() as stack:
                connection = None

                def send(request):
                    nonlocal connection
                    if connection is None:
                        connection = stack.enter_context(self.connection())
                    return connection(request)
                yield send

        with self.serve(b"remember personal\nno\nyes\nonce nightingale\n"):
            with peer() as read, peer() as write:
                with peer() as parent:
                    persona = select_persona(parent, self.personal)
                    viewer = task(parent, persona, read, {"Read": route})
                    editor = task(parent, persona, write, edit)
                    assert viewer != editor
                    for request in ["List", "Applications", "Lock", sign(editor, lookup),
                                    sign(persona, lookup), sign(viewer, data),
                                    sign(viewer, dict(lookup, profile=wire.PROFILE)),
                                    {"PrepareTask": {"handle": viewer, "task": edit}}]:
                        assert "Err" in read(request)
                    assert "Err" in write(sign(viewer, lookup))
                    with ThreadPoolExecutor(2) as workers:
                        pending = [workers.submit(send, sign(handle, lookup))
                                   for send, handle in [(read, viewer), (write, editor)]]
                        for reply in pending:
                            assert "Signature" in reply.result()["Ok"]
                    assert "Err" in read(sign(viewer, dict(data, service=issuer)))
                    assert "Err" in write(sign(editor, record))
                    for send, token in [(read, viewer), (write, editor)]:
                        assert "Signature" in send(sign(token, data))["Ok"]
                        assert "Err" in send(sign(token, lookup))
                        assert "Err" in send(sign(token, data))
                    assert "Err" in read(sign(viewer, record))
                    assert "Err" in write(sign(editor, dict(record, revision=3)))
                    assert "Err" in write(sign(editor, record))  # agent refusal
                    assert "Signature" in write(sign(editor, record))["Ok"]
                    assert "Err" in write(sign(editor, record))
                    # The verified host still has ordinary access on its own connection.
                    assert "Signature" in parent(sign(persona, dict(lookup, profile=wire.PROFILE)))["Ok"]
                assert "Err" in read({"Check": {"handle": viewer}})
            with peer() as parent, peer() as child, peer() as replacement:
                persona = select_persona(parent, self.personal)
                fresh = task(parent, persona, child, {"Read": route})
                assert fresh != viewer and "Err" in child(sign(viewer, lookup))
                assert "Signature" in child(sign(fresh, lookup))["Ok"]
                new = select_persona(replacement, self.pen, True)
                try:
                    assert "Err" in child(sign(fresh, data))
                except (BrokenPipeError, ConnectionResetError, EOFError):
                    pass  # The agent closes invalidated connections.
                assert "Err" in replacement(sign(fresh, data))
                assert "Ok" in replacement({"Check": {"handle": new}})

        # Close the parent while the agent is waiting on its terminal. A
        # subsequent yes must not release the signature to the surviving child.
        with self.serve(unattended=True) as proc, peer() as child, ThreadPoolExecutor(1) as worker:
            with peer() as parent:
                persona = select_persona(parent, self.personal)
                late = task(parent, persona, child, edit)
                for opening in (lookup, data):
                    assert "Signature" in child(sign(late, opening))["Ok"]
                reply = worker.submit(child, sign(late, record))
                prompt = b""
                while b"Approve this request? Type yes > " not in prompt:
                    assert select.select([proc.stderr], [], [], 5)[0], "missing record prompt"
                    chunk = proc.stderr.read1(4096)
                    assert chunk, "agent exited before confirmation"
                    prompt += chunk
            proc.stdin.write(b"yes\n")
            proc.stdin.flush()
            assert reply.result(timeout=5) == {"Err": "agent denied record"}
        log = (self.home / "audit.jsonl").read_bytes()
        events = [json.loads(line) for line in log.splitlines()]
        records = [e for e in events if e["operation"] == "record"]
        assert [e["confirmation"] for e in records] == [None, None, None, False, True, None, True]
        assert records[-1]["decision"] == "deny"
        assert all(e["request"] is None and e["peer"] == "Other" for e in records)
        for secret in (viewer, editor, fresh, late, item, record["content"]):
            assert wire.compact(secret) not in log


def main(bins, client, cases):
    os.environ.pop("TN_AGENT_SOCKET", None)
    for case in cases or ["independent", "observed", "controls", "choices", "switch", "guesses", "networks", "tasks"]:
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
