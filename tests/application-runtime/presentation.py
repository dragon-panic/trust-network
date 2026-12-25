"""Script the trusted window channel of the IPC test build, without a display."""
import json
from pathlib import Path
import re
import select
import subprocess
import tempfile

from desktop_lab import BIN, PACKAGES, Installation, require_offline


class Window:
    stream = "--view-stream"

    def __init__(self, app, person, shortcut, *options, profile=None, interrupt=False):
        binding = app.tn("program", "--network", "home", "show", "tn-app")
        if person not in binding["personas"]:
            app.tn("program", "--network", "home", "bind", "tn-app", person)
        app.tn("program", "--network", "home", "use", "tn-app", person)
        cmd = ["tn-app", "--network", "home", "--packages", PACKAGES,
               "--profile", app.root / (profile or person), "--shortcut", shortcut,
               self.stream, *options]
        self.interrupt = interrupt
        env = dict(app.env, TN_INTERRUPT_RELEASE="1") if interrupt else app.env
        self.proc = subprocess.Popen(cmd, cwd=app.root, env=env, stdin=subprocess.PIPE,
                                     stdout=subprocess.PIPE)
        self.shortcut = shortcut

    def __enter__(self):
        try:
            self.read()
            if self.shortcut is not None:
                self.button(self.shortcut)
                assert self.view["title"] == self.shortcut, self.view
            return self
        except BaseException:
            self.proc.kill()
            self.proc.wait()
            raise

    def __exit__(self, kind, *_):
        if kind is None and self.interrupt:
            assert self.proc.poll() == 86, "expected a lost post release reply"
        elif kind is None:
            self.send("quit")
            assert self.proc.wait(timeout=8) == 0
        else:
            self.proc.kill()
            self.proc.wait()

    def read(self):
        assert select.select([self.proc.stdout], [], [], 25)[0], "window timeout"
        self.view = json.loads(self.proc.stdout.readline())
        assert not {"state", "proposal", "handle", "credential"} & self.view.keys()
        if self.view["kind"] in ("review", "file"):
            assert not self.view["controls"]
        assert "Worker lost" not in self.view["notice"], self.view

    def send(self, action, ticket=None, **fields):
        answer = dict(ticket=ticket or self.view["ticket"], action=action, **fields)
        self.proc.stdin.write(json.dumps(answer).encode() + b"\n")
        self.proc.stdin.flush()
        if self.interrupt and action == "activate" and fields["id"] == 20:
            assert self.proc.wait(timeout=20) == 86 and not self.proc.stdout.read()
        elif action != "quit":
            self.read()

    def button(self, label):
        choices = [c["Button"] for c in self.view["controls"] if "Button" in c]
        ids = [n for n, text in choices if text == label or text == "Go to " + label]
        assert len(ids) == 1, (label, choices, self.view)
        self.send("activate", id=ids[0])

    def change(self, id, value):
        self.send("change", id=id, value=value)
        assert any(field["value"] == value for c in self.view["controls"] for k, field in c.items()
                   if k in ("Multiline", "TextField") and field["id"] == id), self.view

    def contains(self, text):
        assert text in json.dumps(self.view, ensure_ascii=False), (text, self.view)

    def decide(self, allow=True):
        assert self.view["kind"] == "review", self.view
        self.send("allow" if allow else "deny")

    def save_theme(self):
        before = self.view
        self.send("theme")
        assert self.view["preview"] and before["theme"] != self.view["theme"]
        self.send("theme-save")
        assert not self.view["preview"]
        for key in ("context", "instance", "kind", "controls", "focus", "rows"):
            assert before[key] == self.view[key], key


def compare(app, home, window):
    # Same profile, reviewed package, persona and decisions on both paths.
    with window(app, "mira", "Publisher", "--activity-report", app.root / "window.json") as p:
        p.button("Show my feed link")
        p.decide(False)
        assert not any("Address" in c for c in p.view["controls"])
        p.button("Show my feed link")
        p.decide()
        p.send("copy", id=24)
        assert p.view["copied"] == home
    result = subprocess.run(
        ["tn-app", "--network", "home", "--packages", PACKAGES, "--profile", app.root / "mira",
         "--shortcut", "Publisher", "--activity-report", app.root / "line.json", "--line"],
        input="enter\nactivate 21\nno\nactivate 21\nyes\ncopy 24\nquit\n",
        env=app.env, cwd=app.root, capture_output=True, text=True, timeout=25, check=True)
    assert result.stdout.splitlines().count("Copied " + home) == 1
    def activity(name):
        snapshot = json.loads((app.root / name).read_bytes())
        assert not snapshot["truncated"] and not snapshot["gaps"]
        return [(e["guest"], e["operation"], e["detail"]) for e in snapshot["events"]]
    graphical, line = activity("window.json"), activity("line.json")
    assert graphical == line and any(app == "Publisher" for app, _, _ in line), (graphical, line)
    print("Window and line mode matched the link, operations, decisions and outcomes.")


def exercise(app, home, reading, window):
    with window(app, "mira", "Publisher") as p:
        p.button("Personal feed")
        stale = p.view["ticket"]
        p.save_theme()
        p.send("allow", ticket=stale)
        p.contains("Set up Personal feed for public posts?")
        p.decide()
        p.contains("Make your publications discoverable?")
        p.decide(False)
        p.contains("Choose a public feed")
        p.button("Personal feed")
        p.decide()
        p.decide()
        assert p.view["public_action"] == 20 and p.view["focus"] == 2
    assert not app.tn("ls", "tn-publications")["records"]
    assert not app.tn("ls", "tn-works")["records"]
    compare(app, home, window)
    first = "Friday at the orchard.\nBring café and roses 🌹"
    with window(app, "mira", "Publisher") as p:
        p.change(116, first)
        p.save_theme()
        assert not p.view["theme"]["compact"]
        p.button("Switch feed")
        p.change(118, "Orchard")
        p.button("Create public feed")
        p.contains("Set up Orchard for public posts?")
        p.decide()
        p.change(116, "Keep this draft separate.")
        p.button("Switch feed")
        p.button("Personal feed")
        assert p.view["controls"][2]["Multiline"]["value"] == first
        p.button("Show my feed link")
        p.decide(False)
        assert not any("Address" in c for c in p.view["controls"])
        stale = p.view["ticket"]
        p.button("Post publicly to Personal feed")
        p.contains("Posted to your feed.")
        p.send("activate", ticket=stale, id=20)
        p.contains("Posted to your feed.")
        p.button("Show my feed link")
        p.decide()
        assert p.view["copied"] is None
        p.send("copy", id=24)
        copied = p.view["copied"]
        assert copied == home
    post, = app.tn("ls", "tn-works")["records"]
    assert post["revision"] == 1
    with window(app, "jo", "Reader", "--theme", "compact") as r:
        r.send("theme-save")
        r.change(100, copied)
        assert r.view["kind"] == "form"
        r.button("Read public edition or work")
        r.decide()
        r.button("Open post 1")
        r.decide()
        r.decide()
        r.contains("Friday at the orchard.")
        r.change(104, reading)
        r.button("Follow privately")
        r.decide()
        follow = re.search(r"Private follow ([a-f0-9]{64})", str(r.view["controls"]))
        assert follow, r.view
    with window(app, "mira", "Publisher") as p:
        p.change(116, "See you on Saturday.")
        p.button("Post publicly to Personal feed")
        p.contains("Posted to your feed.")
    with window(app, "jo", "Reader") as r:
        assert r.view["theme"]["compact"]
        r.change(105, follow[1])
        r.button("Refresh public follow")
        r.decide()
        r.decide()
        r.contains("post 2")
    assert len(app.tn("publication", "public", home)["document"]["entries"]) == 2
    print("Window protocol: one setup, two direct posts, exact transfer, follow and restart")
    recovery(app, home, window)


def recovery(app, home, window):
    # Stop after the work is publicly readable but before the feed changes.
    publish = "Post publicly to Personal feed"
    def entries():
        return app.tn("publication", "public", home)["document"]["entries"]
    original = entries()
    with window(app, "mira", "Publisher", interrupt=True) as p:
        p.change(116, "Keep the gate open.")
        p.button(publish)
    assert entries() == original
    works = app.tn("ls", "tn-works")["records"]
    assert len(works) == 3
    with window(app, "mira", "Publisher") as p:
        p.button("Check last submission")
        p.decide()
        p.contains("Public release reconciled")
    # A second desktop with its own private settings advances the same feed.
    with window(app, "mira", "Publisher", profile="other") as q:
        q.button("Personal feed")
        q.decide()
        q.change(116, "From the second desktop.")
        q.button(publish)
        q.contains("Posted to your feed.")
    changed = entries()
    assert changed[1:] == original
    with window(app, "mira", "Publisher") as p:
        p.button(publish)
        p.contains("Add this post to your public feed?")
        p.contains("Keep all 3 earlier entries.")
        p.decide(False)
        p.contains("Post public by link")
        assert entries() == changed
    with window(app, "mira", "Publisher") as p:
        p.button(publish)
        p.contains("Keep all 3 earlier entries.")
        p.decide()
        p.contains("Posted to your feed.")
    assert entries()[1:] == changed
    # A changed revision before the next action must stop even the private save.
    with window(app, "mira", "Publisher", profile="other") as q:
        q.change(116, "Wait for the changed list.")
        q.button(publish)
        q.contains("The feed or its servers changed")
        q.decide(False)
    latest = app.tn("ls", "tn-works")["records"]
    assert len(latest) == 4 and all(w in latest for w in works)
    assert len(entries()) == 4 and all(w["revision"] == 1 for w in latest)
    print("Reconciled a lost release, kept a concurrent entry and resumed without duplicate")


def trial(root, window=Window, *, scenario=exercise, extra_collections=()):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    with app.operator(420, "--records"):
        with app.agent(100):
            for name in ("mira", "jo"):
                app.tn("persona", "create", name)
                app.tn("network", "enroll", name, "--network", "home")
            app.tn("persona", "use", "mira", "--network", "home")
            for name, schema in (("tn-publications", "tn/publication/1"),
                                 ("tn-works", "tn/work/post/1"), *extra_collections):
                app.tn("collection", "create", name, "--schema", schema)
            app.tn("collections")
            home = app.tn("publication", "home")
            reading = app.tn("--context", "jo@home", "private", "create", "reading")["collection"]
        with app.agent(540, "--desktop", "--publications", "--reading-collection", reading):
            scenario(app, home, reading, window)


if __name__ == "__main__":
    import a2ui_export
    import a2ui_import

    require_offline()
    a2ui_import.console()
    a2ui_import.window(Window)
    with tempfile.TemporaryDirectory() as tmp:
        trial(Path(tmp), scenario=a2ui_export.check, extra_collections=(("notes", "personal/note/1"),))
    with tempfile.TemporaryDirectory() as tmp:
        trial(Path(tmp))
