"""Interrupt a real IDS save. Run with the installed IPC launcher."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch
from uuid import UUID

import letter
from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline
from monthly_review import compare_month
from participants import install, note
from read_task import friday_task

sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
from terminal import Terminal

RECONCILE = ["host", *(["next"] * 7), "enter"]
EDIT = ["next", "enter", "activate 1", "yes", "activate 2", "enter"]


REVIEW = ["host", "next", "next", "enter"]


def sent(events, operation):
    return [e for e in events if e["operation"] == operation and "Sent" in e["detail"]]


def accepted(events):
    return [e["detail"]["Accepted"] for e in events if "Accepted" in e["detail"]]


def offline_review(app, first, second, revisions):
    # No serving operator, agent, desktop profile or installation home.
    audit = app.home / "audit.jsonl"
    before = audit.read_bytes()
    offline = app.root / "unconfigured"
    env = dict(app.env, TN_HOME=str(offline))
    raw = json.loads(first.read_bytes())
    event, = sent(raw["events"], "Submit")
    network, subject = (str(UUID(bytes=bytes(event[field]))) for field in ("network", "subject"))
    assert first.stat().st_mode & 0o777 == 0o600

    def run(program, *args, ok=True):
        result = subprocess.run([BIN / program, *args], env=env, cwd=app.root, timeout=10,
                                capture_output=True, text=True)
        assert (result.returncode == 0) == ok, result
        return json.loads(result.stdout) if ok and result.stdout else None

    args = ["review", network, subject, second, first, first, "--trace"]
    summary = run("tn", *args)
    assert summary == run("tn-app", *args)
    assert not summary["coverage"]["gaps"] and summary["totals"]["accepted"] == len(revisions)
    assert {r["revision"] for r in accepted(summary["events"])} == revisions
    assert "Meet by the gate" not in str(summary)
    notes = run("tn", *args, "--app", "Notes", "--operation", "Submit")
    assert notes["totals"]["accepted"] == 1
    assert all(e["guest"] == "Notes" for e in notes["events"])
    assert not run("tn-app", "review", subject, network, first, "--trace")["events"]
    partial = app.root / "partial"
    partial.touch(mode=0o600)
    partial.write_bytes(b'{"events":[')
    gaps = run("tn", *args, partial, app.root / "missing")
    assert gaps["coverage"]["unavailable_reports"] == [4, 5]
    assert gaps["totals"] == summary["totals"] and gaps["changes"] is None
    partial.chmod(0o644)
    run("tn-app", "review", network, subject, partial, ok=False)

    if len(revisions) == 2:
        observe = PACKAGES / "observe.tnapp"
        run("tn-app", "releases", "approve", observe,
            "fd28469e177141a3e944bc9bce9f78be01a7f122292c3b47062ac217af4c415d", "application")
        try:
            preview = ["releases", "preview-snapshot"]
            assert run("tn-app", *preview, observe, network, subject, first) == {
                "rendered": "Notes Save Acknowledged", "save": "Denied", "replay": "Denied"}
            run("tn-app", *preview, observe, subject, network, first, ok=False)
            for stem in ("notes", "sidebar"):
                run("tn-app", *preview, PACKAGES / f"{stem}.tnapp", network, subject, first, ok=False)
        finally:
            run("tn-app", "releases", "remove", "Observe")
    else:
        assert any("Inspected" in e["detail"] for e in summary["events"])
    assert audit.read_bytes() == before and not offline.exists()
    print("Offline desktop and CLI agree on accepted revisions", sorted(revisions), flush=True)


def lose_suspended_worker(app, profile):
    # Resources waits for the result from Notes while a host review covers
    # both workers. Watch the actual children, including the surviving Home.
    for kill_caller in (False, True):
        with patch.dict(os.environ, app.env, clear=True), Terminal(
                BIN / "tn-app", "--packages", PACKAGES, "--profile", profile, "--network", "home") as t:
            def children():
                pid = t.child.pid
                return set(map(int, Path(f"/proc/{pid}/task/{pid}/children").read_text().split()))

            t.frame(None, "> Applications")
            home, = children()
            t.frame(b"\t", "> Resources")
            t.frame(b"\r", "List my notes")
            caller, = children() - {home}
            t.frame(b"\r", "Host approval")
            t.frame(b"y", "Edit text 1 r1")
            t.frame(b"\r", "Open with")
            t.frame(b"\r", "Read original")
            editor, = children() - {home, caller}
            t.frame(b"\x1b[24~", "Inspect · Network", "Permissions", "Services")
            assert children() == {home, caller, editor}
            t.frame(b"\x1b", "Read original")
            t.frame(b"\x1b[12~", "> Resources")
            t.frame(b"\t", "> Permissions")
            if kill_caller:
                t.frame(b"\t", "> System Manager")
            t.frame(b"\r", "System Manager · Running" if kill_caller else "Manage local rules")
            assert children() == {home, caller, editor}
            os.kill(caller if kill_caller else editor, signal.SIGKILL)
            if kill_caller:
                t.frame(None, "Caller lost. Invocation closed")
                assert children() == {home}
            else:
                t.frame(None, "Worker lost", "Edit text 1 r1")
                assert children() == {home, caller}
                t.frame(b"\r", "Open with")
            t.exit(b"\x04")
    print("Worker loss in Permissions released Resources. Caller loss in System Manager closed Notes.", flush=True)


def friday(root, mode):
    """Compare the pending proposal to the service record on a fresh installation."""
    app = install(root, BIN, "home")
    profile = app.home / "work"
    edit = [*EDIT, "change 7 Meet by the gate", "activate 9", "yes"]

    def run(events, interrupt=None, recording=True, packages=PACKAGES, report=None, **options):
        env = dict(app.env, TN_CHECK_PENDING_NOTE="1", TN_CHECK_ACTIVITY="1", **options)
        flags = [] if recording else ["--no-activity"]
        if report and not interrupt:
            flags.extend(["--activity-report", report])
        if interrupt:
            env[interrupt] = "1"
        result = subprocess.run(["tn-app", "--packages", packages, "--line", "--profile", profile,
                                 "--network", "home", *flags], cwd=app.root, env=env, timeout=30,
                                input="\n".join([*events, "quit", ""]), capture_output=True, text=True)
        expected = {None: 0, "TN_INTERRUPT_BEFORE_SUBMIT": 85, "TN_INTERRUPT_AFTER_COMMIT": 86}
        assert result.returncode == expected[interrupt], (result.stderr, result.stdout[-1200:])
        lines = result.stderr.splitlines()
        attempts = [line.split()[1] for line in lines if line.startswith("note-submit ")]
        saved = [json.loads(line.split(" ", 1)[1]) for line in lines if line.startswith("pending-note ")]
        snapshots = [line.split(" ", 1)[1] for line in lines if line.startswith("session-activity ")]
        if not recording:
            assert not snapshots
            return result.stdout, saved, attempts, []
        raw, = snapshots
        for secret in ("Meet by the gate", "Meet at the orchard", app.password.decode().strip(),
                       str(app.root), first["key"], json.dumps(list(bytes.fromhex(first["key"])), separators=(",", ":")),
                       "collection full", "handle", "signature", "credential"):
            assert secret not in raw
        snapshot = json.loads(raw)
        if report:
            if interrupt:
                # Preserve the test-only capture made just before host loss.
                report.touch(mode=0o600)
                report.write_text(raw)
            else:
                assert json.loads(report.read_bytes()) == snapshot
        assert not snapshot["truncated"]
        if "TN_FAIL_ACTIVITY" in options:
            assert snapshot["gaps"] > 0 and not snapshot["events"]
        else:
            assert not snapshot["gaps"]
        return result.stdout, saved, attempts, snapshot["events"]

    def signatures():
        return sum(json.loads(line)["operation"] == "record"
                   for line in (app.home / "audit.jsonl").read_bytes().splitlines())

    def desktop(restart=False):
        return app.console(["tn-agent", "serve", "--desktop"],
                           app.password + (b"" if restart else b"remember mira\n") + (b"no\n" if mode == "agent" else b"") + b"yes\n" * 50, ["agent", "lock"])

    first_report, second_report = root / "first.json", root / "second.json"
    limit = "1" if mode == "refused" else "10"
    with app.operator(30, "--revision-limit", limit):
        with app.agent(50):
            address = note(app, "mira", "home", "Meet at the orchard")
            app.tn("persona", "use", "mira", "--network", "home")
            first = app.tn("get", "--confined", address)
            route = app.tn("describe", "collection", "notes")
            watch = ["watch", "notes", "--key", first["key"], "--once"]
            cursor = app.tn(*watch)["cursor"]
        if mode == "success":
            friday_task(app, first)
        with desktop():
            before = signatures()
            if mode == "success":
                out, _, _, denied = run([*EDIT, "activate 8", "no", *REVIEW, "enter"])
                assert "denied here" in out and not sent(denied, "Read")
                assert len(sent(denied, "List")) == 1 and sent(denied, "List")[0]["guest"] == "Resources"
                out, _, _, denied = run([*edit[:-1], "no", *REVIEW, "enter"])
                assert "denied here" in out and not sent(denied, "SignRecord") and not sent(denied, "Submit")
                assert signatures() == before

                # The only difference between these executions is inspection
                # of the local history. No hidden agent approval on review.
                def audit():
                    return [json.loads(line)["operation"]
                            for line in (app.home / "audit.jsonl").read_bytes().splitlines()]

                # Admit a narrower signed package in this disposable installation.
                # Ordinary startup may recognize the persona. A denied save must
                # add no task, lookup, signature or dispatch to that baseline.
                viewer = root / "viewer"
                viewer.mkdir()
                for stem in ("sidebar", "shortcuts"):
                    shutil.copy(PACKAGES / (stem + ".tnapp"), viewer)
                restricted = viewer / "notes.tnapp"
                shutil.copy(PACKAGES / "notes-readonly.tnapp", restricted)

                def approve(package):
                    digest = sha256(package.read_bytes()).hexdigest()
                    subprocess.run([BIN / "tn-app", "releases", "approve", package, digest,
                                    "application"], env=app.env, check=True, timeout=8)

                approve(restricted)
                try:
                    new = ["enter", "enter"]
                    start = len(audit())
                    run(new, packages=viewer)
                    setup = audit()[start:]
                    start = len(audit())
                    out, saved, attempts, events = run(
                        [*new, "change 7 Private trial", "activate 9"], packages=viewer)
                    assert "Denied. Draft retained" in out and "Host approval" not in out, out[-900:]
                    assert [e["operation"] for e in events if e["detail"] == {"Authority": "Admitted"}] == ["ReadText"]
                    assert any(e["guest"] == "Notes" and e["operation"] == "CreateText" and e["release"]
                               and e["detail"] == {"Permission": {"rule": "Manifest", "allowed": False}}
                               for e in events)
                    assert not saved and not attempts and not accepted(events)
                    assert audit()[start:] == setup and signatures() == before
                    assert not any(sent(events, op) for op in (
                        "SignIntroduction", "ResolveCollection", "SignRecord", "Submit"))
                    assert "Private trial" in run(new, packages=viewer)[0]
                finally:
                    approve(PACKAGES / "notes.tnapp")
                print("Signed read-only Notes retained a draft without a save prompt or dispatch.", flush=True)

                read = [*EDIT, "activate 8", "yes"]
                authority = [*REVIEW, *(["next"] * 16), "enter"]

                def review_request(out, rule):
                    view = out.rsplit("Last text request\n", 1)[-1]
                    for expected in ("Could / signed optional operation, supported", "May / " + rule,
                                     "Has / ", "Active / editor open on this page"):
                        assert expected in view, view[-1500:]
                    assert "Meet at the orchard" not in view
                    return view

                ask = "Read text item 1 revision 1 once?"
                # Review from the sidebar and from Applications. Neither
                # should end the edit requested by Resources or refresh it.
                start = len(audit())
                plain, _, _, _ = run(read)
                baseline = audit()[start:]
                start = len(audit())
                inspect = ["previous", "enter", "back", "back"]
                out, _, _, report = run([
                    *read, "nav", "next", "enter", *inspect,
                    "nav", "next", "enter", "back",
                    "previous", "previous", "previous", "enter",
                    "previous", "previous", "previous", "enter", *inspect, "back",
                ])
                assert "> [ Last text request ]" in out and "System Manager · Running" in out, out[-1800:]
                assert out.count("Active / editor open in history") == 2, out[-3600:]
                assert out.rsplit("Frame ", 1)[-1] == plain.rsplit("Frame ", 1)[-1], out[-1800:]
                assert out.count(ask) == 1 and len(sent(report, "Read")) == 1
                assert audit()[start:] == baseline

                # Launching a different guest from a review still cancels
                # the edit. Back from the new Resources returns to the
                # original caller, which already has the revision listed.
                out, _, _, _ = run([*EDIT, "nav", "next", "enter", "nav", "previous", "enter", "back"])
                frame = out.rsplit("Frame ", 1)[-1]
                assert "Edit text 1 r1" in frame and "Read original" not in frame, frame
                lose_suspended_worker(app, profile)
                out, _, _, report = run([*read, "activate 8", "no", *authority])
                view = review_request(out, "host asks again")
                assert "Has / host refused" in view and "text handed" not in view
                assert out.count(ask) == 2 and len(sent(report, "Read")) == 1, out[-1000:]
                for answer in ["session", "remember"]:
                    out, _, _, report = run([*EDIT, "activate 8", answer, "activate 8", *authority])
                    review_request(out, "host remembers approval" if answer == "remember" else "host allows for this session")
                    assert out.count(ask) == 1 and len(sent(report, "Read")) == 2, out[-1400:]
                rules = ["tn-app", "rules", profile]
                current, = json.loads(subprocess.check_output(rules, cwd=root, env=app.env))
                deadline = str(int(time.time()) + 3600)
                subprocess.run([*rules, "until", current["id"], deadline], cwd=root, env=app.env, check=True)
                out, _, _, _ = run([*EDIT, "activate 8", *authority])
                assert f"through Unix second {deadline}" in review_request(out, "host remembers approval")
                manage = [*REVIEW, *(["next"] * 14), "enter", "enter", "yes"]
                out, _, _, report = run([*EDIT, "activate 8", *manage])
                assert ask not in out and len(sent(report, "Read")) == 1, out[-1000:]
                assert "Local rule removed" in out, out[-1000:]
                out, _, _, report = run([*EDIT, "activate 8", "block", "activate 8", *authority])
                review_request(out, "host blocks this operation")
                assert out.count(ask) == 1 and not sent(report, "Read"), out[-1200:]
                out, _, _, report = run([*EDIT, "activate 8", *manage])
                assert ask not in out and not sent(report, "Read"), out[-1200:]
                assert "Local rule removed" in out, out[-1200:]
                print("One-use, session, remembered and blocked reads checked across restarts.", flush=True)
                activity = root / "remembered.json"
                # A previous allowed read has already populated the saved draft.
                # Replace it before testing whether fresh content arrives.
                run([*EDIT, "activate 8", "remember", "change 7 Local unsent draft"], report=activity)
                rule, = json.loads(subprocess.check_output(rules, cwd=root, env=app.env))
                preview = json.loads(subprocess.check_output(
                    [*rules, "preview", rule["id"], activity], cwd=root, env=app.env))
                assert len(preview["possible_matches"]) == 1, preview
                cmd = ["tn-app", "--packages", PACKAGES, "--line", "--profile", profile,
                       "--network", "home", "--activity-report", root / "withheld.json"]
                with tempfile.TemporaryFile() as output, subprocess.Popen(
                        cmd, cwd=app.root, env=dict(app.env, TN_HOLD_NOTE_DELIVERY="1"),
                        stdin=subprocess.PIPE, stdout=output, stderr=subprocess.PIPE) as child:
                    try:
                        child.stdin.write(("\n".join([*EDIT, "activate 8", ""])).encode())
                        child.stdin.flush()
                        import select
                        assert select.select([child.stderr], [], [], 15)[0]
                        assert child.stderr.readline().strip() == b"awaiting-note-delivery"
                        subprocess.run([*rules, "block-provider", rule["id"]], cwd=root, env=app.env,
                                       check=True, timeout=10)
                        child.communicate(b"resume\nquit\n", timeout=15)
                        assert child.returncode == 0
                        output.seek(0)
                        assert b"Meet at the orchard" not in output.read()
                    finally:
                        if child.poll() is None:
                            child.kill()
                held = json.loads((root / "withheld.json").read_bytes())["events"]
                assert len(sent(held, "Read")) == 1
                # The editor already holds the selected reference. No text
                # may follow the block, even after the client verified it.
                supplied = [(e["guest"], e["operation"], e["detail"]["Access"]) for e in held
                            if e["recipient"] == {"Guest": "Notes"} and "Access" in e["detail"]]
                assert supplied == [("Resources", "Invoke", {"direction": "Out", "category": "Identifier"})], supplied
                out, _, _, report = run([*EDIT, "activate 8", *manage])
                assert ask not in out and not sent(report, "Read") and "Local rule removed" in out
                print("Provider blocked after the verified read. No late content reached Notes.", flush=True)
                start = len(audit())
                out, _, _, plain = run([*read, *authority], recording=False)
                assert "Has / no recording" in review_request(out, "host asks again")
                baseline = audit()[start:]
                assert not plain
                start = len(audit())
                out, _, _, _ = run([*read, *authority])
                assert audit()[start:] == baseline
                view = review_request(out, "host asks again")
                assert "Has / text handed to Notes" in view, view[-2600:]
                for select, title in ((0, "Notes"), (2, "Identity data services"), (12, "Item")):
                    start = len(audit())
                    actions = [*read, *REVIEW, *(["next"] * select), "enter"]
                    if select == 12:
                        actions.append("enter")
                    out, _, _, viewed = run(actions)
                    assert audit()[start:] == baseline
                    assert len(sent(viewed, "Read")) == 1 and not sent(viewed, "Submit")
                    assert [e["detail"]["Authority"] for e in viewed if e["operation"] == "ReadText"
                            and "Authority" in e["detail"]] == ["Requested", "Admitted", "Exercised"]
                    assert any(e["operation"] == "Read" and "Ids" in e["recipient"] and
                               e["detail"] == {"Authority": "Admitted"} for e in viewed)
                    assert any(e["detail"] == {"Access": {"direction": "Out", "category": "Text"}}
                               and e["recipient"] == {"Guest": "Notes"} and e["release"] for e in viewed)
                    history = out.rsplit("Activity - " + title, 1)
                    assert len(history) == 2 and "Notes  Read" in history[1]
                    assert "Meet at the orchard" not in history[1]
                assert app.tn("get", address) == first
            recording = mode != "disabled"
            fault = {"unresolved": "TN_INTERRUPT_BEFORE_SUBMIT",
                     "accepted": "TN_INTERRUPT_AFTER_COMMIT", "disabled": "TN_INTERRUPT_AFTER_COMMIT"}.get(mode)
            options = {"journal": {"TN_FAIL_PENDING_NOTE": "1"}, "gap": {"TN_FAIL_ACTIVITY": "1"}}.get(mode, {})
            commands = edit + [*REVIEW, "enter"] if mode in ("gap", "agent") else edit
            if mode == "success":
                # The longer authority review spans two screens. Inspect both.
                commands = [*edit, "activate 10", "yes", *REVIEW, "enter", "previous"]
            if mode == "lost":
                with letter.lose_save_reply(app):
                    out, proposals, attempts, events = run(edit, report=first_report)
            else:
                report = first_report if mode in ("success", "accepted") else None
                out, proposals, attempts, events = run(commands, fault, recording, report=report, **options)
            if mode not in ("disabled", "gap"):
                assert len(sent(events, "SignRecord")) == 1
                signing, = sent(events, "SignRecord")
                assert signing["guest"] == "Notes" and signing["recipient"] == "Agent"
                assert len(sent(events, "Read")) == 1 and not sent(events, "Describe")
                assert len(sent(events, "List")) == 1
                assert sent(events, "List")[0]["guest"] == "Resources"
                assert sent(events, "Read")[0]["sequence"] < signing["sequence"]
                assert len(sent(events, "Submit")) == len(attempts)
            if mode in ("agent", "journal"):
                assert not proposals and not attempts and not accepted(events)
                assert signatures() == before + 1
                op, outcome = ("SignRecord", "Refused") if mode == "agent" else ("Journal", "LocalFailure")
                assert any(e["operation"] == op and e["detail"] == {"Outcome": outcome} for e in events)
                assert app.tn("get", address) == first and not app.tn(*watch, "--cursor", cursor)["notices"]
                print(f"{mode} blocked the save before submission", flush=True)
                return
            proposal, = proposals
            assert signatures() == before + 1
            assert proposal["expected"] == first["revision"] == 1 and proposal["revision"] == 2
            assert proposal["item"] == first["key"]
            assert proposal["provider"] == route["provider"] == first["accepted_by"]
            assert proposal["assignment"] == route["assignment_revision"]
            failures = {"unresolved": [], "refused": ["refused"], "lost": ["unknown"]}
            assert attempts == failures.get(mode, ["accepted"]), attempts
            if mode == "success":
                assert "Reference returned" in out, out[-2500:]
                assert "Activity" in out and "accepted revision 2" in out, out[-3900:]
                assert "sent Record" in out and "1 accepted revisions" in out
            if mode == "gap":
                assert "gaps" in out and not events
            if mode in ("accepted", "success"):
                evidence, = accepted(events)
                assert bytes(evidence["digest"]).hex() == proposal["digest"]
                assert sent(events, "Submit")[0]["action"] == signing["action"]
            else:
                assert not accepted(events)
            if mode in ("refused", "lost"):
                assert "Indeterminate" in out, out

    # Restart with space for another revision. Reconciliation may inspect but
    # cannot submit, even when the quota would now allow the refused edit.
    with app.operator(10), desktop(restart=True):
        if mode == "lost":
            earlier = signatures()
            letter.retry(app, address, proposal)
            assert signatures() == earlier + 1
        before = signatures()
        out, saved, attempts, recovered = run([*RECONCILE, *REVIEW, "enter"], recording=recording,
                                               report=second_report if mode in ("accepted", "lost") else None)
        assert not saved and not attempts and signatures() == before
        assert not sent(recovered, "Submit") and not sent(recovered, "SignRecord") and not accepted(recovered)
        interrupted = mode in ("accepted", "disabled", "lost", "refused", "unresolved")
        assert len(sent(recovered, "Read")) == int(recording and interrupted)
        if events and recovered:
            assert events[0]["session"] != recovered[0]["session"]
        expected = "No unresolved save" if not interrupted else (
            "Save confirmed" if mode in ("accepted", "disabled", "lost") else "Outcome unknown. No retry")
        assert expected in out, out
        record = app.tn("get", "--limited", address)
        changes = app.tn(*watch, "--cursor", cursor)["notices"]
        if mode in ("accepted", "success", "disabled", "gap", "lost"):
            assert record["digest"] == proposal["digest"] and record["value"] == "Meet by the gate"
            change, = changes
            assert change["revision"] == 2 and change["key"] == first["key"]
            if mode == "lost":
                jo, reader, network = letter.share(app, address, record)
            if mode in ("accepted", "lost"):
                assert "found earlier revision 2" in out and "Recovered" in out and any("Inspected" in e["detail"] for e in recovered)
            if mode == "success":
                path = root / "edit.txt"
                path.write_text("Meet at the south gate")
                put = subprocess.run(["tn", "-o", "json", "put", address, path, "--schema",
                                      "personal/note/1", "--expected", "2", "--activity"],
                                     cwd=app.root, env=app.env, capture_output=True, timeout=30, check=True)
                second_report.touch(mode=0o600)
                second_report.write_bytes(put.stderr)
                cli = json.loads(put.stderr)["events"]
                third, = accepted(cli)
                assert third["revision"] == 3 and all(e["source"] == "Cli" for e in cli)
                assert b"south gate" not in put.stderr
                assert app.tn("get", address)["digest"] == bytes(third["digest"]).hex()
                assert [n["revision"] for n in app.tn(*watch, "--cursor", cursor)["notices"]] == [2, 3]
        else:
            assert record == first and not changes
    if mode == "lost":
        letter.review(app, first_report, second_report, jo, reader, network, record)
        return
    if mode in ("success", "accepted"):
        offline_review(app, first_report, second_report, {2, 3} if mode == "success" else {2})
    print(f"Friday revision 2 {mode}. Restart made no further signature or submission.", flush=True)


def notebook(root):
    """Manage several saved notes directly. Check each result outside the editor."""
    app = install(root, BIN, "home")

    def open_notes(*events, profile="notebook", check_list=False):
        result = subprocess.run(
            ["tn-app", "--packages", PACKAGES, "--line", "--network", "home",
             "--profile", app.home / profile, "--shortcut", "Notes"],
            env=dict(app.env, TN_CHECK_ACTIVITY="1") if check_list else app.env,
            cwd=app.root, timeout=30, text=True, capture_output=True,
            input="\n".join(["enter", *events, "quit", ""]), check=True)
        assert "Worker lost" not in result.stdout, result.stdout[-1200:]
        if check_list:
            snapshot, = [json.loads(line.split(" ", 1)[1]) for line in result.stderr.splitlines()
                         if line.startswith("session-activity ")]
            assert not snapshot["truncated"] and not snapshot["gaps"]
            activity = snapshot["events"]
            listed, = sent(activity, "List")
            assert listed["guest"] == "Notes"
            assert not sent(activity, "Read") and not sent(activity, "Submit")
        return result.stdout

    with app.operator(100):
        with app.agent(50):
            app.tn("persona", "create", "mira")
            app.tn("network", "enroll", "mira", "--network", "home")
            app.tn("persona", "use", "mira", "--network", "home")
            app.tn("collection", "create", "notes", "--schema", "personal/note/1")
            assert not app.tn("collections")["incomplete"]
        with app.console(["tn-agent", "serve", "--desktop"],
                         app.password + b"remember mira\n" + b"yes\n" * 200, ["agent", "lock"]):
            new = ["change 7 Orchard gate", "activate 9"]
            out = open_notes("activate 11", "notes-block", profile="blocked")
            assert "Block all notes access" in out, out
            out = open_notes(*new, "activate 11", "activate 14", profile="blocked")
            assert "Host approval" not in out and "Denied" in out, out
            assert not app.tn("ls", "notes")["records"]
            out = open_notes("activate 11", "notes-read")
            assert "No notes saved here yet" in out, out
            out = open_notes("activate 12", *new, "no", "activate 12", "activate 13")
            assert "Discard unsaved changes?" in out and "Orchard gate" in out.rsplit("TN Network", 1)[-1], out
            out = open_notes("activate 9", "notes-write")
            assert out.count("Host approval") == 1 and "Service accepted" in out, out
            first, = app.tn("ls", "notes")["records"]
            # Launch with a remembered list grant. No load gesture, no body
            # read until the user selects a reference, no prompt on a redraw.
            out = open_notes("redraw", check_list=True)
            assert "My notes" in out and "Orchard gate" in out and "Host approval" not in out, out
            assert "Text: Orchard gate" not in out, out
            out = open_notes("activate 100", "change 7 Garden gate", "activate 9",
                             "activate 12", "change 7 Saturday", "activate 9", "activate 11")
            last = out.rsplit("TN Network", 1)[-1]
            assert "Host approval" not in out and "Text: Orchard gate" in out, out
            assert all(word in last for word in ("Garden gate", "Saturday", "r2", "r1")), last
            assert "Orchard gate" not in last
            before = {r["key"]: r for r in app.tn("ls", "notes")["records"]}
            other, = before.keys() - {first["key"]}
            assert app.tn("get", "notes/" + first["key"])["value"] == "Garden gate"
            assert app.tn("get", "notes/" + other)["value"] == "Saturday"
            reopened = open_notes().rsplit("TN Network", 1)[-1]
            assert reopened.index("Saturday") < reopened.index("Garden gate"), reopened
            out = open_notes("activate 101", "change 7 South gate", "activate 9", "change 7 Still editing")
            assert "Text: Garden gate" in out and "Service accepted" in out, out
            recovered = open_notes()
            assert "Text: Still editing" in recovered and "My notes" not in recovered, recovered
            after = {r["key"]: r for r in app.tn("ls", "notes")["records"]}
            assert after.keys() == before.keys() and after[other] == before[other]
            assert after[first["key"]]["revision"] == before[first["key"]]["revision"] + 1
            assert app.tn("get", "notes/" + first["key"])["value"] == "South gate"
            # A different profile starts without labels or remembered approvals.
            out = open_notes("activate 11", "yes", "activate 100", "no", profile="other")
            assert out.count("Host approval") == 2 and "South gate" not in out and "Saturday" not in out, out
            out = open_notes(*new, "notes-both", profile="both")
            assert "Service accepted" in out, out
            out = open_notes("activate 100", "change 7 Friday", "activate 9", profile="both")
            assert "Host approval" not in out and "Service accepted" in out, out
            saved = app.tn("ls", "notes")["records"]
            assert len(saved) == 3
            # Withdraw automatic writes without disturbing the list/read grant.
            rules = ["tn-app", "rules", app.home / "both"]
            grants = json.loads(subprocess.check_output(rules, cwd=app.root, env=app.env))
            write, = [rule for rule in grants if "create and revise all notes" in rule["label"]]
            subprocess.run([*rules, "ask", write["id"]], cwd=app.root, env=app.env, check=True)
            out = open_notes("activate 100", "change 7 Not Friday", "activate 9", "no", profile="both")
            assert "Text: Friday" in out and out.count("Host approval") == 1, out
            assert "Not Friday" in out.rsplit("TN Network", 1)[-1], out
            assert app.tn("ls", "notes")["records"] == saved
            with patch.dict(os.environ, app.env, clear=True), Terminal(
                    BIN / "tn-app", "--packages", PACKAGES, "--profile", app.home / "keyboard",
                    "--network", "home", "--shortcut", "Notes") as t:
                t.resize(32, 110)
                t.frame(None, "> Notes")
                t.frame(b"\r", "Open saved notes")
                t.frame(b"\t", "Save note")
                t.frame(b"\t", "Open saved notes")
                t.frame(b"\r", "Host approval", "Always list", "Always read and write")
                t.frame(b"c", "My notes")
                t.frame(b"\r", "Save changes")
                t.exit(b"\x04")
    print("Notes listed, read, revised and created directly with independent remembered access.", flush=True)


def trial(root):
    app = Installation(root, BIN)
    other = Installation(root / "second", BIN)
    other.root.mkdir()
    for site, name in [(app, "home"), (other, "second")]:
        site.tn("init", "--network", name, "--console-stdin", data=site.password * 2)
    shutil.copy(other.home / "networks/second", app.home / "networks/second")
    profile = app.home / "work"

    def run(*events, network="home", interrupt=False, different=False):
        env = dict(app.env)
        if interrupt:
            env["TN_INTERRUPT_AFTER_COMMIT"] = "1"
        flags = ["--network", network] if network else []
        if different:
            flags.append("--different")
        result = subprocess.run(["tn-app", "--packages", PACKAGES,
                                 "--line", "--profile", profile, *flags],
                                env=env, cwd=root, timeout=60, text=True, capture_output=True,
                                input="\n".join([*events, "quit", ""]))
        assert result.returncode == (86 if interrupt else 0), (result.stderr, result.stdout[-2400:])
        assert "Simulation" not in result.stdout
        return result.stdout

    def agent(choice=b""):
        return app.console(["tn-agent", "serve", "--desktop"],
                           app.password + choice + b"yes\n" * 120, ["agent", "lock"])

    with app.operator(80), other.operator(80):
        with app.agent(120):
            for name, network in (("mira", "home"), ("lee", "home"), ("workshop", "second")):
                app.tn("persona", "create", name)
                app.tn("network", "enroll", name, "--network", network)
                app.tn("--context", f"{name}@{network}", "collection", "create", "notes",
                       "--schema", "personal/note/1")
            assert not app.tn("--context", "workshop@second", "collections")["incomplete"]
            app.tn("persona", "use", "mira", "--network", "home")
            assert not app.tn("collections")["incomplete"]

        with agent(b"remember mira\nremember workshop\n"):
            new = ["enter", "enter"]
            secret = "Orchard gates"
            out = run(*new, "change 7 " + secret, "activate 9", "no")
            assert "Denied" in out and not app.tn("ls", "notes")["records"], out
            assert secret in run(*new)
            assert secret not in run(*new, network="second")
            assert secret not in run(*new, network=None)
            assert secret not in run("enter", "next", "enter")

            # Sidebar choices follow the identity and network, not the host process.
            out = run("organize", "next", "next", "next", "enter", "enter")
            assert "> 3. System Manager" in out, out[-1500:]
            assert "3. System Manager" in run("organize")
            assert "4. System Manager" in run("organize", network="second")
            assert "3. Permissions" in run("networks", "next", "enter", "organize")
            assert "2. Permissions" in run("organize", network=None)
            assert "4. System Manager" in run("organize", "previous", "enter", "enter").rsplit("TN Network", 1)[-1]

            # Personal uses device-local storage, even with the same editor.
            local = "A draft on this device"
            out = run(*new, "networks", "previous", "enter", *new, "change 7 " + local,
                      "networks", "next", "enter", *new)
            before, switched, after = out.partition("In Personal")
            assert switched and "* Home" in before and secret in before
            personal, restored, home = after.partition("In Home")
            assert restored and "* Personal" in personal and local in personal and secret not in personal
            assert "Text: " + secret in home and local not in home
            assert "Text: " + local in run(*new, network=None)

            # An earlier rejected proposal has no authority over an installed attachment.
            switch = ["networks", "next", "enter"]
            attachment = app.home / "networks/second"
            installed = attachment.read_bytes()
            issuer = json.loads(installed)["issuer"]
            conflict = app.home / "pin-conflicts" / str(UUID(bytes=bytes(issuer["id"])))
            conflict.parent.mkdir(exist_ok=True)
            conflict.touch(exist_ok=False)
            out = run(*new, *switch)
            assert "In second" in out and secret not in out.rsplit("In second", 1)[-1], out[-1600:]
            assert attachment.read_bytes() == installed

            # An unreadable attachment still leaves the current editor and draft intact.
            try:
                attachment.write_bytes(b"{}")
                out = run(*new, *switch)
                last = out.rsplit("TN Network", 1)[-1]
                assert "In Home" in last and "* Notes" in last and "Text: " + secret in last, last
                assert "In second" not in out
            finally:
                attachment.write_bytes(installed)

            # Switch twice in one process. Each network has its own Notes draft.
            # A late yes for Home must reach neither signing nor storage.
            other_secret = "River crossing"
            audit = app.home / "audit.jsonl"
            start = audit.stat().st_size
            out = run(*new, "activate 9", *switch, "yes", *new, "change 7 " + other_secret,
                      "networks", "previous", "enter", "yes", *new)
            before, switched, after = out.partition("In second")
            assert switched and "* Home" in before and secret in before and "Host approval" in before, out[-2400:]
            second, restored, home = after.partition("In Home")
            assert restored and "* second" in second and other_secret in second and secret not in second, second
            assert "Text: " + secret in home and other_secret not in home, home
            events = [json.loads(line) for line in audit.read_bytes()[start:].splitlines()]
            assert not any(e["operation"] in ("edit_task", "record") for e in events)
            for context in ("mira@home", "workshop@second"):
                assert not app.tn("--context", context, "ls", "notes")["records"]
            print("Switching networks cancelled the pending save and isolated both drafts", flush=True)

            run(*new, "activate 9", "yes", interrupt=True)
            first, = app.tn("ls", "notes")["records"]
            key = "notes/" + first["key"]
            assert first["revision"] == 1 and app.tn("get", key)["value"] == secret
            out = run(*new, "activate 9", "yes")
            assert "Indeterminate" in out and app.tn("ls", "notes")["records"] == [first], out
            assert "Save confirmed" in (out := run(*RECONCILE)), out
            assert "No unresolved save" in run(*RECONCILE)
            assert app.tn("ls", "notes")["records"] == [first]
            print("Confirmed one signed operation after host loss, zero duplicate writes", flush=True)
            out = run(*EDIT, "activate 8", "block-app", "activate 8", *REVIEW, "enter")
            assert out.count("Read text item 1 revision 1 once?") == 1 and secret not in out
            assert "blocked release" in out, out[-1600:]
            quill = [*EDIT[:-1], "next", "next", "next", "enter"]
            out = run(*quill, "activate 44", "yes")
            assert "Quill" in out and secret in out, out[-1000:]
            out = run(*EDIT, "activate 8", *REVIEW, *(["next"] * 14), "enter", "enter", "yes")
            assert "Read text item" not in out and "Local rule removed" in out and secret not in out
            print("Notes blocked across restarts while Quill could read the selected note", flush=True)
            assert secret not in (out := run(*EDIT, "activate 8", "no")), out
            out = run(*EDIT, "activate 8", "yes")
            assert "Text: " + secret in out, out
            run(*EDIT, "change 7 Earlier version", "activate 9", "yes", interrupt=True)
            assert app.tn("get", key)["value"] == "Earlier version"
            path = root / "other.txt"
            path.write_text("Competing edit")
            app.tn("put", key, path, "--schema", "personal/note/1", "--expected", "2")
            assert "Competing revision retained" in (out := run(*RECONCILE)), out
            assert app.tn("get", key)["value"] == "Competing edit"
            assert "No unresolved save" in run(*RECONCILE)
            assert "Earlier version" in run("host", *(["next"] * 8), "enter")
            print("Preserved the later signed revision without resubmission", flush=True)
            for i in range(6):
                address = "notes/" + sha256(str(i).encode()).hexdigest()
                app.tn("put", address, path, "--schema", "personal/note/1", "--expected", "0")
            listed = run("next", "enter", "activate 1", "yes")
            assert listed.count("Edit text ") == 7 and "Competing edit" not in listed, listed

        with agent(b"once lee\n"):
            assert "Text: " + other_secret in run(*new, network="second")
            assert secret not in run(*new, different=True)
            assert secret in run(*new)
        print("Persona, network, offline and editor drafts remained separate", flush=True)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        notebook(Path(folder))
    compare_month(EDIT)
    for mode in ("lost", "success", "accepted", "disabled", "refused", "unresolved", "agent", "journal", "gap"):
        with tempfile.TemporaryDirectory() as folder:
            friday(Path(folder), mode)
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
