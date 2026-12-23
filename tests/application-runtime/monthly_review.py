"""Replay the same March work with one-use approvals, remembered access and a block."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
from uuid import UUID

from desktop_lab import BIN, PACKAGES
from participants import install, note

MARCH = 1_772_323_200  # March 1, 2026 UTC
DAY = 86_400


def trial(root, edit, policy):
    root.mkdir()
    app = install(root, BIN, "home")
    reports = []

    def session(day, commands, packages=PACKAGES):
        original = root / f"session-{day}.json"
        result = subprocess.run(
            [BIN / "tn-app", "--packages", packages, "--line", "--profile", app.home / "work",
             "--network", "home", "--activity-report", original],
            env=app.env, cwd=app.root, input="\n".join([*commands, "quit", ""]),
            capture_output=True, text=True, timeout=30, check=True)
        # Only the review clock is simulated. Preserve the original reports,
        # signatures and audit. Never manufacture a send or an acceptance.
        report = json.loads(original.read_bytes())
        report["started"] = MARCH + (day - 1) * DAY
        for event in report["events"]:
            event["time"] = report["started"]
        copy = root / f"march-{day}.json"
        copy.touch(mode=0o600)
        copy.write_text(json.dumps(report))
        reports.append(copy)
        return result.stdout

    with app.operator(40):
        with app.agent(30):
            address = note(app, "mira", "home", "Meet at the orchard")
            app.tn("persona", "use", "mira", "--network", "home")
        with app.console(["tn-agent", "serve", "--desktop"],
                         app.password + b"remember mira\nyes\nyes\n", ["agent", "lock"]):
            prompts = 0
            revisions = {}
            for day, value in [(1, "Meet by the gate"), (15, "Meet at the south gate")]:
                commands = list(edit)
                for attempt in range(2):
                    commands.append("activate 8")
                    if policy == "once":
                        commands.append("yes")
                    elif day == 1 and attempt == 0:
                        commands.append(policy)
                commands.extend(["change 7 " + value, "activate 9"])
                if policy == "once":
                    commands.append("yes")
                elif day == 1:
                    commands.append("remember")
                out = session(day, [*commands, "activate 10", "yes"])
                assert "Reference returned" in out, out[-1200:]
                prompts += out.count("Host approval")
                record = app.tn("get", "--limited", address)
                assert record["value"] == value
                revisions[record["revision"]] = record["digest"]

            # Admit the same component with a read-only signed declaration.
            viewer = root / "viewer"
            viewer.mkdir()
            for stem in ("sidebar", "shortcuts"):
                shutil.copy(PACKAGES / f"{stem}.tnapp", viewer)
            limited = viewer / "notes.tnapp"
            shutil.copy(PACKAGES / "notes-readonly.tnapp", limited)

            def approve(package):
                digest = sha256(package.read_bytes()).hexdigest()
                subprocess.run([BIN / "tn-app", "releases", "approve", package, digest, "application"],
                               env=app.env, cwd=app.root, check=True, timeout=10)

            approve(limited)
            try:
                out = session(31, ["enter", "enter", "change 7 Private trial", "activate 9"], viewer)
            finally:
                approve(PACKAGES / "notes.tnapp")
            assert "Denied. Draft retained" in out and "Host approval" not in out, out[-1200:]

    audit = (app.home / "audit.jsonl").read_bytes()
    confirmations = [e["confirmation"] for e in map(json.loads, audit.splitlines())
                     if e["peer"] == "Desktop" and e["operation"] == "record"]
    assert confirmations == [True, True]
    assert prompts == (10 if policy == "once" else 6), (policy, prompts)
    assert revisions.keys() == {2, 3}

    # Both services are stopped. Repeat a report to check deduplication.
    first = next(e for e in json.loads(reports[0].read_bytes())["events"]
                 if e["guest"] == "Notes" and e["operation"] == "Save")
    ids = [str(UUID(bytes=bytes(first[field]))) for field in ("network", "subject")]
    args = ["review", *ids, *reports, reports[0], "--trace",
            "--from", str(MARCH), "--until", str(MARCH + 31 * DAY)]

    def review(program):
        return json.loads(subprocess.check_output([BIN / program, *args], cwd=app.root,
                                                  env=app.env, timeout=10))

    summary = review("tn")
    assert summary == review("tn-app")
    assert (app.home / "audit.jsonl").read_bytes() == audit
    coverage = summary["coverage"]
    assert not coverage["gaps"] and not coverage["truncated"]
    assert coverage["first_observed"] == MARCH and coverage["last_observed"] == MARCH + 30 * DAY
    assert summary["totals"]["accepted"] == 2
    events = summary["events"]
    accepted = [e["detail"]["Accepted"] for e in events if "Accepted" in e["detail"]]
    assert {a["revision"]: bytes(a["digest"]).hex() for a in accepted} == revisions
    refused, = [e for e in events if e["operation"] == "CreateText" and "Permission" in e["detail"]]
    assert bytes(refused["release"]) == sha256(limited.read_bytes()).digest()
    assert refused["detail"] == {"Permission": {"rule": "Manifest", "allowed": False}}
    reads = 0 if policy == "block" else 4
    handoffs = [e for e in events if e["recipient"] == {"Guest": "Notes"}
                and e["detail"] == {"Access": {"direction": "Out", "category": "Text"}}]
    assert len(handoffs) == reads
    decisions = Counter()
    adapter = {"ReadText", "ReviseText", "ListItems", "CreateText"}
    for event in events:
        if event["operation"] in adapter and "Permission" in event["detail"]:
            decision = event["detail"]["Permission"]
            decisions[event["operation"], decision["rule"], decision["allowed"]] += 1
    allow = "Once" if policy == "once" else "RememberedAllow"
    read = "BlockOperation" if policy == "block" else allow
    assert decisions == {
        ("ReadText", read, policy != "block"): 4,
        ("ReviseText", allow, True): 2,
        ("ListItems", "Once", True): 2,
        ("CreateText", "Manifest", False): 1,
    }, decisions
    sends = Counter(e["operation"] for e in events if "Sent" in e["detail"])
    assert sends["Submit"] == sends["SignRecord"] == sends["List"] == 2
    # Revisions still require the host's two independent version checks.
    assert sends["Read"] == reads + 2
    print(f"March {policy} — {prompts} host questions, {len(confirmations)} agent confirmations, "
          f"{reads} text deliveries, 2 accepted revisions, 1 manifest refusal.", flush=True)
    return summary["totals"], summary["decisions"], sends


def compare_month(edit):
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        once = trial(root / "once", edit, "once")
        remembered = trial(root / "remember", edit, "remember")
        assert once == remembered
        trial(root / "block", edit, "block")
