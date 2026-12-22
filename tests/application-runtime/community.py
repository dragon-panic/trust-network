"""A changing audience with separate authority, publisher, member and late reader."""
from contextlib import contextmanager, ExitStack
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import time

from playlist import ROOT, activate, install, require_offline, serve


@contextmanager
def service(owner, root, authority):
    command = ["tn-node", "--home", root / "desk", "community",
               "--network", owner.home / "networks/home", "--authority", authority]
    with subprocess.Popen(command, cwd=owner.root, env=owner.env, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True) as process:
        try:
            ready = json.loads(process.stdout.readline())
            assert ready["profile"] == "community/1"
            yield ready["guid"]
            process.stdin.close()
            assert process.wait(timeout=15) == 0
        finally:
            if process.poll() is None:
                process.kill()
                process.wait()


def trial(root):
    chair, author, jo, lee = [install(root, name, ("sidebar", "files", "viewer", "reader", "publisher"))
                             for name in ("chair", "author", "jo", "lee")]
    for app in (author, jo, lee):
        shutil.copy(chair.home / "networks/home", app.home / "networks/home")

    def desktop(app, name, *commands, offline=False):
        args = ["tn-app", "--network", "home", "--shortcut", name, "--line"]
        args.extend(["--offline"] if offline else ["--supplier", supplier])
        if name == "Reader":
            args.extend(["--community", desk])
        result = subprocess.run(args, env=app.env, cwd=app.root, text=True, timeout=45,
                                input="\n".join(["enter", *commands, "quit", ""]), capture_output=True)
        out = result.stdout
        assert not result.returncode and not any(s in out for s in
            ("Worker lost", "No matching control", "Simulation", "Expired or invalid")), (result.stderr, out[-2000:])
        return out

    def files(app, *commands, offline=False):
        return desktop(app, "Files", *map(activate, ("unlock", "yes", *commands)), offline=offline)

    def orders():
        return len(list(chair.home.rglob("market/orders/*/*.json")))

    def set_seat(app, prior, *roles):
        args = ["community", "set", desk, people[app], "--expected", str(prior), *roles]
        if roles:
            args.extend(["--through", str(expiry)])
        result = chair.tn(*args)
        assert result == {"revision": prior + 1, "recovered": False}
        assert chair.tn(*args) == {"revision": prior + 1, "recovered": True}

    def issue(title, earlier):
        out = files(author, "library", "share", title, "", "", "community", desk, "yes", earlier, "",
                    "yes", "yes", "link", "yes")
        assert "Community issue confirmed" in out and "Private link saved" not in out, out[-2300:]
        return re.search(r"Exact program (ids://\S+)", out)[1]

    def open_program(app, address, *extra):
        return desktop(app, "Reader", "change 100 " + address, "activate 1", "yes", *extra)

    def denied(app, address, title):
        before = orders()
        out = open_program(app, address)
        assert "Failed" in out and title not in out and "film.webm" not in out, out[-1600:]
        assert orders() == before

    with ExitStack() as services:
        ready = services.enter_context(serve(chair, ["tn", "start", "--archive", "--records"],
                                             b"yes\n"*600, ["stop"]))
        supplier = json.loads(ready)["supplier"]
        people = {}
        for name, app in [("chair", chair), ("nightingale", author), ("jo", jo), ("lee", lee)]:
            args = ["tn-agent", "serve"]
            if app is not chair:
                args += ["--desktop", "--files", "--publications"]
            services.enter_context(serve(app, args, app.password + b"yes\n"*600, ["agent", "lock"]))
            app.tn("persona", "create", name)
            people[app] = app.tn("network", "enroll", name, "--network", "home")["subject"]
            app.tn("persona", "use", name, "--network", "home")
            if app is chair:
                continue
            app.tn("app", "bind", "tn-app", name)
            app.tn("app", "use", "tn-app", name)
            desktop(app, "Files", "activate 2", "yes", "yes")
        author.tn("collection", "create", "tn-publications", "--schema", "tn/publication/1")
        home = author.tn("publication", "home")
        expiry = int(time.time()) + 3600
        film = root / "clip"
        subprocess.run(["python3", "-B", ROOT / "tests/media/webm.py", "--fixture",
                        film, "320x180", "25", "1", "1", "1100k", "96k"], check=True)
        note = root / "request.txt"
        note.write_text("Can someone publish my request?")
        for app, source in ((author, film / "film.webm"), (jo, note)):
            out = files(app, "library", "import", str(source), "", "", "", "yes", "yes")
            assert f"Saved {source.name}" in out, out[-2000:]
        with service(chair, root, people[chair]) as desk:
            for actor in people.values():
                chair.tn("network", "permit", "home", actor, desk)
            set_seat(author, 0, "--editor")
            set_seat(jo, 0, "--reader")
            assert jo.tn("community", "status", desk)["seat"]["reader"]
            out = files(jo, "library", "share", "Unauthorized", "", "", "community", desk, "yes")
            assert "club editor required" in out and "Accepted share" not in out, out[-1400:]
            print("Reader and editor seats checked separately", flush=True)
            ticket = str(root / "fixed")
            out = files(author, "library", "share", "Friends", "", "", people[jo], "", "yes", "yes",
                        "link", "exact", ticket, "yes")
            assert "Private link saved" in out, out[-1500:]
            old = issue("Private rehearsal", "no")
            current = issue("Club recording", "yes")
            out = desktop(author, "Publisher", "activate 8", "yes", "yes", "change 103 Public program",
                          "change 105 concert", "change 108 film", "change 109 " + current, "activate 3",
                          "activate 6", "yes")
            assert "Signed edition accepted" in out, out[-1800:]
            edition = author.tn("publication", "open", home)
            public = json.dumps(edition["document"])
            assert all(secret not in public for secret in ("film.webm", "Club recording", "Private rehearsal",
                                                             people[jo], people[lee], desk))
            out = desktop(author, "Publisher", "change 112 " + edition["exact"], "activate 9", "yes", "yes")
            assert "Public release sequence 1" in out, out[-1700:]
            listing = ["change 100 " + home, "activate 2", "yes", "activate 1001", "yes"]
            before = orders()
            out = desktop(lee, "Reader", *listing)
            assert "Public program" in out and "Failed" in out and "Club recording" not in out, out[-2000:]
            assert "Private rehearsal" in open_program(jo, old, "yes")
            set_seat(lee, 0, "--reader")
            denied(lee, old, "Private rehearsal")
            out = desktop(lee, "Reader", *listing, "no")
            assert "new readers can open earlier issues" in out and "Club recording" not in out
            assert orders() == before
            out = desktop(lee, "Reader", *listing, "yes", "activate 1002", "yes", "wait")
            assert "Club program Club recording" in out and "Playback complete" in out, out[-2200:]
            print("Public listing, hidden titles and both back issue decisions passed", flush=True)
            received = ["received", "open", "community", desk, old, "yes", "yes"]
            out = desktop(jo, "Viewer", *map(activate, ("unlock", "yes", *received, "download", "yes", "yes")))
            assert "Download verified" in out, out[-1900:]
            set_seat(jo, 1)
            denied(jo, old, "Private rehearsal")
            denied(jo, current, "Club recording")
            fixed = ("received", "open", ticket, "yes")
            assert "film.webm" in files(jo, *fixed)
            assert "film.webm" not in files(lee, *fixed)
            print("Roster changes left the named audience intact", flush=True)
            letter = root / "encore.md"
            letter.write_text("# Sunday encore")
            out = files(author, "library", "import", str(letter), "", "", "", "yes", "yes")
            assert "Saved encore.md" in out, out[-1400:]
            selected = ("search", "Private rehearsal")
            out = files(author, *selected, "edit", "Next program", "", "", "yes", "2", "community",
                        desk, "yes", "no", "", "yes", "yes", "link", "no")
            assert "Accepted share revision 2" in out and "Community issue confirmed" not in out, out[-2000:]
            set_seat(author, 1)
            release = ("search", "Next program", "link", "yes")
            out = files(author, *release)
            assert "Community issue confirmed" not in out and "Unavailable" in out, out[-2000:]
            set_seat(author, 2, "--editor")
            out = files(author, *release)
            assert "Community issue confirmed" in out, out[-2000:]
            future = re.search(r"Exact program (ids://\S+)", out)[1]
            following = re.search(r"Following program (ids://\S+)", out)[1]
            assert len({old, current, future}) == 3
            denied(jo, future, "Next program")
            denied(jo, following, "Next program")
            denied(lee, old, "Next program")
            out = open_program(lee, following, "yes")
            assert "Next program" in out and "encore.md" in out, out[-2300:]
            print("Only an active editor released the next revision. Old and following links differ", flush=True)
        print("Desk offline. Test fresh refusal and offline playback", flush=True)
        denied(lee, current, "Club recording")
        before = orders()
        out = desktop(jo, "Viewer", *map(activate, ("unlock", "yes", "play", "yes", "yes", "wait")), offline=True)
        assert "Playback complete" in out and orders() == before, out[-1800:]
        with service(chair, root, people[chair]) as restarted:
            assert restarted == desk
            denied(jo, old, "Private rehearsal")
            set_seat(jo, 2, "--reader")
            denied(jo, future, "Next program")
            out = files(author, "search", "Next program", "link", "yes")
            assert "Community issue confirmed" in out, out[-1600:]
            denied(jo, future, "Next program")
            assert "Club recording" in open_program(jo, current, "yes")
            print("Desk recovered grants. Readmission did not restore earlier eligibility", flush=True)
            ids = re.search(r"IDS ([a-f0-9-]+) assignment", out)[1]
            chair.tn("network", "permit", "home", desk, ids, "--deny")
            before = orders()
            out = open_program(lee, future, "yes")
            assert "Failed" in out and "encore.md" not in out and orders() == before, out[-1900:]
            chair.tn("network", "permit", "home", desk, ids)
            assert "encore.md" in open_program(lee, future, "yes")
            out = files(author, "search", "Next program", "stop", "yes")
            assert "Accepted share revision 3" in out, out[-1700:]
            out = open_program(lee, future, "yes")
            assert "Failed" in out and "encore.md" not in out and orders() == before, out[-1900:]
            print("Both IDS refusal and withdrawal prevented a fresh key release", flush=True)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
