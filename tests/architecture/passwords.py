"""A real controlling terminal receives one approved synthetic password."""
import json
import os
from pathlib import Path
import pty
import secrets
import select
import signal
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/fixtures"))
from participants import Installation


def trial(root, bins, consumer):
    app = Installation(root, bins)
    info = app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    policy = root / "policy"
    policy.write_text(json.dumps({"applications": [
        {"name": "tn", "manager": True, "program": str(bins / "tn"),
         "allow": [{"operation": op} for op in
                   ["list", "lock", "create", "connect", "register", "record", "vault", "store", "reveal"]]},
        {"name": "publisher", "program": str(consumer), "interactive": True,
         "allow": [{"operation": "record"}, {"operation": "connect"}]}
    ]}))
    first, other, unlock, backup = [secrets.token_hex(25).encode() for _ in range(4)]
    inputs = [first, other, unlock, backup, app.password.strip()]

    with app.operator(3):
        pid, fd = pty.fork()
        if not pid:
            os.execve(bins / "tn-agent", ["tn-agent", "serve", "--policy", str(policy)], app.env)

        def expect(prompt, reveal=False):
            data = bytearray()
            while prompt not in data:
                assert select.select([fd], [], [], 12)[0], "agent terminal timeout"
                data.extend(os.read(fd, 4096))
            for private in inputs:
                if reveal and private == first:
                    continue
                assert private not in data, "unexpected terminal disclosure"
            return data

        approve = (b"Type yes", b"yes")

        def command(args, answers, reveal=False):
            with subprocess.Popen(["tn", "-o", "json", *args], env=app.env,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE) as proc:
                try:
                    for prompt, answer in answers:
                        expect(prompt)
                        os.write(fd, answer + b"\n")
                    if reveal:
                        assert first in expect(b"Tags  ", True)
                    output, errors = proc.communicate(timeout=12)
                    assert proc.returncode == 0, "participant command failed"
                    assert all(field not in output + errors for field in inputs)
                    return json.loads(output)
                finally:
                    if proc.poll() is None:
                        proc.kill()

        try:
            expect(b"Passphrase")
            os.write(fd, app.password)
            expect(b"ready")
            command(["persona", "create", "personal"], [approve])
            identity = command(["network", "enroll", "personal", "--network", "home"], [approve])
            app.tn("persona", "use", "personal", "--network", "home")
            vault = command(["vault", "create", "personal", "--storage", "local"],
                            [approve, (b"New passphrase", unlock), (b"Repeat passphrase", unlock)])
            command(["vault", "unlock", "personal"],
                    [approve, (b"Vault passphrase", unlock)])
            items = []
            for synthetic in [first, other]:
                fields = [(b"Title >", b"trial"), (b"URL >", b"unused.invalid"),
                          (b"Username >", b"tester"), (b"Password >", synthetic),
                          (b"Notes >", b""), (b"Tags >", b"")]
                items.append(command(["password", "add", "--vault", "personal"],
                                     [approve, *fields, approve])["item"])
            attachment = app.home / "operator/network/attachment.json"
            result = subprocess.run([consumer, attachment, "--denied-vault", app.home / "agent.sock",
                                     identity["subject"], vault["collection"]], check=True,
                                    capture_output=True, timeout=10)
            assert b"denied" in result.stdout
            command(["password", "show", items[0], "--vault", "personal"], [approve], True)
            app.tn("vault", "lock", "personal")
            assert app.tn("vault", "status", "personal")["locked"]
            command(["vault", "unlock", "personal"], [approve, (b"Vault passphrase", unlock)])
            archive = str(app.home / "archive")
            proof = command(["vault", "export", "personal", archive],
                            [approve, (b"New passphrase", backup), (b"Repeat passphrase", backup), approve])
            app.tn("vault", "lock", "personal")
            command(["vault", "create", "new", "--storage", "local"],
                    [approve, (b"New passphrase", unlock), (b"Repeat passphrase", unlock)])
            command(["vault", "unlock", "new"], [approve, (b"Vault passphrase", unlock)])
            result = command(["vault", "restore", "new", archive, "--fingerprint", proof["fingerprint"]],
                             [approve, (b"Backup passphrase", backup), *([approve] * 4)])
            assert result["copied"] == 2
            command(["password", "show", items[0], "--vault", "new"], [approve], True)
            app.tn("agent", "lock")
            assert os.waitpid(pid, 0)[1] == 0
            pid = None
        finally:
            os.close(fd)
            if pid:
                os.kill(pid, signal.SIGKILL)
                os.waitpid(pid, 0)
    for path in app.home.rglob("*"):
        if path.is_file():
            raw = path.read_bytes()
            assert all(value not in raw for value in inputs)
    assert info["ids"] != info["network"]["issuer"]
    print("Verified private input, signing-only caller refusal and one selected terminal reveal before and after restore")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        trial(Path(directory), *map(Path, sys.argv[1:]))
