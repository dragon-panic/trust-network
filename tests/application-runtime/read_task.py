"""Run the independent Friday reader under its own agent policy."""
import json
import subprocess
import uuid

from desktop_lab import BIN


def friday_task(app, first):
    attachment = app.home / "operator/network/attachment.json"
    pins = json.loads(attachment.read_bytes())["roles"]
    issuer = str(uuid.UUID(bytes=bytes(pins["network"]["id"])))
    policy = app.root / "job-policy.json"
    program = BIN / "service-fixture"
    policy.write_text(json.dumps({"applications": [
        {"name": "tn", "program": str(BIN / "tn"), "manager": True,
         "allow": [{"operation": op} for op in ("list", "create", "lock")]},
        {"name": "reader", "program": str(program), "interactive": True,
         "allow": [{"operation": "connect", "scope": {"network": issuer, "service": pins[role]}}
                   for role in ("network", "ids")]},
    ]}))
    choices = b"yes\nonce mira\nonce alternate\n"
    with app.console(["tn-agent", "serve", "--policy", policy],
                     app.password + choices, ["agent", "lock"]):
        app.tn("persona", "create", "alternate")
        job = subprocess.run([program, "read-task", attachment, app.home / "agent.sock"],
                             cwd=app.root, env=app.env, timeout=30, capture_output=True, text=True)
        assert job.returncode == 0, job.stderr
        assert job.stdout.splitlines() == [first["digest"], first["value"]]
    entries = [json.loads(line) for line in (app.home / "audit.jsonl").read_bytes().splitlines()]
    decisions = [entry for entry in entries if entry["application"] == str(program)]
    assert decisions and all(e["peer"] == "Other" and e["request"] is None for e in decisions)
    assert {e["operation"] for e in decisions} == {
        "choose", "activate", "read_task", "activate_task", "connect", "check"}
    openings = [e["decision"] for e in decisions if e["operation"] == "connect"]
    assert openings.count("allow") == 8 and openings.count("deny") == 1
    print("Task returned the CLI Friday revision. Swapped, stopped and stale jobs returned nothing.", flush=True)
