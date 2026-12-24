"""A disposable loss drill. Only the private controlling terminal sees the kit."""
from contextlib import ExitStack, contextmanager
import json
import os
from pathlib import Path
import pty
import secrets
import select
import shutil
import signal
import subprocess
import sys
import tempfile

from participants import Installation, grant, install, join, note, require_offline

BINS = Path(os.getenv("TN_DRILL_BIN", "target/debug")).resolve()
PYTHON = Path("interop/recovery.py").resolve()


@contextmanager
def host(root, kind):
    route = root / (kind + ".route")
    directory = root / kind
    program = [BINS / "tn-recovery"] if kind == "Rust" else ["python3", PYTHON]
    with subprocess.Popen([*program, directory, "serve"], stdout=subprocess.PIPE) as process:
        try:
            assert select.select([process.stdout], [], [], 10)[0]
            public = process.stdout.readline()
            assert json.loads(public)["body"]["connection"]["method"] == "local-fifo/1"
            route.write_bytes(public)
            yield route
        finally:
            process.terminate()
            process.wait(timeout=10)


class Terminal:
    words = None

    def __init__(self):
        self.old_vault = secrets.token_hex(24).encode()
        self.new_vault = secrets.token_hex(24).encode()

    def run(self, app, *args, fail=False):
        """Keep stdout and stderr separate from prompts and never record the tty."""
        out = app.root / "out"
        err = app.root / "err"
        pid, fd = pty.fork()
        if not pid:
            os.chdir(app.root)
            for fileno, path in [(1, out), (2, err)]:
                os.dup2(os.open(path, os.O_CREAT | os.O_TRUNC | os.O_WRONLY, 0o600), fileno)
            os.execve(BINS / "tn", ["tn", "-o", "json", *args], app.env)
        prompts = [b"Type yes > ", b"Passphrase > ", b"New passphrase > ",
                   b"Repeat passphrase > ", b"Recovery words > ", b"Confirm words > "]
        pending = b""
        try:
            while True:
                assert select.select([fd], [], [], 50)[0], "terminal timeout"
                try:
                    block = os.read(fd, 8192)
                except OSError:
                    break
                if not block:
                    break
                pending += block
                if pending.endswith(prompts[0]):
                    answer = b"yes"
                elif pending.endswith(b"Vault passphrase > "):
                    answer = self.old_vault
                elif args[:2] == ("recover", "activate") and pending.endswith(tuple(prompts[2:4])):
                    answer = self.new_vault
                elif any(pending.endswith(p) for p in prompts[1:4]):
                    answer = app.password.strip()
                elif pending.endswith(prompts[5]):
                    self.words = pending.split(b"Record offline  ")[1].splitlines()[0]
                    assert len(self.words.split()) == 26
                    answer = self.words
                elif pending.endswith(prompts[4]):
                    answer = self.words
                else:
                    continue
                os.write(fd, answer+b"\n")
                pending = b""
            code = os.waitpid(pid, 0)[1]
            pid = None
        finally:
            if pid:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)
            os.close(fd)
        output, errors = out.read_bytes(), err.read_bytes()
        for secret in [app.password.strip(), self.old_vault, self.new_vault]:
            assert secret not in output + errors
        assert not self.words or self.words not in output + errors
        assert bool(code) == fail, (args[0], errors.decode()[:400])
        return None if fail else json.loads(output)


def rejected(app, *args):
    result = subprocess.run(["tn", *args], env=app.env, capture_output=True, timeout=15)
    assert result.returncode != 0


def trial(root, mode, survivor):
    home = install(root, BINS, "home")
    phone = install(root, BINS, "phone")
    family = install(root, BINS, "family")
    terminal = Terminal()
    marker = os.urandom(32).hex()
    card, bulk = root / "latest.card", root / "separate.data"
    with ExitStack() as keep, ExitStack() as lose:
        routes = [(keep if name == survivor else lose).enter_context(host(root, name))
                  for name in ("Rust", "SQLite")]
        keep.enter_context(family.operator(24))
        keep.enter_context(family.agent(20))
        with home.agent(50), home.operator(40), phone.agent(12):
            address = note(home, "personal", "home", "Meet at the orchard")
            original = home.tn("describe", "item", address)["evidence"]
            if mode in ("resume", "bad"):
                # A history checkpoint alone cannot reproduce an accepted stream.
                stream = "notes/" + "49" * 32
                payload = os.urandom(140_000)
                (home.root / "recording").write_bytes(payload)
                pin = home.tn("put", stream, "recording", "--expected", "0",
                              "--stream", "--schema", "personal/note/1")
                assert home.tn("get", stream)["digest"] == pin["digest"]
            who = home.tn("whoami")
            home.tn("persona", "create", "nightingale")
            home.tn("service", "add", "desk", home.tn("status")["storage"], "--profile", "ids/2")
            home.tn("program", "remember", "tn")
            collection = home.tn("private", "create", "orchard", "--cache")["collection"]
            (home.root / "marker").write_text(marker)
            secret = home.tn("private", "put", "orchard", "marker", "--schema", "personal/note/1")
            join(home, phone, "home")
            phone.tn("persona", "create", "reader")
            reader = phone.tn("network", "enroll", "reader", "--network", "home")["subject"]
            phone.tn("context", "use", "reader@home")
            decision = grant(home, "home", address, reader)
            assert phone.tn("get", home.tn("address", address))["value"] == "Meet at the orchard"
            home.tn("access", "withdraw", decision)
            join(family, home, "family")
            join(home, family, "home")
            home.tn("federation", "offer", "family", "--identity", "personal", "--out", "offer")
            family.tn("federation", "accept", home.root / "offer", "--peer", "home", "--out", "receipt")
            home.tn("federation", "ack", "family", family.root / "receipt")
            meal = note(family, "host", "family", "Supper at seven")
            # Recovery exercises an intentional second local registration of
            # the key in the kit. Accepting evidence cannot enroll it.
            home.tn("network", "enroll", "personal", "--network", "family")
            grant(family, "family", meal, who["identity"])
            remote = family.tn("address", meal)
            assert home.tn("--context", "personal@family", "whoami")["identity"] == who["identity"]
        selected = ["--key", "personal/initial", "--collection", collection, "--preferences"]
        if mode == "bad":
            # Both names are valid in the participant namespace.
            with home.agent(5):
                home.tn("persona", "create", "operator")
                home.tn("key", "create", "operator", "ids")
            selected.extend(["--key", "operator/ids"])
        if mode == "resume":
            passphrase = terminal.old_vault + b"\n"
            inputs = (home.password + b"yes\n" + passphrase * 2 + b"yes\n" + passphrase +
                      (b"yes\ntrial\nexample.invalid\nuser\nnotes\ntag\nyes\n" * 2))
            with home.operator(5), home.console(["tn-agent", "serve"], inputs, ["agent", "lock"]):
                vault = home.tn("vault", "create", "sample", "--storage", "local")
                selected.extend(["--collection", vault["collection"]])
                home.tn("vault", "unlock", "sample")
                keep_login = home.tn("password", "generate", "--vault", "sample")["item"]
                remove_login = home.tn("password", "generate", "--vault", "sample")["item"]
        operator = [] if mode == "rebuild" else ["--operator-key", "network", "--operator-key", "ids"]
        terminal.run(home, "recovery", "setup", "--provider", routes[0], "--provider", routes[1],
                     "--card", root / "first.card", "--archive", root / "first.data", *selected, *operator)
        assert terminal.run(home, "recovery", "test", "--card", root / "first.card",
                            "--archive", root / "first.data")["verified"]
        if mode == "resume":
            inputs = home.password + b"yes\n" + passphrase + b"yes\nyes\n"
            with home.operator(), home.console(["tn-agent", "serve"], inputs, ["agent", "lock"]):
                home.tn("vault", "unlock", "sample")
                home.tn("password", "remove", remove_login, "--vault", "sample")
        flags = [] if mode == "rebuild" else ["--final-cutoff"]
        if mode == "bad":
            raw, = (home.home / "operator/ids").rglob("payloads/*/*/bytes")
            hidden = home.root / "held-back"
            raw.rename(hidden)
            try:
                terminal.run(home, "recovery", "backup", "--archive", bulk, *flags, fail=True)
                assert not bulk.exists() and not (home.home / "operator/retired").exists()
            finally:
                hidden.rename(raw)
            with home.agent(4):
                edit = home.tn("private", "put", "orchard", "marker", "--schema", "personal/note/1",
                               "--item", secret["item"], "--expected", "1", "--offline")
                assert edit["pending"]
            terminal.run(home, "recovery", "backup", "--archive", bulk, *flags, fail=True)
            assert not bulk.exists() and not (home.home / "operator/retired").exists()
            assert terminal.run(home, "recovery", "status")["generation"] == 1
            with home.operator(), home.agent(5):
                assert not home.tn("private", "sync", "orchard")["pending"]
        if mode == "rebuild":
            lose.close()
        backup = terminal.run(home, "recovery", "backup", "--archive", bulk, *flags)
        if mode == "rebuild":
            assert sorted(p["confirmed"] for p in backup["providers"]) == [1, 2]
            assert sum(p["pending"] for p in backup["providers"]) == 1
            lose.enter_context(host(root, "Rust"))
            # Two usable prefixes are not a successful replication test.
            terminal.run(home, "recovery", "test", "--card", root / "first.card", fail=True)
            (root / "gap").mkdir(mode=0o700)
            gap = Installation(root / "gap", BINS)
            observed = terminal.run(gap, "recover", "--card", root / "first.card")
            assert observed["freshness"] == "unknown" and observed["generation"] == 2
            assert sorted(p["generation"] for p in observed["copies"]) == [1, 2]
            assert all(p["retain_through"] > 0 for p in observed["copies"])
            shutil.rmtree(gap.root)
            backup = terminal.run(home, "recovery", "retry")
        assert backup["generation"] == 2 and all(p["confirmed"] == 2 for p in backup["providers"])
        terminal.run(home, "recovery", "checkpoint", "--card", card)
        terminal.run(home, "recovery", "test", "--card", card, fail=True)
        tested = terminal.run(home, "recovery", "test", "--card", card, "--archive", bulk)
        assert tested["verified"] and len(tested["copies"]) == 2
        assert all(copy["generation"] == 2 for copy in tested["copies"])
        assert terminal.run(home, "recovery", "status")["tested"]
        for path in [card, bulk, *(p for name in ("Rust", "SQLite") for p in (root / name).rglob("*") if p.is_file())]:
            data = path.read_bytes()
            for private in (marker.encode(), b"nightingale", b"orchard", terminal.words,
                            home.password.strip(), terminal.old_vault, b"Meet at the orchard", b"tn/manifest/1"):
                assert private not in data
        lose.close()
        shutil.rmtree(phone.root)
        shutil.rmtree(home.root)
        home.root.mkdir(mode=0o700)
        clean = Installation(home.root, BINS)
        if mode == "bad":
            original_words = terminal.words
            terminal.words = b"bad words"
            terminal.run(clean, "recover", "--card", card, fail=True)
            terminal.words = original_words
            fake = json.loads(card.read_bytes())
            fake["body"]["providers"][0]["route"]["body"]["connection"]["endpoint"] = "/missing"
            (root / "fake").write_text(json.dumps(fake))
            terminal.run(clean, "recover", "--card", root / "fake", fail=True)
            (root / "broken").write_bytes(bulk.read_bytes()[:-1])
            terminal.run(clean, "recover", "--card", card, "--archive", root / "broken", fail=True)
            terminal.run(clean, "recover", "--card", card)
            terminal.run(clean, "recover", "activate", *selected, fail=True)
            assert not (clean.home / "operator").exists()
            terminal.run(clean, "recover", "--card", card, "--archive", bulk)
            terminal.run(clean, "recover", "activate", *selected, "--prepare")
            # Simulate an interruption between participant and operator publication.
            (clean.home / ".installing/vault.json").rename(clean.home / "vault.json")
            rejected(clean, "start")
            terminal.run(clean, "recover", "activate", "--preferences", fail=True)
            terminal.run(clean, "recover", "activate", *selected)
            with clean.operator(), clean.agent():
                assert clean.tn("whoami") == who
        else:
            result = terminal.run(clean, "recover", "--card", card, "--archive", bulk)
            assert result["manifest"] == backup["manifest"] and result["freshness"] == "unknown"
            assert len(result["unavailable"]) == 1 and len(result["copies"]) == 1
            assert result["copies"][0]["manifest"] == result["manifest"]
            view = terminal.run(clean, "recover", "inspect")
            assert view["generation"] == 2 and view["missing_keys"] == ["nightingale/initial"]
            assert any("desk" in row["services"] and "tn" in row["apps"]
                       for row in view["context_choices"])
            peer, = view["peer_review"]
            assert peer["peer"] == "family" and peer["outgoing"] and peer["receipt"]
            assert peer["revision"] == 1 and peer["through"] > 0 and peer["withdrawn"] is False
            alias = "home"
            if mode == "resume":
                terminal.run(clean, "recover", "activate", *selected)
            else:
                terminal.run(clean, "recover", "activate", *selected, fail=True)
                alias = "rebuilt"
                rebuild = ["recover", "rebuild", "--network", alias, "--reader", "reader", "--key", "personal/initial", "--preferences"]
                assert not terminal.run(clean, *rebuild)["applied"]
                terminal.run(clean, *rebuild, "--apply")
            with clean.operator(20), clean.agent(30):
                assert clean.tn("persona", "list") == (["personal"] if mode == "resume" else ["personal", "reader"])
                assert clean.tn("--context", "personal@family", "whoami")["identity"] == who["identity"]
                assert clean.tn("--context", "personal@family", "get", remote)["value"] == "Supper at seven"
                if mode == "resume":
                    assert clean.tn("status")["network"]["issuer"] == json.loads(
                        (clean.home / "networks/home").read_text())["issuer"]
                    assert clean.tn("whoami") == who
                    assert clean.tn("access", "list")[0]["withdrawn"]
                    assert clean.tn("context", "show")["preferences"]["services"]["desk"]
                    clean.tn("collections")
                    assert clean.tn("describe", "item", address)["evidence"] == original
                    receipt = clean.tn("get", stream, "--export", "recovered.bin")
                    assert receipt["digest"] == pin["digest"]
                    assert (clean.root / "recovered.bin").read_bytes() == payload
                    assert clean.tn("private", "get", "orchard", secret["item"],
                                    "--schema", "personal/note/1")["value"] == marker
                    expected = "1"
                else:
                    clean.tn("network", "enroll", "personal", "--network", alias)
                    clean.tn("context", "use", "personal@rebuilt")
                    assert clean.tn("whoami")["network"] != who["network"]
                    assert clean.tn("context", "show")["preferences"]["apps"] == ["tn"]
                    assert clean.tn("context", "show")["preferences"]["services"] == {}
                    clean.tn("collection", "create", "notes", "--schema", "personal/note/1")
                    clean.tn("collections")
                    expected = "0"
                (clean.root / "new").write_text("A new beginning")
                clean.tn("put", address, "new", "--schema", "personal/note/1", "--expected", expected)
                assert clean.tn("get", address)["value"] == "A new beginning"
            if mode == "resume":
                inputs = clean.password + b"yes\n" + terminal.new_vault + b"\n"
                with clean.operator(), clean.console(["tn-agent", "serve"], inputs, ["agent", "lock"]):
                    clean.tn("vault", "unlock", "sample")
                    rows = clean.tn("password", "list", "--vault", "sample")
                    assert [row["item"] for row in rows] == [keep_login]
            new_card = root / "new.card"
            terminal.run(clean, "recovery", "setup", "--provider", root / (survivor+".route"),
                         "--key", "personal/initial", "--card", new_card)
            assert terminal.run(clean, "recovery", "test", "--card", new_card)["verified"]
            previous_words = terminal.words
            previous = terminal.run(clean, "recovery", "retire")["policy"]
            terminal.run(clean, "recovery", "setup", "--provider", root / (survivor+".route"),
                         "--card", root / "replacement.card")
            assert terminal.run(clean, "recovery", "test", "--card", root / "replacement.card")["verified"]
            terminal.words = previous_words
            terminal.run(clean, "recovery", "revoke", survivor, "--retired", previous)
            terminal.run(clean, "recovery", "test", "--card", new_card, fail=True)
            close = terminal.run(clean, "recovery", "terminate", survivor, "--retired", previous)
            assert "Terminated" in close["providers"][0]["decision"]
        print("Verified recovery", survivor, mode)


if __name__ == "__main__":
    require_offline()
    for case in ([tuple(sys.argv[1:])] if len(sys.argv)>1 else
                 [("resume", "Rust"), ("resume", "SQLite"), ("rebuild", "SQLite"), ("bad", "Rust")]):
        with tempfile.TemporaryDirectory() as path:
            trial(Path(path), *case)
