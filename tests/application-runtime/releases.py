"""Install, replace and withdraw an independently built editor without a rebuild."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "fixtures/applications"))
from desktop_packages import EDITOR
from sign import FIXTURES, package
sys.path.insert(0, str(HERE.parents[1] / "runtime/tn-app/tests"))
from terminal import Terminal
sys.path.insert(0, str(HERE.parents[1] / "runtime/tn-app/linux"))
import install

LETTER = "d8dd0c75e89772aa0e314563f6f19a771e036c1852a56992b2688dc68303098b"


def developer(run, work):
    """The operator can build privately without an attachment or a starter."""
    project = work / "project"
    identity = json.loads(run("dev", "init", project))
    run("dev", "init", project, ok=False)
    assert not (project / "publisher.json").exists()
    key = project / "development.key"
    assert key.stat().st_mode & 0o077 == 0
    source = json.loads((FIXTURES.parent / "notes/declaration.json").read_bytes())
    source["app"] = "Drafts"
    declaration = work / "declaration.json"
    declaration.write_text(json.dumps(source))
    first = work / "one.tnapp"
    second = work / "two.tnapp"
    sign = ("sign", project, declaration, FIXTURES / "notes.wasm")
    run("publisher", *sign, "1", first, ok=False)
    key.chmod(0o644)
    run("dev", *sign, "1", first, ok=False)
    key.chmod(0o600)
    one = json.loads(run("dev", *sign, "1", first))
    assert one["sha256"] == sha256(first.read_bytes()).hexdigest()
    assert identity["key_sha256"] == sha256(bytes(one["declaration"]["publisher"])).hexdigest()
    assert "seed" not in json.dumps([identity, one])
    assert json.loads(run("releases", "inspect", first))["declaration"] == one["declaration"]
    run("releases", "install", first, ok=False)
    run("releases", "preview", first, ok=False)
    run("releases", "approve", first, "0" * 64, "application", ok=False)

    def install(bundle, digest):
        run("releases", "approve", bundle, digest, "application")
        assert "Text:" in run("releases", "preview", bundle)
        run("releases", "install", bundle)

    def open_editor(*events):
        return run("--profile", work / "dev-profile", "--line", "--shortcut", "Drafts",
                   events=("nav", "enter", *events, "quit", ""))

    install(first, one["sha256"])
    open_editor("change 7 Orchard")
    assert "Text: Orchard" in open_editor()
    source["release"] = "1.0.1"
    declaration.write_text(json.dumps(source))
    run("dev", *sign, "1", second, ok=False)
    two = json.loads(run("dev", *sign, "2", second))
    assert one["sha256"] != two["sha256"]
    other = work / "other-key"
    run("dev", "init", other)
    # Swapping in another valid developer key cannot change this project's identity.
    shutil.copyfile(other / "development.key", key)
    run("dev", *sign, "3", work / "wrong.tnapp", ok=False)
    for field in ("network", "subject", "publisher"):
        assert two["declaration"][field] == one["declaration"][field]
    run("releases", "install", second, ok=False)
    assert "Text: Orchard" in open_editor()
    install(second, two["sha256"])
    view = open_editor()
    assert "Text:" in view and "Orchard" not in view, view
    install(first, one["sha256"])
    assert "Text: Orchard" in open_editor()
    run("releases", "remove", "Drafts")
    print("Signed and installed a private build, required new approval and restored its draft")


def test_empty(starter, home):
    """An empty installation can receive its first Home and editor independently."""
    home.mkdir()
    programs = ("tn-app", "tn-worker")
    for program in programs:
        shutil.copy(starter / program, home)
    install.provision(home, empty=True)
    profile = home.parent / "empty-profile"

    def run(*args, events=(), ok=True):
        reply = subprocess.run([home / "tn-app", *args], cwd=home.parent, env={},
                               input="\n".join(events), capture_output=True, text=True, timeout=15)
        assert (reply.returncode == 0) == ok, reply
        return reply.stdout

    def recovery():
        assert not run("releases", "list")
        assert not any((home / "packages").iterdir())
        assert json.loads((home / "admissions.json").read_bytes()) == []
        view = run("--profile", profile, "--line", events=("host", "quit", ""))
        assert "No Home" in view and "Host settings" in view, view

    recovery()
    developer(run, home.parent)
    recovery()
    inventory = json.loads((starter / "admissions.json").read_bytes())
    sidebar = next(item for item in inventory if item["app"] == "Sidebar")
    for package, digest, role in [
        (starter / "packages/sidebar.tnapp", sidebar["sha256"], "home"),
        (HERE / "letter.tnapp", LETTER, "application"),
    ]:
        assert json.loads(run("releases", "inspect", package))["sha256"] == digest
        run("releases", "install", package, ok=False)
        run("releases", "approve", package, digest, role)
        run("releases", "install", package)
    args = ("--profile", profile, "--shortcut", "Letter", "--line")
    run(*args, events=("enter", "change 7 First draft", "quit", ""))
    view = run(*args, events=("enter", "quit", ""))
    assert "Letter (1 lines): First draft" in view, view
    # Only Sidebar fits. The editor must not see its saved private text.
    restrict = ("host", "previous", "previous", "enter", "next", "enter",
                "next", "next", "enter", "enter", "back", "back", "enter")
    blocked = run(*args, events=(*restrict, "quit", ""))
    assert "Need 1 worker" in blocked and "First draft" not in blocked, blocked[-1500:]
    restored = run(*args, events=(*restrict, "host", "previous", "previous", "enter",
                                  "enter", "back", "back", "enter", "quit", ""))
    assert "Letter (1 lines): First draft" in restored, restored[-1500:]
    for name in ("Letter", "Sidebar"):
        run("releases", "remove", name)
    recovery()
    for program in programs:
        assert install.sha256(home / program) == install.sha256(starter / program)
    print("Empty host installed Sidebar and Letter, reopened the draft and recovered after removal")


def test(home):
    host = home / "tn-app"
    worker = home / "tn-worker"
    packages = home / "packages"
    inputs = home.parent / "inbox"
    profile = home.parent / "profile"

    def binaries():
        return [sha256(path.read_bytes()).hexdigest() for path in (host, worker)]

    def release(*args, ok=True):
        reply = subprocess.run([host, "releases", *args], cwd=home.parent, env={},
                               capture_output=True, text=True, timeout=6)
        assert (reply.returncode == 0) == ok, reply
        return reply.stdout

    def desktop(events):
        result = subprocess.run([host, "--demo", "--packages", packages, "--library", "--line",
                                 "--profile", profile], input="\n".join(events + ["quit", ""]),
                                capture_output=True, text=True, check=True, timeout=12)
        return result.stdout

    def private(*events):
        result = subprocess.run([host, "--shortcut", "Letter", "--line",
                                 "--profile", home.parent / "private"], env={},
                                input="\n".join(["enter", *events, "quit", ""]),
                                capture_output=True, text=True, check=True, timeout=15)
        assert "Letter (" in result.stdout
        return result.stdout

    def admits(data, allowed, mode="--load"):
        response = subprocess.run([worker, mode], cwd=home.parent, env={},
                                  input=struct.pack("<I", len(data)) + data,
                                  capture_output=True, timeout=6)
        assert response.stdout == (b"TNR2TNA1" if allowed else b"TNR2"), response
        assert response.returncode == (0 if allowed else 1)

    before = binaries()
    assert "Browse recordings" in release("preview", packages / "player.tnapp")
    assert "Browse screenings" in release("preview", packages / "screenings.tnapp")
    letter = HERE / "letter.tnapp"
    data = letter.read_bytes()
    assert sha256(data).hexdigest() == LETTER
    raw = data[68 + int.from_bytes(data[64:68], "little"):]
    inspected = json.loads(release("inspect", letter))
    assert inspected["sha256"] == LETTER
    assert inspected["declaration"]["permissions"] == EDITOR

    # Independent worker policy for two authors who chose the same title.
    # The operator can revoke one without touching the other or the starter.
    policy = home / "participant-reviews.json"
    second = home.parent / "unrelated.tnapp"
    overrides = {k: v for k, v in inspected["declaration"].items()
                 if k not in ("app", "publisher", "length", "sha256", "subject")}
    other = package(raw, "Letter", seed=bytes(range(32)), subject=list(range(16)), **overrides)
    second.write_bytes(other)
    digest = sha256(other).hexdigest()
    release("review", letter, LETTER)
    admits(other, False, "--reviewed")
    release("review", second, digest)
    admits(other, True, "--reviewed")
    admits(data, True, "--reviewed")
    admits(other, False)
    release("unreview", digest)
    admits(other, False, "--reviewed")
    admits(data, True, "--reviewed")
    release("unreview", LETTER)
    # Even a matching local digest cannot stand in for a code signature.
    forged = bytes([data[0] ^ 1]) + data[1:]
    second.write_bytes(forged)
    altered = sha256(forged).hexdigest()
    release("review", second, altered, ok=False)
    policy.unlink()
    policy.write_text(json.dumps([{"app": "Letter", "kind": "application", "sha256": altered}]))
    policy.chmod(0o444)
    admits(forged, False, "--reviewed")
    policy.unlink()

    prior = home.parent / "review.json"
    prior.write_text(json.dumps(inspected))
    assert not json.loads(release("inspect", letter, prior))["added_or_changed"]
    # A host upgrade adding a read before revision requires review even
    # when the guest release itself is unchanged.
    old = json.loads(prior.read_text())
    revision, = [row for row in old["text_adapter"] if row["operation"] == "revise-text"]
    assert "desktop" in revision["host_support"]
    assert "separate network signing confirmation" in revision["decision"]
    assert "text" not in inspected["broad_features"]
    player = json.loads(release("inspect", packages / "player.tnapp"))
    assert "presentation" in player["broad_features"] and not player["text_adapter"]
    assert revision["network_adapter"]["assigned_provider"] == ["ids/2", ["Read", "Submit"]]
    revision["network_adapter"]["assigned_provider"][1].remove("Read")
    prior.write_text(json.dumps(old))
    changed, = json.loads(release("inspect", letter, prior))["added_or_changed"]
    assert changed["operation"] == "revise-text"
    assert "SignRecord" in changed["network_adapter"]["signer"][1]

    # Compare two valid declarations over identical Notes code and scopes.
    # A change in when a list may be requested must show up in the review.
    candidate = home.parent / "candidate.tnapp"
    notes = packages / "notes.tnapp"
    declaration = json.loads(release("inspect", notes))["declaration"]
    assert declaration["list_on_open"] == 11
    manual = {k: v for k, v in declaration.items()
              if k not in ("app", "publisher", "length", "sha256", "list_on_open")}
    candidate.write_bytes(package((FIXTURES / "notes.wasm").read_bytes(), "Notes", **manual))
    prior.write_text(release("inspect", candidate))
    old = json.loads(prior.read_bytes())["declaration"]
    assert old == {k: v for k, v in declaration.items() if k != "list_on_open"}
    changed, = json.loads(release("inspect", notes, prior))["added_or_changed"]
    assert changed["operation"] == "list-items" and changed["scope"] == "collection"
    assert "direct launch" in changed["decision"] and "existing grant" in changed["decision"]

    # Each candidate carries a valid publisher signature over the same code.
    # Refuse an obsolete or ambiguous limit even before release approval.
    fields = {k: v for k, v in inspected["declaration"].items()
              if k not in ("app", "publisher", "length", "sha256", "permissions")}
    viewer = EDITOR | {"optional": [["read-text", "selected"]]}
    candidate.write_bytes(package(raw, "Letter", **fields, permissions=viewer))
    prior.write_text(release("inspect", candidate))
    new = json.loads(release("inspect", letter, prior))["added_or_changed"]
    assert {row["operation"] for row in new} == {"create-text", "revise-text", "return-reference"}
    for change in [
        {},
        {"interface": "tn:host@0.11.0", "permissions": EDITOR},
        {"list_on_open": 11, "permissions": EDITOR},
        {"permissions": EDITOR | {"profile": "application-runtime/2"}},
        {"permissions": EDITOR | {"optional": [["send-text", "selected"]]}},
        {"permissions": EDITOR | {"optional": [["revise-text", "collection"]]}},
        {"permissions": EDITOR | {"required": [["read-text", "selected"]]}},
        {"permissions": EDITOR | {"optional": [["list-items", "collection"]]}},
        {"permissions": EDITOR | {"required": [["read-snapshot", "snapshot"]]}},
    ]:
        proposal = package(raw, "Letter", **(fields | change))
        candidate.write_bytes(proposal)
        release("inspect", candidate, ok=False)
        release("approve", candidate, sha256(proposal).hexdigest(), "application", ok=False)
    release("receive", letter, "0" * 64, inputs, ok=False)
    assert not inputs.exists()
    release("receive", letter, LETTER, inputs)
    for command in ["install", "preview"]:
        release(command, inputs, ok=False)
    assert "Letter" not in release("list")
    admits(data, False)
    release("approve", inputs, "0" * 64, "application", ok=False)
    release("approve", inputs, LETTER, "application")
    assert "Letter" not in release("list")
    assert "Letter (0 lines)" in release("preview", inputs)
    release("install", inputs)
    admits(data, True)
    admits(raw, False)
    for offset in [0, 72, -1]:
        altered = bytearray(data)
        altered[offset] ^= 1
        inputs.write_bytes(altered)
        release("install", inputs, ok=False)
        admits(altered, False)
    # The same public test key can sign a different declaration over the very
    # same reviewed code. Neither host nor worker may inherit that approval.
    version = package(raw, "Letter", interface="tn:host@1.0.0", world="sandbox",
                      state="private-2", release="1.0.2", sequence=3, features=[], optional=["text"], permissions=EDITOR,
                      offers=[["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]])
    inputs.write_bytes(version)
    release("install", inputs, ok=False)
    admits(version, False)

    hidden = home.parent / "hidden"
    worker.rename(hidden)
    assert "Letter" in release("list")
    hidden.rename(worker)
    launch = ["enter", "next", "enter", "next", "enter", "activate 1"]
    choose = launch + ["next"] * 7 + ["enter"]
    edit = desktop(choose + ["change 7 Invitation", "activate 9", "yes", "activate 10", "yes",
                             "activate 5", "yes"])
    assert "Letter (1 lines): Invitation" in edit and "Reference returned" in edit
    assert "list=0 read=1 write=1" in edit
    remembered = desktop(launch)
    assert "Letter (0 lines)" in remembered and "Open with" not in remembered
    assert "list=0 read=0 write=0" in remembered

    assert "Orchard draft" in private("change 7 Orchard draft")
    assert "Orchard draft" in private()

    # A menu selection and a draft each refer to the exact package seen.
    with Terminal(host, "--demo", "--packages", packages, "--library") as terminal:
        terminal.frame(None, "> Personal")
        terminal.frame(b"\r", "> Resources")
        terminal.frame(b"\t", "> Applications")

        def open_letter():
            terminal.frame(b"\r", "> Notes")
            terminal.frame(b"\x1b[A", "> Letter")
            return terminal.frame(b"\r", "Letter (")

        assert "0 lines" in open_letter()
        for key in b"private draft":
            terminal.frame(bytes([key]), "Letter (1 lines)")
        terminal.frame(b"\x1b", "> Letter")
        release("approve", inputs, sha256(version).hexdigest(), "application")
        assert "Letter" not in release("list")
        admits(data, False)
        release("install", inputs)
        terminal.frame(b"\r", "Package or restricted worker unavailable")
        terminal.frame(b"\x1b[12~", "> Applications")
        assert "private draft" not in open_letter()
        assert "Orchard draft" not in private()
        assert "New edition" in private("change 7 New edition")
        terminal.frame(b"\x1b", "> Letter")
        release("approve", letter, LETTER, "application")
        release("install", letter)
        terminal.frame(b"\x1b[12~", "> Applications")
        assert "private draft" in open_letter()
        previous = private()
        assert "Orchard draft" in previous and "New edition" not in previous
        terminal.exit(b"\x04")
    release("approve", inputs, sha256(version).hexdigest(), "application")
    release("install", inputs)
    admits(version, True)
    assert "New edition" in private()
    assert "Handler changed" in desktop(launch)
    release("remove", "Letter")
    admits(version, False)
    assert "Letter" not in release("list") and not (packages / "letter.tnapp").exists()
    assert "Handler changed" in desktop(launch)
    for name in ("Sidebar","Shortcuts"):
        release("remove", name)
    recovered = desktop(["host", "next", "next", "next", "next", "next", "enter",
                         "enter", "next", "enter", "enter", "change 7 Recovered"])
    assert "No Home" in recovered and "Text: Recovered" in recovered
    # Observe uses the same code as Notes, but can see only one local
    # projection. Neither the normal library nor an editor can substitute.
    observe = FIXTURES / "observe.tnapp"
    signed = observe.read_bytes()
    assert signed[68 + int.from_bytes(signed[64:68], "little"):] == (FIXTURES / "notes.wasm").read_bytes()
    report = json.loads(release("inspect", observe))
    row, = report["text_adapter"]
    assert row["operation"] == "read-snapshot" and row["scope"] == "snapshot"
    assert row["required"] and "network_adapter" not in row
    release("preview-snapshot", observe, ok=False)
    release("preview-snapshot", packages / "notes.tnapp", ok=False)
    pin = "fd28469e177141a3e944bc9bce9f78be01a7f122292c3b47062ac217af4c415d"
    release("approve", observe, pin, "application")
    release("preview", observe, ok=False)
    assert json.loads(release("preview-snapshot", observe)) == {
        "rendered": "Notes Save Simulated", "save": "Denied", "replay": "Denied"
    }
    release("remove", "Observe")
    release("preview-snapshot", observe, ok=False)
    print("Observe received only the selected synthetic save. Replay and save denied.")
    assert binaries() == before
    print("Letter received, denied, approved, previewed, installed, used, updated and removed")
    print("Same binaries, zero reads from remembered choice, recovery without either Home")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test_empty(Path(sys.argv[1]).resolve(), Path(tmp) / "empty")
        test(Path(shutil.copytree(sys.argv[1], Path(tmp) / "installation")))
