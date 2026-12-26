"""Private host workspace, worker controls and live session evidence."""
from pathlib import Path
import json
import os
import signal
import subprocess
import tempfile

from desktop_lab import BIN, Installation, require_offline
from participants import note
from presentation import Window


def row(p, prefix):
    matches = [i for i, label in enumerate(p.view["rows"]) if label.startswith(prefix)]
    assert len(matches) == 1, (prefix, p.view)
    assert not p.view["controls"]
    if p.view["title"] != "Applications":
        assert "companion" not in p.view
    p.send("choose", id=matches[0])


class Demo(Window):
    def __init__(self):
        self.proc = subprocess.Popen(
            [BIN / "tn-app", "--demo", "--packages", BIN / "packages", "--library",
             "--test-provider", self.stream], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.interrupt = False
        self.shortcut = None

    def open(self, name):
        if not self.view["navigating"]:
            self.send("nav")
        self.button("Applications")
        row(self, name)


def inspect_choose(p, label, section=None):
    panel = p.view["inspector"]
    for group in (["sections"] if section else ["tabs", "tools", "destinations", "sections"]):
        choices = [item for item in panel[group] if item["label"] == label]
        if choices:
            command, = choices
            p.send("inspect-choose", id=command["id"])
            return
    raise AssertionError((label, panel))


def inspect_row(p, label):
    panel = p.view["inspector"]
    matches = [r for r in panel["rows"] if r["cells"][0].startswith(label)]
    assert len(matches) == 1, (label, panel)
    p.send("inspect-choose", id=matches[0]["id"])


def children():
    me = os.getpid()
    return set(map(int, Path(f"/proc/{me}/task/{me}/children").read_text().split()))


def pause_notes(p, app):
    def signatures():
        return sum(json.loads(line)["operation"] == "record"
                   for line in (app.home / "audit.jsonl").read_bytes().splitlines())

    signed = signatures()
    p.send("inspect")
    inspect_choose(p, "Permissions")
    for reason in ("new service contact", "identity disclosure", "personal/note/1", "signature request"):
        inspect_choose(p, f"Pause before {reason}")
        inspect_choose(p, "Network")
        inspect_choose(p, "Clear view")
        save = reason == "signature request"
        if save:
            p.change(7, "Never submit this private proposal")
        p.send("activate", id=9 if save else 11)
        assert p.view["title"] == "Before privileged work" and reason in str(p.view["rows"]), p.view
        assert "Never submit" not in str(p.view)
        assert p.view["allow_label"] == "Continue once"
        old = p.view["ticket"]
        if save:
            p.decide()
            assert p.view["title"] == "Host approval"
            p.send("allow", ticket=old)
            assert p.view["title"] == "Host approval"
        p.decide(False)
        assert signatures() == signed
        panel = p.view["inspector"]
        assert "Denied" in str(panel["rows"])
        assert not any(r["cells"][4].endswith(" B") for r in panel["rows"])
        inspect_choose(p, "Permissions")
        inspect_choose(p, f"Stop pausing before {reason}")
    p.change(7, "")
    inspect_choose(p, "Close")


def stalled_request(p, operator, operation):
    # The operator belongs exclusively to this fixture. Hold the reply
    # across multiple frames, including a stale click and an invalid approval.
    os.kill(operator, signal.SIGSTOP)
    try:
        p.send("allow", watch=True)
        waiting = p.view
        assert waiting["kind"] == "progress" and not waiting["controls"]
        assert "Revised private letter" not in str(waiting)
        pending = [r for r in waiting["inspector"]["rows"] if "in progress" in r["cells"][-1]]
        assert pending and pending[0]["cells"][2] == operation, pending
        p.send("inspect-choose", id=pending[-1]["id"])
        assert p.view["inspector"]["selected"] == pending[-1]["key"]
        p.send("inspect-choose", id=0, ticket=waiting["ticket"])
        p.send("allow")
        assert p.view["kind"] == "progress"
        assert p.view["inspector"]["selected"] == pending[-1]["key"]
    finally:
        os.kill(operator, signal.SIGCONT)
    for _ in range(100):
        if p.view["kind"] != "progress":
            break
        p.send("refresh")
    assert p.view["inspector"]["selected"] == pending[-1]["key"]


def inspect_edit(p, storage, operator=None):
    page = p.view["instance"]
    p.send("inspect")
    p.send("activate", id=100)
    if operator:
        stalled_request(p, operator, "Read")
        inspect_choose(p, "Back")
    else:
        p.decide()
    p.contains("A private letter")
    assert p.view["inspector"]["active"] == "Network"
    if operator:
        inspect_choose(p, f"Capture next Notes Submit · page {page} · 4,000 B · 60 s")
        assert "armed" in p.view["inspector"]["status"]
    p.change(7, "Revised private letter")
    p.send("activate", id=9)
    assert "inspector" not in p.view and not p.view["can_inspect"]
    if operator:
        stalled_request(p, operator, "Save")
    else:
        p.decide()
    p.contains("Saved")
    panel = p.view["inspector"]
    assert "private letter" not in str(panel)
    attempts = [row for row in panel["rows"] if row["cells"][4].endswith(" B")]
    submit, = [row for row in attempts if row["cells"][2] == "Submit"]
    assert "Accepted revision 2" in submit["cells"] and submit["cells"][5].endswith(" B"), submit
    assert any(row["cells"][2] == "Read" for row in attempts[:attempts.index(submit)])
    old_ticket = p.view["ticket"]
    p.send("inspect-choose", id=submit["id"])
    if operator:
        panel = p.view["inspector"]
        assert 0 < panel["preview_ms"] <= 60000 and "captured" in panel["status"]
        assert "Revised private letter" in str(panel["details"])
        assert "Revised private letter" not in str(panel["rows"])
    inspect_choose(p, "Open in System Manager")
    panel = p.view["inspector"]
    assert panel["workspace"] and panel["selected"] == submit["key"]
    assert not p.view["controls"] and "preview_ms" not in panel
    assert "private letter" not in str(p.view)
    inspect_choose(p, "Same provider")
    assert storage in p.view["inspector"]["title"]
    inspect_choose(p, "Circuit identity")
    assert "Identity " in p.view["inspector"]["title"]
    inspect_choose(p, "Back")
    inspect_choose(p, "Back")
    assert p.view["inspector"]["selected"] == submit["key"]
    assert "Verified" in str(p.view["inspector"]["details"])
    inspect_choose(p, "Compact Inspector")
    assert "private letter" not in str(p.view["inspector"])
    for term in (storage, "ids/2", "ids/record/2", "personal/note/1", "Record signer", "Circuit identity",
                 "Verified IRS assignment", "Frame flushed", "Frame received", "Verified", f"Initiating page {page}"):
        assert term in str(p.view["inspector"]["details"]), (term, p.view["inspector"]["details"])
    p.send("inspect-choose", id=0, ticket=old_ticket)
    assert p.view["inspector"]["selected"] == submit["key"]
    inspect_choose(p, "Permissions")
    for term in ("ReviseText", "Could /", "May /", "Has /", "Active /"):
        assert term in str(p.view["inspector"]), term
    inspect_choose(p, "Open profile")
    assert p.view["inspector"]["selected"] == "ids/2"
    if operator:
        assert "Saved pin · orchard (default)" in str(p.view["inspector"]["details"])
    for fact in ("Observed sends", "Value limit", "Verified IRS assignment"):
        assert fact in str(p.view["inspector"]["details"]), fact
    inspect_choose(p, "Same provider")
    assert storage in p.view["inspector"]["title"]
    inspect_choose(p, "Back")
    assert p.view["inspector"]["active"] == "Services"
    inspect_choose(p, "Same item")
    assert p.view["inspector"]["title"].startswith("Item ")
    inspect_choose(p, "Same identity")
    assert p.view["inspector"]["title"].startswith("Identity ")
    inspect_choose(p, "Clear view")
    assert not p.view["inspector"]["rows"]
    inspect_choose(p, "Close")
    assert "inspector" not in p.view and p.view["instance"] == page
    p.contains("Revised private letter")


def pages():
    with Demo() as p:
        p.open("Notes")
        p.change(7, "Only here")
        original = p.view["instance"]
        p.send("host")
        row(p, "Desktop budget")
        row(p, "Economical")
        row(p, "Custom · one fewer worker")
        p.contains("2/2 workers")
        row(p, "Running apps")
        assert p.view["inspector"]["active"] == "Running"
        p.contains("2 workers")
        inspect_choose(p, "App limits")
        inspect_row(p, "Notes ")
        inspect_row(p, "CPU per 100 ms")
        inspect_row(p, "60 ms")
        assert p.view["inspector"]["rows"][1]["cells"] == [
            "CPU per 100 ms", "60 ms", "Up to 40 ms"]
        inspect_choose(p, "Desktop budget")
        row(p, "Automatic")
        p.send("back")
        assert p.view["inspector"]["rows"][1]["cells"] == [
            "CPU per 100 ms", "60 ms", "Up to 60 ms"]
        inspect_choose(p, "Desktop budget")
        row(p, "Economical")
        row(p, "Custom · one fewer worker")
        p.send("back")
        inspect_choose(p, "Use desktop defaults")
        inspect_choose(p, "Installed")
        p.contains("starter")
        assert not p.view["controls"] and "Only here" not in str(p.view)
        inspect_choose(p, "Sort by local disk")
        inspect_choose(p, "Network")
        p.contains("No network selected.")
        inspect_choose(p, "Compute")
        p.contains("Remote CPU")
        inspect_choose(p, "Activity")
        inspect_choose(p, "Applications")
        inspect_row(p, "Notes")
        p.contains("total CPU")
        p.contains("Resident")
        inspect_choose(p, "Performance")
        p.contains("total CPU")
        inspect_choose(p, "Back")
        inspect_choose(p, "Favor this release for one minute")
        p.contains("Weight 2")
        inspect_choose(p, "Suspend page and stop its playback")
        p.contains("Suspended")
        inspect_choose(p, "Close")
        assert not p.view["controls"] and "Only here" not in str(p.view)
        p.send("choose", id=0)
        inspect_row(p, "Notes")
        inspect_choose(p, "Resume this page")
        assert p.view["instance"] == original
        p.contains("Only here")
        p.send("host")
        row(p, "System Manager")
        inspect_row(p, "Notes")
        inspect_choose(p, "Close this page…")
        p.contains("Unsaved changes")
        old = p.view["ticket"]
        p.decide(False)
        inspect_choose(p, "Close this page…")
        p.send("allow", ticket=old)
        assert p.view["kind"] == "review", p.view
        p.decide()
        inspect_choose(p, "Running")
        assert all(r["cells"][0] != "Notes" for r in p.view["inspector"]["rows"])
        inspect_choose(p, "Installed")
        while not any(r["cells"][0].startswith("Notes ") for r in p.view["inspector"]["rows"]):
            inspect_choose(p, "More")
        inspect_row(p, "Notes ")
        row(p, "Launch reviewed package")
        p.contains("Signer")
        p.decide()
        p.contains("Only here")
        p.send("host")
        row(p, "Network connection")
        inspect_choose(p, "Compute")
        inspect_choose(p, "Check simulated job status")
        p.contains("No job for this persona")
    print("Worker limit, local inventory, suspension, stale close and draft recovery passed")


def network(root):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    before = children()
    with app.operator(100):
        operator, = children() - before
        with app.agent(100):
            address = note(app, "mira", "home", "A private letter")
            app.tn("persona", "use", "mira", "--network", "home")
            storage = app.tn("status")["storage"]
            app.tn("service", "add", "orchard", storage, "--profile", "ids/2")
            app.tn("service", "default", "orchard", "--profile", "ids/2")
        with app.agent(100, "--desktop"):
            with Window(app, "mira", "Notes", "--activity-report", root / "session.json") as p:
                digest = p.view["release_digest"]
                pause_notes(p, app)
                p.send("activate", id=11)
                p.button("Discard and browse notes")
                p.decide()
                inspect_edit(p, storage, operator)

                # Make a second real request to the same IDS under a different release.
                p.send("nav")
                p.button("Resources")
                p.button("List my notes")
                p.decide()
                browser = p.view["release_digest"]
                page = p.view["instance"]
                assert digest != browser
                p.send("host")
                row(p, "System Manager")
                inspect_choose(p, "Installed")
                assert p.view["inspector"]["link"]
                audit = (app.home / "audit.jsonl").read_bytes()
                for schema, question in [("application-release", "Inspect this release online?"),
                                         ("publication", "Read this catalog online?")]:
                    uri = f"ids://{storage}/{storage}/{storage}/{digest}?schema=tn/{schema}/1"
                    p.send("application-link", value=uri)
                    assert p.view["kind"] == "review" and "inspector" not in p.view
                    p.contains(question)
                    p.contains(uri)
                    p.decide(False)
                    assert p.view["inspector"]["active"] == "Installed"
                assert (app.home / "audit.jsonl").read_bytes() == audit
                inspect_choose(p, "Network")
                p.contains("Pinned IRS")
                inspect_choose(p, "Providers")
                providers = p.view["inspector"]["rows"]
                provider, = [r for r in providers if r["cells"][:2] == [storage, "ids/2"]]
                assert "Alias orchard · default" in provider["cells"][2], provider
                counts = list(map(int, provider["cells"][4:]))
                assert all(counts), counts
                audit = (app.home / "audit.jsonl").read_bytes()
                inspect_choose(p, "Refresh")
                assert p.view["inspector"]["rows"] == providers
                assert (app.home / "audit.jsonl").read_bytes() == audit
                p.send("inspect-choose", id=provider["id"])
                panel = p.view["inspector"]
                assert storage in panel["title"] and "All applications" in panel["title"]
                assert "Accepted revision 2" in str(panel["rows"])
                assert "private letter" not in str(panel)
                inspect_choose(p, "Back")
                inspect_choose(p, "Traffic")
                traffic = [r["cells"] for r in p.view["inspector"]["rows"]
                           if r["cells"][1] == storage and r["cells"][0].endswith("→ IDS")]
                assert {digest, browser} <= {r[7] for r in traffic}, traffic
                assert counts == [sum(int(r[n]) for r in traffic) for n in range(2, 6)]
                inspect_choose(p, "Storage")
                p.contains("Distinct accepted revisions · 1")
                inspect_choose(p, "Compute")
                p.contains("Remote CPU")
                inspect_choose(p, "Costs")
                p.contains("Actual provider charges unknown")
                inspect_choose(p, "Applications")
                inspect_choose(p, "Service usage")
                panel = p.view["inspector"]
                assert "Host →" not in str(panel) and "orchard" not in str(panel)
                notes, = [r for r in panel["rows"] if r["cells"][0] == "Notes → IDS"
                          and r["cells"][1] == storage and r["cells"][7] == digest]
                p.send("inspect-choose", id=notes["id"])
                assert digest in p.view["inspector"]["title"]
                assert "Accepted revision 2" in str(p.view["inspector"]["rows"])
                inspect_choose(p, "Close")

                p.send("host")
                row(p, "Network connection")
                inspect_choose(p, "Switch network")
                row(p, "Personal")
                p.contains("closes all open pages")
                p.decide(False)
                assert p.view["title"] == "System Manager" and "release_digest" not in p.view
                assert p.view["instance"] == page
                inspect_choose(p, "Identities")
                identity = next(r for r in p.view["inspector"]["rows"]
                                if "Circuit identity" in r["cells"][1])
                stale = p.view["ticket"]
                p.send("inspect-choose", id=identity["id"])
                assert identity["cells"][0] in p.view["inspector"]["title"]
                inspect_choose(p, "Back")
                inspect_choose(p, "Switch network")
                row(p, "Personal")
                p.decide()
                assert "inspector" not in p.view
                p.send("host")
                row(p, "Network connection")
                p.contains("No network selected.")
                inspect_choose(p, "Identities")
                p.send("inspect-choose", ticket=stale, id=identity["id"])
                assert not p.view["inspector"]["rows"]
                assert identity["cells"][0] not in str(p.view)
                assert "orchard" not in str(p.view) and storage not in str(p.view)
            assert b"private letter" not in (root / "session.json").read_bytes()
            result = subprocess.run(
                [BIN / "tn-app", "--line", "--network", "home", "--offline", "--no-activity",
                 "--profile", app.root / "offline"],
                cwd=root, env=app.env, capture_output=True, check=True, timeout=20, text=True,
                input="connection\nnext\nnext\nenter\nusage\nquit\n")
            for term in ("Offline mode", "Pinned IRS", "Alias orchard", "Session recording is off."):
                assert term in result.stdout, (term, result.stdout[-1800:])
        with app.agent(100):
            assert app.tn("get", address)["value"] == "Revised private letter"
    print("Saved pins, two callers, verified Notes revision, context switch and offline view passed")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as tmp:
        pages()
        network(Path(tmp))
