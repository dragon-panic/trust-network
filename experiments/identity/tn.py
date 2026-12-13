"""Exercise tn against two IDS processes and a separately pinned archive."""
import argparse
from contextlib import contextmanager
import os
import secrets
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "kerux"))
from kerux_operators import Operators, write


@contextmanager
def agent(tn, home, decisions):
    """Disposable fixture. All scripted approvals end before interactive browsing."""
    command = [tn.with_name("tn-agent"), "--home", home, "--console-stdin"]
    secret = secrets.token_hex(32).encode() + b"\n"
    subprocess.run([*command, "init"], input=secret * 2, check=True, stderr=subprocess.PIPE)
    with subprocess.Popen([*command, "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE) as process:
        try:
            process.stdin.write(secret + decisions)
            process.stdin.close()
            assert process.stdout.readline() == b"ready\n", process.stderr.read()
            yield
        finally:
            process.terminate()


def trial(env, tn, browse):
    for name in ("network", "family", "studio", "mira"):
        env.create(name)
    env.networks = {"village": env.authority("network")}
    env.attach("network", "network")
    for host in ("family", "studio"):
        env.attach(host, "network", ids=host)
    attachment = env.attach("public", "network")
    env.enroll("network", ["network", "family", "studio", "mira"],
               [("mira", host) for host in ("network", "family", "studio")]
               + [("family", "network"), ("studio", "network")], identity="family")
    for name, host in [("receipts", "family"), ("reports", "studio")]:
        locator = write(env.public / (host + "-locator.json"),
                        {"ids": env.keys[host], "access_point": str(env.endpoint(host))})
        env.op("assign", "network", env.key("mira"), name, locator)
    env.start("network", "network")
    for host in ("family", "studio"):
        env.start(host, "ids")

    # The archive maintains a separate delivery allowance for its auditor.
    archive = env.root / "archive"
    env.run(env.share, "init", archive)
    (env.root / "film").write_bytes(b"Friday screening")
    env.run(env.share, "share", archive, "film", "ticket", "--to", "reader")
    key = env.run(env.share, "prepare-audit", archive, "ticket", "inventory",
                  "--bytes", "131152").stdout.decode().strip()

    def run(*args):
        return json.loads(env.run(tn, "--home", client, "-o", "json", *args).stdout)

    def restore():
        run("identity", "import", "mira", env.wallet("mira"))
        run("network", "attach", "village", attachment)
        run("context", "use", "mira@village")

    client = env.root / "first-client"
    with agent(tn, client, b"no\nyes\nyes\n"):
        assert run("agent", "status")["keys"] == 0
        env.run(tn, "--home", client, "identity", "create", "declined", refuse="agent denied create")
        assert run("identity", "list") == []
        print("Agent allowed inspection and declined key creation")
        restore()
        run("define", "receipts", "--schema", "cas/retention/1")
        run("define", "reports", "--schema", "cas/audit-sample/1")
        run("collections")
        item = "receipts/" + key
        run("put", item, "inventory", "--schema", "cas/retention/1", "--expected", 0)

    client = env.root / "fresh-client"
    with agent(tn, client, b"yes\n" * 4):
        restore()
        rows = run("collections")["collections"]
        assert {r["name"] for r in rows if r["status"] == "ready"} == {"receipts", "reports"}
        print("Rediscovered receipts and reports on two providers")
        run("identity", "import", "auditor", archive / "wallets/auditor.json")
        run("bookmark", "@inventory", run("address", item, "--pin"))
        cursor = run("watch", "reports", "--once")["cursor"]
        assert run("actions", "@inventory")[0]["adapter"] == "audit"
        args = ["audit", "--attachment", archive / "attachment.json", "--identity", "auditor",
                "--item", "@inventory", "--deadline", int(time.time()) + 120]
        assert not run(*args)["executed"]
        report = run(*args, "--execute", "--", env.share, "serve", archive)
        sample = report["body"]["samples"][0]
        assert sample["outcome"] == "Matched"
        assert json.loads(env.run(env.share, "status", archive).stdout)["archive"]["audit_bytes"] == sample["bytes"]
        print("Audit matched", sample["bytes"], "bytes")
        write(env.root / "report", report)
        address = "reports/" + hashlib.sha256(b"Friday audit").hexdigest()
        run("put", address, "report", "--schema", "cas/audit-sample/1", "--expected", 0,
            "--link", "inventory=@inventory")
        run("bookmark", "@report", run("address", address))
        notice = run("watch", "reports", "--cursor", cursor, "--once")["notices"]
        assert len(notice) == 1 and notice[0]["change"] == "Created"
        assert run("follow", "@report", "--rel", "inventory")["key"] == key
        assert len(run("backlinks", "@inventory", "--in", "reports")["sources"][0]["records"]) == 1
        print("Observed the signed report and followed its pinned inventory")
        if browse:
            print("Try 'open @report', 'links', 'follow inventory', 'actions', 'back' and 'quit'.", flush=True)
            subprocess.run([tn, "--home", client, "browse"], cwd=env.root, check=True)


if __name__ == "__main__":
    os.environ.pop("TN_AGENT_SOCKET", None)
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, default=Path("target/debug"))
    parser.add_argument("--browse", action="store_true")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="tn-") as root:
        with Operators(root, args.bin / "kerux", args.bin / "trust-share") as operators:
            trial(operators, (args.bin / "tn").resolve(), args.browse)
