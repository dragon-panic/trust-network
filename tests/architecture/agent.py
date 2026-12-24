"""Exercise custody across process boundaries using disposable lab keys only."""
from contextlib import contextmanager
from pathlib import Path
import json
import os
import pty
import select
import signal
import socket
import subprocess
import sys
import uuid

HERE = Path(__file__).resolve()
sys.path.insert(0, str(HERE.parents[2] / "interop"))
import wire


def external(fixture):
    # A separate process stands in for a device adapter.
    profile, schema, issuer, body = json.load(sys.stdin)
    assert profile == "trust-internet-lab/1" and schema == "ncs/connect/2"
    claim = wire.sign(json.loads(fixture.read_bytes()), schema, body)
    sys.stdout.buffer.write(bytes(claim["signature"]))


def run(*args, data=b"", ok=True):
    result = subprocess.run(args, input=data, capture_output=True, timeout=15)
    assert (result.returncode == 0) == ok, (args, result.stderr)
    if ok:
        return result.stdout
    assert not result.stdout
    return result.stderr


def terminal(bins, root):
    """Follow the two-terminal guide with a real controlling terminal."""
    home = root / "interactive"
    tn = [bins / "tn", "--home", home, "-o", "json"]
    password = b"terminal test passphrase"
    backup_secret = b"disposable restore passphrase"

    @contextmanager
    def session(command):
        pid, fd = pty.fork()
        if not pid:
            os.execv(bins / "tn-agent", ["tn-agent", "--home", str(home), command])

        def expect(prompt):
            output = bytearray()
            while prompt not in output:
                assert select.select([fd], [], [], 10)[0], "console timed out"
                output.extend(os.read(fd, 4096))
            assert password not in output and backup_secret not in output, "passphrase echoed"
            return output

        try:
            for prompt in ([b"New passphrase", b"Repeat passphrase"] if command == "init"
                           else [b"Passphrase"]):
                expect(prompt)
                os.write(fd, password + b"\n")
            if command == "serve":
                expect(b"ready")
            yield expect, fd
            assert select.select([fd], [], [], 10)[0], "console did not close"
            # Drain the terminal through EOF, including the last password entry.
            while select.select([fd], [], [], 2)[0]:
                try:
                    data = os.read(fd, 4096)
                except OSError:
                    break  # Linux reports EIO on a closed pty
                assert password not in data
                if not data:
                    break
            status = os.waitpid(pid, os.WNOHANG)
            if status[0] == 0:
                status = os.waitpid(pid, 0)
            pid = None
            assert status[1] == 0, status
        finally:
            os.close(fd)
            if pid:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)

    with session("init"):
        pass
    with session("serve") as (expect, fd):
        assert json.loads(run(*tn, "agent", "status"))["keys"] == 0
        for args, key, approve in [
            (["identity", "create", "mira"], b"initial", True),
            (["key", "create", "mira", "winter"], b"winter", False),
            (["key", "create", "mira", "winter"], b"winter", True),
        ]:
            with subprocess.Popen([*tn, *args], stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE) as app:
                try:
                    details = expect(b"Type yes")
                    assert b"mira/" + key in details
                    os.write(fd, b"yes\n" if approve else b"\n")
                    output, _ = app.communicate(timeout=5)
                    assert (app.returncode == 0) == approve
                    assert bool(output) == approve
                finally:
                    if app.poll() is None:
                        app.kill()
        keys = json.loads(run(*tn, "key", "list", "mira"))
        assert len(keys) == 2 and keys[0]["credential"]["id"] == keys[1]["credential"]["id"]
        package = home / "winter"
        with subprocess.Popen([*tn, "key", "backup", "mira", "winter", "--file", package],
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as app:
            assert b"mira/winter" in expect(b"Type yes")
            os.write(fd, b"yes\n")
            for prompt in [b"New passphrase", b"Repeat passphrase"]:
                expect(prompt)
                os.write(fd, backup_secret + b"\n")
            output, errors = app.communicate(timeout=10)
            assert app.returncode == 0, errors
            assert backup_secret not in output + errors + package.read_bytes()
            assert b"seed" not in package.read_bytes()
        run(*tn, "agent", "lock")
        run(*tn, "key", "backup", "mira", "initial", "--file", home / "locked", ok=False)
        assert not (home / "locked").exists()


def check(bins, client, root):
    os.environ.pop("TN_AGENT_SOCKET", None)
    terminal(bins, root)
    lab = root / "home"
    attachment = lab / "attachment.json"
    pins = json.loads(attachment.read_bytes())["roles"]
    wallet = lab / "wallets/mira.json"
    original = wallet.read_bytes()
    home = root / "custody"
    sock = home / "agent.sock"
    log = home / "audit.jsonl"
    vault = home / "vault.json"
    agent = [bins / "tn-agent", "--home", home, "--console-stdin"]
    tn = [bins / "tn", "--home", home, "-o", "json"]
    query = [client, attachment, "--agent", sock, bins / "trust-calculator", lab]
    password = b"temporary test passphrase\n"
    policy = root / "policy.json"

    @contextmanager
    def serve(*args, decisions=b"", success=True):
        with subprocess.Popen([*agent, "serve", *args], stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            try:
                child.stdin.write(password + decisions)
                child.stdin.close()
                assert child.stdout.readline() == b"ready\n", child.stderr.read()
                yield child
                if child.poll() is None:
                    child.terminate()
                code = child.wait(timeout=5)
                errors = child.stderr.read()
                assert password.strip() not in errors and b'"seed"' not in errors
                if success:
                    assert code in (0, -15), errors
                else:
                    assert code not in (0, -15), errors
            finally:
                if child.poll() is None:
                    child.kill()

    def request(value):
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(5)
            stream.connect(str(sock))
            with stream.makefile("rwb") as pipe:
                wire.send(pipe, wire.compact(value))
                return json.loads(wire.packet(pipe))

    run(*agent, "init", data=password * 2)
    empty = json.loads(vault.read_bytes())
    run(*agent, "init", data=password * 2, ok=False)
    with serve(decisions=b"no\nyes\nyes\n") as proc:
        for path in (sock, vault, log):
            assert path.stat().st_mode & 0o777 == 0o600
        assert "Err" in request("List")  # Unregistered executable
        assert b"another agent" in run(*agent, "passwd", ok=False)
        run(*tn, "identity", "create", "declined", ok=False)
        assert json.loads(run(*tn, "identity", "list")) == []
        assert json.loads(run(*tn, "identity", "import", "mira", wallet)) == pins["mira"]
        first = json.loads(vault.read_bytes())
        run(*tn, "identity", "create", "mira", ok=False)
        run(*tn, "identity", "create", "jo")
        saved = json.loads(vault.read_bytes())
        assert len({bytes(x["sealed"][:24]) for x in [empty, first, saved]}) == 3
        assert b"seed" not in vault.read_bytes() and b"mira" not in vault.read_bytes()
        assert wallet.read_bytes() == original
        assert json.loads(run(*tn, "agent", "lock"))["status"] == "locked"
        assert proc.wait(timeout=3) == 0
    assert not sock.exists()
    # A pre-existing plaintext wallet must never become an implicit fallback.
    legacy = home / "identities/mira/initial"
    legacy.parent.mkdir(parents=True)
    legacy.write_bytes(original)
    run(*tn, "identity", "show", "mira", ok=False)
    assert legacy.read_bytes() == original
    backup = vault.read_bytes()
    saved["sealed"][-1] ^= 1
    vault.write_bytes(wire.compact(saved))
    run(*agent, "serve", data=password, ok=False)
    vault.write_bytes(backup)
    new = b"another test passphrase\n"
    run(*agent, "passwd", data=password + new * 2)
    assert json.loads(vault.read_bytes())["salt"] != empty["salt"]
    run(*agent, "serve", data=password, ok=False)
    password = new
    with serve("--idle-seconds", "1") as proc:
        assert json.loads(run(*tn, "identity", "show", "mira")) == pins["mira"]
        assert proc.wait(timeout=4) == 0
    assert not sock.exists()

    network = str(uuid.UUID(bytes=bytes(pins["network"]["id"])))
    scope = {"identity": "mira", "key": "initial", "issuer": pins["network"], "service": pins["calculator"]}
    outside = {"name": "calculator", "interactive": True, "program": str(client), "allow": [{"operation": "connect", "scope": scope}]}
    browser = {"name": "tn", "manager": True, "program": str(tn[0]), "allow": [{"operation": "list", "scope": {"identity": "mira"}}]}
    collection = uuid.uuid4()
    record = {"name": "record-test", "manager": True, "program": str(Path(sys.executable).resolve()), "allow": [
        {"operation": "record", "scope": {"identity": "mira", "collection": str(collection),
                                         "schema": "private/note/1"}},
        {"operation": "record", "scope": {"identity": "mira", "collection": str(collection),
                                         "schema": "tn/publication/1"}}]}
    # A network-only restriction cannot authorize even an otherwise valid
    # portable record. The other/type/1 request below must still fail.
    record["allow"].append({"operation": "record", "scope": {"network": network}})
    rules = {"applications": [outside, browser, record]}
    policy.write_bytes(wire.compact(rules))
    configured = ("--policy", policy)
    with serve(*configured, decisions=b"remember mira\nyes\nyes\nno\nyes\n", success=False) as proc:
        assert json.loads(run(*tn, "identity", "list")) == ["mira"]
        # A manager with a filtered inventory cannot use per-rule status
        # to probe for other credentials.
        assert "review" not in json.loads(run(*tn, "program", "show", "calculator"))
        run(*tn, "identity", "create", "another", ok=False)
        assert run(*query).strip() == b"42"
        offset = log.stat().st_size
        run(client, attachment, "--observed-circuit", sock, *query[4:])
        # One unsent introduction, another with two successful calls. The
        # mandatory log cannot distinguish them or report the call count.
        trial = [json.loads(line) for line in log.read_bytes()[offset:].splitlines()]
        assert [e["operation"] for e in trial] == ["choose", "activate", "connect", "connect"]
        assert all(e["peer"] == "Other" and e["decision"] == "allow"
                   and e["request"] is None for e in trial)
        key = {"identity": "mira", "name": "initial", "credential": pins["mira"]}
        body = {"item": {"collection": {"subject": pins["mira"]["id"], "collection": list(collection.bytes)},
                         "key": [1] * 32}, "schema": "private/note/1", "revision": 1,
                "content": {"Value": list(b"private content")},
                "inline": {"length": 15, "sha256": wire.digest(b"private content")}}

        def sign(schema="ids/record/2", content=None):
            return request({"Sign": {"key": key, "schema": schema, "body": content or wire.compact(body).decode()}})

        # The caller can embed declaration bytes in a permitted listing. The agent
        # signs only the enclosing IDS record, even under the same publisher key.
        component = b"\0asm\x0d\0\x01\0"
        declaration = wire.compact({
            "network": pins["network"]["id"], "subject": pins["mira"]["id"],
            "publisher": pins["mira"]["key"], "app": "Editor", "sequence": 1,
            "release": "1.0.0", "description": "", "state": "private-1",
            "world": "sandbox", "interface": "tn:host@1.0.0",
            "features": [], "optional": [], "offers": [],
            "length": len(component), "sha256": wire.digest(component),
        })
        code = b"tn-application-v1\0" + declaration
        assert "Err" in request({"SignRaw": {"key": key, "bytes": list(code)}})
        assert "Err" in sign("tn-application-v1", declaration.decode())
        assert "Err" in sign(content=declaration.decode())
        listing = dict(body, schema="tn/publication/1", content={"Value": list(declaration)},
                       inline={"length": len(declaration), "sha256": wire.digest(declaration)})
        signature = sign(content=wire.compact(listing).decode())["Ok"]["Signature"]
        wire.verify({"issuer": pins["mira"], "signature": signature},
                    "ids/record/2", pins["mira"], listing)
        assert wire.sodium.crypto_sign_verify_detached(
            bytes(signature), code, len(code), bytes(pins["mira"]["key"])) != 0

        assert "Err" in sign("unrecognized/1")
        assert "Err" in sign(content=json.dumps(body))  # noncanonical
        body["schema"] = "other/type/1"
        assert "Err" in sign()
        body["schema"] = "private/note/1"
        assert len(sign()["Ok"]["Signature"]) == 64
        assert "Err" in sign()  # independent refusal for identical request
        log.rename(home / "history")
        log.mkdir()
        # Submit the same record directly. The last confirmation is yes, but
        # the mandatory log is unavailable. Not even a reply header may escape.
        with socket.socket(socket.AF_UNIX) as stream:
            stream.settimeout(5)
            stream.connect(str(sock))
            with stream.makefile("rwb") as pipe:
                wire.send(pipe, wire.compact({"Sign": {"key": key, "schema": "ids/record/2",
                                                       "body": wire.compact(body).decode()}}))
                assert pipe.read(1) == b""
        assert proc.wait(timeout=3) != 0
    log.rmdir()
    (home / "history").rename(log)
    history = log.read_bytes()
    assert all(value not in history for value in (password.strip(), b"seed", b"private/note",
                                                  b"private content", b"signature", b"recipient"))
    events = [json.loads(line) for line in history.splitlines()]
    assert any(e["peer"] is None and e["operation"] == "list" and e["decision"] == "deny"
               for e in events)
    assert any(e["peer"] == "Cli" and e["operation"] == "list" for e in events)
    matching = [e for e in events if e["operation"] == "record"]
    assert all(e["peer"] == "Other" for e in matching)
    assert [e["confirmation"] for e in matching[-3:]] == [None, True, False]
    assert matching[-2]["request"] == matching[-1]["request"]
    assert [e["decision"] for e in matching[-2:]] == ["allow", "deny"]

    # A faulty agent returns a valid signature over a different statement.
    # The SDK must reject it before sending the introduction to the service.
    with socket.socket(socket.AF_UNIX) as server:
        server.bind(str(sock))
        server.listen()
        server.settimeout(5)
        with subprocess.Popen(query, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as app:
            with server.accept()[0] as connection, connection.makefile("rwb") as pipe:
                assert "Choose" in json.loads(wire.packet(pipe))
                wire.send(pipe, wire.compact({"Ok": {"Selected": pins["mira"]["id"]}}))
                assert "Activate" in json.loads(wire.packet(pipe))
                wire.send(pipe, wire.compact({"Ok": {"Ready": {"credential": pins["mira"], "handle": [1]*16}}}))
                req = json.loads(wire.packet(pipe))["SignAs"]
                wrong = json.loads(req["body"])
                wrong["recipient"] = [0] * 32
                claim = wire.sign(json.loads(original), req["schema"], wrong)
                wire.send(pipe, wire.compact({"Ok": {"Signature": claim["signature"]}}))
            output, error = app.communicate(timeout=5)
            assert app.returncode and not output and b"invalid claim signature" in error
    sock.unlink()

    # Lock the signer between two queries on the same live calculator circuit.
    outside["allow"].append({"operation": "lock"})
    policy.write_bytes(wire.compact(rules))
    with serve(*configured) as proc:
        offset = log.stat().st_size
        run(client, attachment, "--lock-circuit", sock, *query[4:])
        assert proc.wait(timeout=5) == 0
        trial = [json.loads(line) for line in log.read_bytes()[offset:].splitlines()]
        assert [e["operation"] for e in trial] == ["choose", "activate", "connect", "connect", "lock"]
        assert all(e["decision"] == "allow" for e in trial)
    outside["allow"].pop()
    scope["service"] = pins["network"]
    policy.write_bytes(wire.compact(rules))
    with serve(*configured):
        assert b"denied connect" in run(*query, ok=False)
    scope["service"] = pins["calculator"]
    # A second, empty vault contains no copy of the external key.
    home = root / "device"
    sock = home / "agent.sock"
    agent[2] = home
    query[3] = sock
    run(*agent, "init", data=password * 2)
    browser["allow"].append({"operation": "backup"})
    tn[2] = home
    for fixture, valid in [(wallet, True), (lab / "wallets/observer.json", False)]:
        rules["external"] = [{"key": key, "program": sys.executable,
                              "args": [str(HERE), "--sign", str(fixture)]}]
        policy.write_bytes(wire.compact(rules))
        with serve(*configured, decisions=b"remember mira\n" if valid else b""):
            if valid:
                assert run(*query).strip() == b"42"
                assert b"denied backup" in run(*tn, "key", "backup", "mira", "initial",
                                               "--file", home / "external", ok=False)
                assert not (home / "external").exists()
            else:
                assert b"denied connect" in run(*query, ok=False)
    # Reusing a label for a different external subject never reuses consent.
    key["credential"] = pins["observer"]
    policy.write_bytes(wire.compact(rules))
    tn[2] = home
    with serve(*configured):
        assert json.loads(run(*tn, "program", "show", "calculator"))["active"] is None
        assert b"denied choose" in run(*query, ok=False)
    print("Verified encrypted custody, policy, confirmations, audit, SDK and external signing")


if __name__ == "__main__":
    if sys.argv[1] == "--sign":
        external(Path(sys.argv[2]))
    else:
        check(*map(Path, sys.argv[1:]))
