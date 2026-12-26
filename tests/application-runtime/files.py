"""End-to-end acceptance with finite console decisions in disposable homes."""
import json
import re
import termios
import os
from pathlib import Path
import pty
import select
import signal
import time
import shutil
import subprocess
import tempfile

from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline
from presentation import Window


# Button numbers are fixture-specific. Host answers never enter the guest.
ACTIONS = ("unlock setup library shares local received next previous refresh search "
           "details check download remove play import folder save replace retain retry "
           "new share edit stop link open reindex history").split()


def activate(command):
    if command.startswith("select "):
        return f"activate {99 + int(command.split()[1])}"
    if command in ACTIONS:
        return f"activate {1 + ACTIONS.index(command)}"
    return command


def desktop(app, supplier, persona, release, *options):
    if persona != "visitor":
        binding = app.tn("program", "--network", "home", "show", "tn-app")
        assert not binding["manager"]
        if persona not in binding["personas"]:
            app.tn("program", "--network", "home", "bind", "tn-app", persona)
        if app.tn("program", "--network", "home", "show", "tn-app")["active"] != persona:
            app.tn("program", "--network", "home", "use", "tn-app", persona)
    return ["tn-app", "--network", "home", "--packages", PACKAGES,
            "--shortcut", release.title(), "--supplier", supplier, *options]


def trial(root, graphical=None):
    home = Installation(root, BIN)
    home.tn("init", "--network", "home", "--console-stdin", data=home.password * 2)
    operator = home.operator(160, "--archive", "--records")

    def agent(app):
        return app.agent(500, "--desktop", "--files")

    def run(app, persona, commands, *options, release="files", errors=False, observe=None):
        start = "setup" if "--setup" in options else "unlock"
        flags = [option for option in options if option != "--setup"]
        if persona == "visitor":
            assert commands in ("1\nyes\n", "1\n")
            commands = "check\nyes\n" if "--offline" in flags else "download\nyes\nyes\n"
        events = ["enter", activate(start), "yes", *map(activate, commands.splitlines()), "quit", ""]
        if observe is not None and release == "viewer":
            events[-2:-2] = ["inspect", "next", "next", "next", "enter"]
        proc = subprocess.run(desktop(app, supplier, persona, release, *flags, "--line"),
                              env=app.env if observe is None else dict(app.env, TN_CHECK_ACTIVITY="1"),
                              input="\n".join(events).encode(), cwd=root, capture_output=True, timeout=90)
        if observe is not None:
            raw, = [line.split(b" ", 1)[1] for line in proc.stderr.splitlines()
                    if line.startswith(b"session-activity ")]
            assert b"film.webm" not in raw and b"letter.txt" not in raw and str(root).encode() not in raw
            snapshot = json.loads(raw)
            assert not snapshot["gaps"] and not snapshot["truncated"]
            observe.extend(snapshot["events"])
        output = proc.stdout.decode()
        assert not proc.returncode and (errors or ("Unavailable" not in output and "No matching control" not in output and "Expired or invalid control" not in output)), (
            output[-5500:], proc.stderr.decode()[-800:])
        return output

    def traffic():
        orders = home.home.rglob("market/orders/*/*.json")
        return sum(event["Dispatched"]["body"]["block"]["bytes"] for p in orders
                   if "Dispatched" in (event := json.loads(p.read_bytes())))

    with operator as ready, agent(home):
        supplier = json.loads(ready)["supplier"]
        people = {}
        for name in ("mira", "jo", "lee"):
            home.tn("persona", "create", name)
            people[name] = home.tn("network", "enroll", name, "--network", "home")["subject"]
            run(home, name, "yes\n", "--setup")
        # Offline use needs a locally authorized key record for this release.
        missing = run(home, "lee", "", "--offline", release="viewer", errors=True)
        assert "no offline key authorization" in missing, missing
        print("Private libraries ready, missing offline authorization denied", flush=True)
        path = root / "letter.txt"
        path.write_text("Meet at the orchard")
        output = run(home, "mira", f"library\nimport\n{path}\n\n\n\nyes\nno\nlibrary\n", errors=True)
        assert "declined" in output and "Draft" in output and "Files / Private IDS    0 entries" in output.split("Draft")[-1], output
        print("Declined IDS save left a local draft", flush=True)
        link = root / "read.link"
        publication = f"share\nOrchard\nA letter\nfruit\n{people['jo']}\n\nyes\nyes\n"
        output = run(home, "mira", f"local\nsave\nyes\n{publication}link\nfollowing\n{link}\nyes\n")
        assert "Private link saved" in output, output
        for sidebar in ("Sidebar", "Shortcuts"):
            with (graphical or Window)(home, "mira", "Files", "--supplier", supplier, "--home", sidebar) as files:
                files.button("Open library")
                assert files.view["kind"] == "file" and files.view["question"]["review"]
                files.send("answer", answer="accept")
                files.button("Private IDS")
                files.contains("letter.txt")
                files.send("activate", id=100)
                files.save_theme()
                files.button("Details")
                assert files.view["kind"] == "file" and not files.view["question"]["review"]
                files.contains("letter.txt")
                files.send("answer", answer="continue")
                files.button("Open with")
                assert files.view["kind"] == "list", files.view
                files.send("back")
                assert files.view["title"] == "Files", files.view
                files.contains("Cancelled")
                files.button("Refresh")
                files.contains("letter.txt")
        # Verify that both optional edits require a real decision. Neither
        # a translated word nor a replay can silently select the old readers.
        with (graphical or Window)(home, "mira", "Files", "--supplier", supplier) as files:
            files.button("Open library")
            files.send("answer", answer="accept")
            files.button("Shared by me")
            files.button("Edit share")
            for _ in range(3):
                files.send("answer", answer={"text": ""})
            stale = files.view["ticket"]
            files.send("answer", answer="decline")
            assert files.view["question"]["review"]
            files.send("answer", answer="accept", ticket=stale)
            files.contains("cancelled")
            files.send("answer", answer="continue")
        with Window(home, "mira", "Files", "--supplier", supplier) as files:
            files.button("Open library")
            files.send("answer", answer={"text": "sí"})
            files.contains("invalid file input")
            files.send("answer", answer="continue")
        print("Window protocol: Files selection, details and cancelled handoff under both Homes", flush=True)
        if graphical:
            return
        exact = root / "exact.link"
        run(home, "mira", f"link\nexact\n{exact}\nyes\n")
        assert exact.stat().st_mode & 0o777 == 0o600
        before = traffic()
        unsupported = run(home, "mira", "play\n", release="viewer", errors=True)
        assert "unsupported format" in unsupported and "Read private letter.txt" not in unsupported
        assert traffic() == before
        open_link = f"received\nopen\n{link}\nyes\n"
        assert "Unavailable" in run(home, "lee", open_link, errors=True)
        limited = run(home, "jo", open_link + "download\nyes\nyes\n", "--quota", "0", errors=True)
        assert "insufficient offline quota" in limited and "Download verified" not in limited, limited
        output = run(home, "jo", open_link + "download\nyes\nyes\nlocal\n")
        assert "Download verified" in output and "Saved r1" in output, output
        saved = run(home, "jo", "local\nsave\nyes\nyes\n")
        assert "Saved letter.txt" in saved and "letter.txt" in run(home, "jo", "", release="viewer")
        print("Named reader downloaded, outsider denied", flush=True)
        forward = root / "forward.link"
        output = run(home, "jo", "local\nshare\nJo's copy\n\n\nanyone\n\nyes\nyes\n"
                     f"link\nexact\n{forward}\nyes\n")
        assert "reuse 1 streams" in output, output
        guest = Installation(root / "guest", BIN)
        (guest.home / "networks").mkdir(parents=True)
        shutil.copy(home.home / "networks/home", guest.home / "networks/home")
        assert "Download verified" in run(guest, "visitor", "1\nyes\n", "--guest", forward)
        print("Jo shared a retained root with a visitor without a vault", flush=True)

        other = Installation(root / "other", BIN)
        other.password = home.password
        (other.home / "networks").mkdir(parents=True)
        other.home.chmod(0o700)
        for file in ("vault.json", "networks/home"):
            shutil.copy(home.home / file, other.home / file)
        with agent(other):
            output = run(other, "mira", "search\nfruit\nedit\nPlums\n\n\nno\nno\nyes\n")
            assert "Accepted share revision 2" in output, output
            assert "Plums" in run(home, "jo", open_link)
            assert "exact revision unavailable" in run(home, "jo", f"received\nopen\n{exact}\nyes\n", errors=True)
            output = run(other, "mira", "download\n1\nyes\nyes\nlocal\ncheck\nyes\nremove\nyes\nshares\n")
            assert "Download verified" in output and "Saved r2" in output
            assert "Plums   r2" in output.split("Files / Shared by me")[-1] and "0 saved" in output.split("Files / Shared by me")[-1]
            assert "Plums   r2" in run(home, "mira", "refresh\n")
            print("New installation edited the publication and removed only its own download", flush=True)
            film = root / "film"
            subprocess.run(["sh", ROOT / "tests/media/short.sh", film], check=True)
            folder = root / "folder"
            folder.mkdir()
            shutil.copy(film / "film.webm", folder / "film.webm")
            (folder / "escape").symlink_to(path)
            output = run(home, "lee", f"library\nfolder\n{folder}\n\n\nyes\nyes\n")
            assert "Saved film.webm" in output and "Skipped" in output, output
            # Both isolated viewers can choose the member via the share alone.
            film_link = root / "film.link"
            shared = run(home, "lee", f"library\nshare\nWebM\n\n\n{people['jo']}\n\nyes\nyes\nlink\nfollowing\n{film_link}\nyes\n")
            assert "Private link saved" in shared
            totals = [traffic()]
            observed = []
            for app in (home, home, other):
                events = []
                output = run(app, "lee", "play\nyes\nyes\nwait\n",
                             release="viewer", observe=events)
                start, = [e for e in events if e["operation"] == "Play" and e["detail"] == "Action"]
                assert start["guest"] == "Viewer"
                steps = [e for e in events if e["action"] == start["action"]]
                observed.append(sum(e["detail"]["Blocks"]["bytes"] for e in steps if "Blocks" in e["detail"]))
                storage = output.rsplit("Inspect · Storage", 1)[-1].replace("\n  ", "")
                assert f"{observed[-1]} verified block bytes" in storage, storage[-2000:]
                if len(observed) == 2:
                    assert re.search(r"[1-9]\d* cached blocks", storage), storage[-2000:]
                    assert any("CacheHits" in e["detail"] for e in steps)
                    assert not any("Archive" in e["recipient"] for e in steps)
                assert "Play verified film.webm r1 · 4 s" in output, output
                assert "Playing Verified recording" in output and "Playback complete" in output, output
                totals.append(traffic())
            changes = [b-a for a,b in zip(totals, totals[1:])]
            assert changes[0] == changes[2] > 0 and changes[1] == 0, changes
            assert observed == changes, (observed, changes)
            print("Cold, warm and independent player delivery bytes", changes, flush=True)
            assert "declined" in run(home, "lee", "play\nno\n", release="viewer", errors=True)
            assert traffic() == totals[-1]
            # The picker exits before Viewer opens. Neither the chooser nor
            # returning a reference authorizes a byte read.
            for route in (["enter", "activate 1", "yes", "activate 3", "activate 91"],
                          ["next", "next", "enter", "activate 100", "yes", "activate 2"],
                          ["next", "next", "enter", "activate 101", "enter", "activate 1",
                           "yes", "activate 90", "yes", "activate 2"]):
                events = [*route, "enter", "activate 1", "yes", "activate 15", "no", "quit", ""]
                proc = subprocess.run(desktop(home, supplier, "lee", "files", "--line"),
                                      env=home.env, input="\n".join(events), cwd=root,
                                      capture_output=True, timeout=90, check=True, text=True)
                assert "selected file " in proc.stdout and "only" in proc.stdout, proc.stdout[-3800:]
                assert "Read private film.webm r1" in proc.stdout and "declined" in proc.stdout, proc.stdout[-3800:]
                assert traffic() == totals[-1]
            print("Files, Resources and a closed picker delivered one exact reference", flush=True)
            watch = f"received\nopen\n{film_link}\nyes\nplay\nyes\nyes\nwait\n"
            assert "Playback complete" in run(home, "jo", watch, release="viewer")
            assert traffic() == totals[-1]
            output = run(home, "lee", "local\n", release="viewer")
            assert "No entries" in output.split("Viewer / Offline")[-1]
            # An import in Files stays invisible in Viewer until a private save.
            output = run(home, "lee", f"library\nimport\n{path}\n\n\n\nyes\nno\n", errors=True)
            assert "declined" in output
            assert "letter.txt" not in run(other, "lee", "", release="viewer")
            run(home, "lee", "library\nreplace\n2\nyes\n")
            assert "letter.txt   r2" in run(other, "lee", "", release="viewer")
        keyboard(home, supplier, root)
        run(home, "mira", "stop\nyes\n")
        assert "Unavailable" in run(home, "jo", open_link, errors=True)
        assert "Download verified" in run(guest, "visitor", "1\nyes\n", "--guest", forward)
        folder = root / "aliases"
        folder.mkdir()
        for filename in ("one.txt", "two.txt"):
            (folder / filename).write_text("same bytes")
        output = run(home, "mira", f"library\nfolder\n{folder}\n\n\nyes\nyes\n")
        assert "reuse earlier selection" in output and "Saved two.txt" in output, output
        output = run(home, "mira", f"new\n1 2 3\nCollection\nordered\nfruit\n{people['jo']}\n\nyes\nyes\ndetails\n")
        assert "3 files" in output and "Collection" in output
        batch = root / "batch.link"
        run(home, "mira", f"link\nfollowing\n{batch}\nyes\n")
        selected = run(home, "jo", f"received\nopen\n{batch}\nyes\nselect 2\ndownload\nyes\nyes\nlocal\n")
        assert "Download verified" in selected and "2 entries" in selected.split("Files / Local files")[-1]
        print("Ordered collection reused a duplicate stream", flush=True)
        expires = root / "expires.link"
        run(home, "jo", "library\nshare\nShort\n\n\nanyone\n25\nyes\nyes\n"
            f"search\nShort\nlink\nfollowing\n{expires}\nyes\n")
        issued = time.monotonic()
        # A content match survives restart. Same-length edits miss the match.
        twins = root / "twins"
        for name in ("left", "right"):
            (twins/name).mkdir(parents=True)
            shutil.copy(film/"film.webm", twins/name/"recording.webm")
        for name in ("first.pdf", "empty.pdf"):
            (twins/name).write_bytes(b"%PDF" if name == "first.pdf" else b"")
        output = run(home, "mira", f"library\nfolder\n{twins}\n\n\nyes\nyes\n")
        assert "Saved left/recording.webm" in output and "Saved right/recording.webm" in output, output
        for name in ("first.pdf", "empty.pdf"):
            (twins/name).rename(twins/("again-"+name))
        proposal = f"library\nfolder\n{twins}\n\n\nyes\nyes\n"
        output = run(home, "mira", proposal)
        assert "reuse empty.pdf" in output and "reuse first.pdf" in output, output
        (twins/"again-first.pdf").write_bytes(b"%PDG")
        output = run(home, "mira", proposal)
        assert "new private application/pdf stream" in output, output
        print("Nested names, empty stream and same-length edit passed", flush=True)
    # Four accepted library revisions precede this save. Allow the immutable
    # data record through, then refuse its private description.
    private = home.home / "app-host/private"
    before_reply = root / "pending"
    with home.operator(20, "--revision-limit", "5"), agent(home):
        edit = root / "cut.txt"
        edit.write_text("private edit")
        draft = f"library\nimport\n{edit}\n\n\n\nyes\nno\n"
        output = run(home, "lee", draft+"library\nreplace\n3\nyes\n", errors=True)
        assert "Pending cut.txt" in output and "collection full" in output, output
        assert "letter.txt   r2" in run(home, "lee", "", release="viewer")
        shutil.copytree(private, before_reply)
    with home.operator(40), agent(home), agent(other):
        retry = "retry\nyes\n"
        accepted = run(home, "lee", retry)
        assert "Saved cut.txt · r3" in accepted, accepted
        # Replay the same encrypted outbox as if the acceptance reply were lost.
        shutil.copytree(before_reply, private, dirs_exist_ok=True)
        replay = run(home, "lee", retry)
        evidence = accepted.split("Saved cut.txt · r3 · ")[-1].splitlines()[0]
        assert "Saved cut.txt · r3 · "+evidence in replay, replay
        assert "cut.txt   r3" in run(other, "lee", "", release="viewer")
        changed = run(other, "lee", f"library\nimport\n{path}\n\n\n\nyes\nno\nlibrary\nreplace\n1\nyes\n", errors=True)
        assert "Saved letter.txt · r4" in changed, changed
        shutil.copytree(before_reply, private, dirs_exist_ok=True)
        conflict = run(home, "lee", retry)
        assert "Conflict for cut.txt" in conflict and "letter.txt   r4" in conflict, conflict
        print("Uncommitted edit hidden, exact retry reconciled and competing revision preserved", flush=True)
        output = run(home, "mira", "edit\nWinter\n\n\nno\nno\nyes\n")
        assert "Accepted share revision 2" in output
        direct = root / "direct.txt"
        direct.write_text("Held only at the IDS")
        output = run(home, "mira", f"library\nimport\n{direct}\n\n\n\nyes\nyes\nsearch\ndirect.txt\ndetails\ncheck\nyes\n")
        assert "direct IDS" in output and "Available · verified" in output, output
        # Start with no local index and no cached blocks. Find the same revision
        # by title, tag and member while every Archive process is stopped.
        (other.home / "app-host").rename(other.home / "previous-host")
        output = run(other, "mira", "reindex\nsearch\nwinter\nsearch\nfruit\nsearch\none.txt\n")
        assert all("Winter   r2" in page for page in output.split("Files / Shared by me")[-3:]), output
        assert "Winter" not in run(other, "jo", "reindex\nsearch\nwinter\n")
        print("Archive offline during share edit, direct private save and clean index rebuild", flush=True)
    with home.operator(60, "--archive") as ready, agent(home):
        assert json.loads(ready)["supplier"] == supplier
        selection = "library\nsearch\ndirect.txt\nretain\nyes\n"
        assert "declined" in run(home, "mira", selection+"no\n", errors=True)
        output = run(home, "mira", selection + "yes\nsearch\ndirect.txt\n" + publication)
        assert "Retention confirmed" in output and "Accepted share revision 1" in output, output
        print("Approved independent retention before publication", flush=True)
        time.sleep(max(0, 27-(time.monotonic()-issued)))
        refused = run(guest, "visitor", "1\nyes\n", "--guest", expires, errors=True)
        assert "Unavailable" in refused and "Download verified" not in refused, refused
        print("Transferable link expired before first redemption", flush=True)
        # Reuse the same host controls in a real terminal. A new audience must
        # require a new key release even with the first link already on disk.
        rotate = root / "rotate.link"
        accepted = terminal(home, supplier, "mira", [
            ("library",), ("search", "direct.txt"), ("details",),
            ("share", "Key rotation", "", "pear", people["jo"], "", "yes", "yes"),
            ("search", "pear"), ("link", "following", rotate, "yes")])
        assert b"Private link saved" in accepted
        acquired = terminal(home, supplier, "jo", [
            ("received",), ("open", rotate, "yes"), ("download", "yes", "yes"),
            ("local",), ("search", "direct.txt"), ("check", "yes"), ("remove", "yes")])
        assert b"Download verified" in acquired and b"Local copy removed" in acquired
        fresh = root / "new-reader.link"
        changed = terminal(home, supplier, "mira", [
            ("reindex",), ("search", "pear"),
            ("edit", "New reader", "", "", "no", "yes", people["lee"], "", "yes", "yes"),
            ("search", "pear"), ("link", "exact", fresh, "yes")])
        assert b"Accepted share revision 2" in changed
        assert "Unavailable" in run(home, "jo", f"received\nopen\n{rotate}\nyes\n", errors=True)
        assert "New reader" in run(home, "lee", f"received\nopen\n{fresh}\nyes\n")
        terminal(home, supplier, "mira", [("search", "pear"), ("stop", "yes")])
        assert "Unavailable" in run(home, "lee", f"received\nopen\n{fresh}\nyes\n", errors=True)
        print("Terminal publication, single download, key rotation and stop passed", flush=True)
    key = guest.home / "app-host/installation"
    key.rename(root / "saved-key")
    try:
        lost = run(guest, "visitor", "1\n", "--guest", forward, "--offline", errors=True)
        assert "missing installation key" in lost and "Available · verified" not in lost, lost
    finally:
        (root / "saved-key").rename(key)
    saved = run(guest, "visitor", "1\n", "--guest", forward, "--offline")
    assert "Saved r1" in saved and "Available · verified" in saved, saved
    with agent(home):
        assert "Winter   offline r2" in run(home, "mira", "shares\nsearch\nwinter\n", "--offline")
        output = run(home, "jo", "details\ncheck\nyes\n", "--offline")
        assert "Saved r1" in output
        print("Withdrawal blocked following link and preserved existing downloads", flush=True)


LABEL = dict(library="Private IDS", shares="Shared by me", local="Local files",
             received="Received", check="Verify", stop="Stop sharing", open="Open link",
             link="Save link", reindex="Rebuild index", edit="Edit share", remove="Remove local copy")


class Keyboard:
    def __init__(self, app, supplier, persona):
        self.master, slave = pty.openpty()
        termios.tcsetwinsize(slave, (52, 180))
        command = desktop(app, supplier, persona, "files", "--tui")
        self.child = subprocess.Popen(command, env=dict(app.env, NO_COLOR="1"), cwd=app.root,
                                      stdin=slave, stdout=slave, stderr=slave)
        os.close(slave)
        self.buffer = b""

    def until(self, marker):
        end = time.monotonic() + 40
        while marker not in self.buffer:
            wait = end - time.monotonic()
            assert wait > 0 and select.select([self.master], [], [], wait)[0], (marker, self.buffer[-800:])
            self.buffer += os.read(self.master, 16384)
        data, _, self.buffer = self.buffer.partition(marker)
        return data

    def frame(self, key=b""):
        if key:
            os.write(self.master, key)
        raw = self.until(b"\x1b[52;1H") + self.until(b"\x1b[K\x1b[0m")
        self.screen = re.sub(rb"\x1b\[[?;0-9]*[A-Za-z]", b"", raw)
        return self.screen

    def select(self, action):
        marker = b"> [ " + LABEL.get(action, action.title()).encode()
        for _ in range(40):
            if re.search(re.escape(marker) + rb"(?![A-Za-z])", self.screen):
                os.write(self.master, b"\r")
                return
            self.frame(b"\t")
        raise AssertionError((action, self.screen[:2400]))

    def start(self):
        self.frame()
        assert b"Open library" in self.frame(b"\r")
        os.write(self.master, b"\r")
        self.until(b"[yes/no]")
        return self.frame(b"yes\n")

    def answer(self, *args):
        for arg in args:
            self.until(b" > ")
            os.write(self.master, os.fsencode(str(arg)) + b"\n")

    def review(self):
        receipt = self.until(b"Press Enter to return to the desktop > ")
        return receipt + self.frame(b"\n")

    def close(self):
        self.child.kill()
        self.child.wait()
        os.close(self.master)


def keyboard(home, supplier, root):
    link = root / "denied.link"
    t = Keyboard(home, supplier, "mira")
    try:
        assert b"Plums" in t.start()
        t.select("library")
        assert b"Private IDS" in t.frame()
        t.select("shares")
        t.frame()
        t.select("link")
        t.answer("following", link)
        t.until(b"[yes/no]")
        children = Path(f"/proc/{t.child.pid}/task/{t.child.pid}/children").read_text().split()
        assert len(children) == 2, children
        os.kill(int(children[-1]), signal.SIGKILL)
        time.sleep(0.05)
        os.write(t.master, b"yes\n")
        t.review()
        assert not link.exists()
        assert b"Host settings" in t.frame(b"\x1b[21~")
        os.write(t.master, b"\x04")
        assert t.child.wait(timeout=10) == 0 and not link.exists()
        print("Keyboard selection and worker loss during key release passed", flush=True)
    finally:
        t.close()


def terminal(app, supplier, persona, actions):
    t = Keyboard(app, supplier, persona)
    try:
        log = t.start()
        for action, *args in actions:
            try:
                t.select(action)
                t.answer(*args)
                page = (t.frame() if action in ("library", "search", "reindex", "received", "local")
                        else t.review())
                assert b"Unavailable" not in page, page[:1500]
                log += page
            except AssertionError as error:
                raise AssertionError(f"{persona} could not complete {action}") from error
        os.write(t.master, b"\x04")
        assert t.child.wait(timeout=10) == 0
        return log
    finally:
        t.close()


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
