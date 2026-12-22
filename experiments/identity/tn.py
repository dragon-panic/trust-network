"""Exercise tn against two IDS processes and a separately pinned archive."""
import argparse
from contextlib import contextmanager
import os
import secrets
import shutil
import uuid
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/media"))
from operators import Operators, write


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


def applications(env, tn):
    manifest = Path(__file__).resolve().parents[2] / "tests/architecture/consumer/Cargo.toml"
    target = tn.parent.parent
    subprocess.run(["cargo", "build", "--locked", "--offline", "--manifest-path", manifest,
                    "--target-dir", target], check=True)
    rules = [{"name": "tn", "manager": True, "program": str(tn), "allow": [
        {"operation": op} for op in ("list", "import", "create", "connect", "record", "audit", "rotate")]}]
    for app, host in [("calendar", "family"), ("publisher", "studio")]:
        folder = env.root / app
        folder.mkdir(mode=0o700)
        path = shutil.copy(target / "debug/outside-client", folder / app)
        scope = {"service": env.keys[host]}
        if app == "publisher":
            scope["key"] = "winter"
        rules.append({"name": app, "interactive": True, "program": str(path),
                      "allow": [{"operation": "connect", "scope": scope}]})
    return write(env.root / "policy.json", {"applications": rules})


def trial(env, tn, browse):
    for name in ("network", "family", "studio", "mira", "nightingale"):
        env.create(name)
    env.networks = {"village": env.authority("network")}
    env.attach("network", "network")
    for host in ("family", "studio"):
        env.attach(host, "network", ids=host)
    attachment = env.attach("public", "network", family="family", studio="studio")
    env.enroll("network", ["network", "family", "studio", "mira", "nightingale"],
               [(actor, host) for actor in ("mira", "nightingale") for host in ("network", "family", "studio")]
               + [("family", "network"), ("studio", "network")], identity="family")
    for name, host in [("receipts", "family"), ("reports", "studio")]:
        locator = write(env.public / (host + "-locator.json"),
                        {"ids": env.keys[host], "access_point": str(env.endpoint(host))})
        env.op("assign", "network", env.key("mira"), name, locator)
    env.op("assign", "network", env.key("nightingale"), "reviews", env.public / "studio-locator.json")
    env.start("network", "network")
    for host in ("family", "studio"):
        env.start(host, "ids")

    # Audit buys a sample by hash from a signed retention receipt.
    archive = env.root / "archive"
    env.run(env.share, "init", archive)
    (env.root / "film").write_bytes(b"Friday screening")
    env.run(env.share, "share", archive, "film", "ticket", "--to", "reader")
    key = env.run(env.share, "prepare-audit", archive, "ticket", "inventory").stdout.decode().strip()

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
        run("define", "receipts", "--schema", "archive/inventory/1")
        run("define", "reports", "--schema", "cas/audit-sample/1")
        run("collections")
        item = "receipts/" + key
        run("put", item, "inventory", "--schema", "archive/inventory/1", "--expected", 0)

    client = env.root / "fresh-client"
    decisions = b"yes\n" * 8 + b"remember mira\nonce nightingale\nno\nyes\n"
    with agent(tn, client, decisions, "--policy", applications(env, tn)):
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
        preview = run(*args)
        assert preview["cross_persona"] and not preview["executed"]
        env.run(tn, "--home", client, *args, "--execute", "--", env.share, "serve", archive,
                refuse="--allow-cross-persona")
        before = json.loads(env.run(env.share, "status", archive).stdout)["archive"]["dispatched_bytes"]
        report = run(*args, "--execute", "--allow-cross-persona", "--", env.share, "serve", archive)
        sample = report["body"]["samples"][0]
        assert sample["outcome"] == "Matched"
        assert json.loads(env.run(env.share, "status", archive).stdout)["archive"]["dispatched_bytes"] == before + sample["bytes"]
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
        target = run("address", address, "--pin")
        run("persona", "import", "nightingale", env.wallet("nightingale"))
        run("persona", "use", "nightingale", "--network", "village")
        run("key", "rotate", "--to", "winter")
        for app, name, host in [("calendar", "mira", "family"), ("publisher", "nightingale", "studio")]:
            home = env.root / app
            # The client needs the service role to select the IDS wire profile.
            pins = env.attach(app, "network", ids=host)
            output = env.run(home / app, pins, "--network", client / "agent.sock",
                             env=dict(os.environ, TN_HOME=str(home)), input=b"ids\nnetwork\nclose\n")
            subject = str(uuid.UUID(bytes=bytes(env.keys[name]["id"])))
            assert output.stdout.decode().splitlines() == [subject, "signed", "denied"]
            print(app, "selected", subject, "and could sign only for", host)
        run("define", "reviews", "--schema", "reviews/rating/1")
        run("collections")
        review = "reviews/" + hashlib.sha256(b"Friday review").hexdigest()
        (env.root / "stars").write_text("5")
        publish = ["put", review, "stars", "--schema", "reviews/rating/1", "--expected", 0,
                   "--link", "report=" + target]
        env.run(tn, "--home", client, *publish, refuse="agent denied record")
        assert run("ls", "reviews")["records"] == []
        run(*publish)
        assert run("links", review)["report"] == target
        print("Nightingale declined, then published a link to Mira's exact report")
        run("persona", "use", "mira")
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
        with Operators(root, args.bin / "service-fixture", args.bin / "trust-share") as operators:
            trial(operators, (args.bin / "tn").resolve(), args.browse)
