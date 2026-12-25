"""Signed manager applications, private host views and live session evidence."""
from contextlib import contextmanager
from pathlib import Path
import json
import subprocess
import tempfile

from desktop_lab import BIN, PACKAGES, Installation, require_offline
from participants import note
from presentation import Window


@contextmanager
def installed():
    """Use only the launcher's disposable installation. Pin both fixture digests."""
    require_offline()
    cases = json.loads(Path(__file__).with_name("presentation-traces.json").read_text())
    added = []

    def release(*args):
        subprocess.run([BIN / "tn-app", "releases", *args], check=True, timeout=20)

    try:
        for name in ("Applications", "NetworkManager"):
            key = name.lower()
            bundle = PACKAGES / (key + ".tnapp")
            assert not (BIN / "packages" / bundle.name).exists()
            release("approve", bundle, cases[key]["sha256"], "application")
            added.append(name)
            release("install", bundle)
        yield
    finally:
        for name in reversed(added):
            release("remove", name)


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


def usage(p):
    assert p.view["title"] == "Service usage · host"
    rows = "\n".join(p.view["rows"])
    for term in ("Network activity", "Connection", "Switch network", "Providers and storage",
                 "Compute and costs", "Network context", "Pinned IRS", "spending ceiling",
                 "Reserved bandwidth", "Alias orchard", "provider charges", "Host →"):
        assert term not in rows, (term, rows)


def pages():
    # A foreground suspension must remove the guest form. With the budget
    # full, the participant can still reach the host and recover the page.
    with Demo() as p:
        p.open("Notes")
        p.change(7, "Only here")
        original = p.view["instance"]
        p.send("host")
        row(p, "App limits")
        row(p, "Economical")
        row(p, "Custom · one fewer worker")
        p.contains("2/2 workers")
        row(p, "Running apps")
        row(p, "Notes · page")
        row(p, "Suspend page")
        p.send("back")
        p.contains("Suspended")
        assert not p.view["controls"] and "Only here" not in str(p.view)
        p.send("choose", id=0)
        row(p, "Notes · page")
        row(p, "Resume this page")
        assert p.view["instance"] == original
        p.contains("Only here")
    with Demo() as p:
        p.open("Notes")
        original = p.view["instance"]
        p.change(7, "Private watermill")
        p.open("Application Manager")
        assert "Network activity" not in str(p.view["controls"])
        p.button("App limits")
        assert "Network connection" not in p.view["rows"]
        p.send("back")
        p.send("back")
        p.button("Installed")
        p.decide(False)
        p.contains("Access denied.")
        assert "starter" not in str(p.view)
        p.button("Running apps")
        p.contains("3 workers")
        assert "Private watermill" not in str(p.view)
        row(p, "Notes · page")
        p.contains("total CPU")
        p.contains("Resident")
        row(p, "Favor this release")
        p.contains("Weight 2")
        row(p, "Suspend page")
        p.contains("suspended")
        row(p, "Notes · page")
        row(p, "Service usage for this release")
        usage(p)
        p.contains("Release ")
        row(p, "Running apps")
        row(p, "Notes · page")
        row(p, "Resume this page")
        assert p.view["instance"] == original
        p.contains("Private watermill")
        p.send("host")
        row(p, "App limits")
        row(p, "Running apps")
        row(p, "Notes · page")
        row(p, "Close this page")
        p.contains("Unsaved changes")
        old = p.view["ticket"]
        p.decide(False)
        p.send("host")
        row(p, "App limits")
        row(p, "Running apps")
        row(p, "Notes · page")
        row(p, "Close this page")
        p.send("allow", ticket=old)
        assert p.view["kind"] == "review", p.view
        p.decide()
        p.button("Running apps")
        p.contains("2 workers")
        assert "Notes · page" not in str(p.view)
        p.send("back")
        p.send("change", id=5, value="a" * 4000)
        p.contains("Link cleared")
        p.change(5, "a" * 2000)
        p.button("Storage")
        p.decide()
        p.contains("component bytes")
        p.send("activate", id=110)
        p.contains("starter")
        p.change(5, "")
        p.button("Installed")
        p.decide()
        p.send("activate", id=102)
        row(p, "Launch reviewed package")
        p.contains("Signer")
        p.decide()
        p.contains("Private watermill")
        p.open("Network Manager")
        p.button("Connection")
        p.contains("No network selected.")
        row(p, "Compute and costs")
        p.contains("Remote CPU")
        row(p, "Check simulated job status")
        p.contains("No job for this persona")
    print("Local inventory, suspension, per-release priority, stale close, recovery and job status passed")


def network(root):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    with app.operator(100):
        with app.agent(100):
            note(app, "mira", "home", "A private letter")
            app.tn("persona", "use", "mira", "--network", "home")
            storage = app.tn("status")["storage"]
            app.tn("service", "add", "orchard", storage, "--profile", "ids/2")
            app.tn("service", "default", "orchard", "--profile", "ids/2")
        with app.agent(100, "--desktop"):
            with Window(app, "mira", "Notes", "--shortcut", "NetworkManager", "--shortcut", "Applications") as p:
                digest = p.view["release_digest"]
                p.send("activate", id=11)
                p.decide()
                p.send("nav")
                p.button("Network Manager")
                assert "Running apps" not in str(p.view["controls"])
                p.button("Providers and storage")
                p.contains("Alias orchard · default")
                p.contains(storage)
                row(p, "All application traffic")
                p.contains("Notes → IDS")
                p.contains("outbound sends")
                assert "A private letter" not in str(p.view)
                assert "Running apps" not in p.view["rows"]
                p.send("back")
                p.send("nav")
                p.button("Application Manager")
                p.button("Service usage")
                usage(p)
                p.contains("Notes → IDS")
                p.contains(storage)
                p.contains(digest)
                p.contains("outbound sends")
                assert "A private letter" not in str(p.view)
                row(p, "Running apps")
                row(p, "Notes · page")
                row(p, "Service usage for this release")
                usage(p)
                p.contains("Notes → IDS")
                p.contains(digest)
                row(p, "Refresh this view")
                usage(p)
                p.contains(digest)
                p.send("host")
                row(p, "Network connection")
                p.contains("Pinned IRS")
                row(p, "Switch network")
                row(p, "Personal")
                p.contains("closes all open pages")
                p.decide(False)
                p.send("nav")
                p.button("Network Manager")
                p.button("Switch network")
                row(p, "Personal")
                p.decide()
                assert "orchard" not in str(p.view)
                p.button("Network Manager")
                p.button("Application traffic")
                p.contains("No network selected.")
                assert storage not in str(p.view)
            result = subprocess.run(
                [BIN / "tn-app", "--line", "--network", "home", "--offline", "--no-activity",
                 "--profile", app.root / "offline", "--shortcut", "NetworkManager"],
                cwd=root, env=app.env, capture_output=True, check=True, timeout=20, text=True,
                input="enter\nactivate 1\nback\nactivate 2\nback\nactivate 3\nquit\n")
            for term in ("Offline mode", "Pinned IRS", "Alias orchard", "Session recording is off."):
                assert term in result.stdout, (term, result.stdout[-1800:])
    print("Saved pins, live Notes traffic, context switch and offline view passed")


if __name__ == "__main__":
    with installed(), tempfile.TemporaryDirectory() as tmp:
        pages()
        network(Path(tmp))
