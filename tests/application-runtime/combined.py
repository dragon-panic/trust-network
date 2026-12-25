"""Two independent installations. Only a network attachment and a protected link cross."""
import argparse
from hashlib import sha256
from itertools import product
import json
import re
from pathlib import Path
import shutil
import subprocess
import tempfile
from uuid import UUID

from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline
from files import activate


def trial(root, film, nav, editor, seconds):
    author = Installation(root / "author", BIN)
    reader = Installation(root / "reader", BIN)
    for app, name in [(author, "home"), (reader, "independent")]:
        app.root.mkdir()
        app.tn("init", "--network", name, "--console-stdin", data=app.password * 2)
    shutil.copy(author.home / "networks/home", reader.home / "networks/home")
    people = {}

    def agent(app, desktop=False):
        flags = ["--desktop", "--files", "--publications"] if desktop else []
        return app.agent(400, *flags)

    def picture(name, color):
        path = root / name
        subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                        f"color=c={color}:s=64x64:r=1", "-frames:v", "1", "-threads", "1", path], check=True)
        return path

    def run(app, name, events, offline=False, denied=False, report=None):
        cmd = ["tn-app", "--network", "home", "--line", "--home", nav, "--shortcut", name,
               "--packages", PACKAGES]
        cmd.extend(["--offline"] if offline else ["--supplier", supplier])
        if report:
            cmd.extend(["--activity-report", app.root / report])
        result = subprocess.run(cmd, cwd=app.root, env=app.env, text=True, capture_output=True,
                                input="\n".join(["enter", *events, "quit", ""]), timeout=100)
        out = result.stdout
        errors = ["Simulation", "Worker lost", "No matching control", "Expired or invalid control"]
        if not denied:
            errors += ["Unavailable", "Failed", "declined"]
        for marker in errors:
            if marker in out:
                i = out.index(marker)
                raise AssertionError((name, marker, out[max(0, i-1900):i+550], result.stderr[-600:]))
        assert result.returncode == 0, (out[-2400:], result.stderr)
        return out

    def files(app, *steps, name="Files", setup=False, **opts):
        return run(app, name, list(map(activate, ["setup" if setup else "unlock", "yes", *steps])), **opts)

    with author.operator(200, "--archive", "--records") as ready:
        supplier = json.loads(ready)["supplier"]
        for app, person in [(author, "nightingale"), (reader, "jo")]:
            with agent(app):
                for who in ([person, "dragon"] if app is author else [person]):
                    app.tn("persona", "create", who)
                    people[who] = app.tn("network", "enroll", who, "--network", "home")["subject"]
                app.tn("persona", "use", person, "--network", "home")
                if app is author:
                    app.tn("collection", "create", "notes", "--schema", "personal/note/1")
                    app.tn("collection", "create", "tn-publications", "--schema", "tn/publication/1")
                    app.tn("collections")
                    home = app.tn("publication", "home")
                    dragon = ["--context", "dragon@home"]
                    schema = "personal/photo/1"
                    app.tn(*dragon, "collection", "create", "pictures", "--schema", schema)
                    app.tn(*dragon, "collections")
                    target = "pictures/" + sha256(b"portrait").hexdigest()
                    app.tn(*dragon, "put", target, picture("portrait.jpg", "green"), "--schema",
                           schema, "--expected", "0")
                    private = app.tn(*dragon, "address", target, "--pin")
        with agent(author, True), agent(reader, True):
            for app, person in [(author, "nightingale"), (reader, "jo")]:
                assert not app.tn("program", "--network", "home", "show", "tn-app")["manager"]
                app.tn("program", "--network", "home", "bind", "tn-app", person)
                app.tn("program", "--network", "home", "use", "tn-app", person)
                files(app, "yes", setup=True)
            print(nav, editor, "two private libraries ready", flush=True)
            accepted = {}
            for path in (film, picture("hall.jpg", "blue")):
                saved = files(author, "library", "import", str(path), "", "", "", "yes", "yes")
                receipt = re.search(r"Saved " + re.escape(path.name) + r" · r1 · ([0-9a-f]{64})", saved)
                assert receipt, saved[-2000:]
                accepted[path.name] = receipt[1]
                if path == film:
                    play = ("play", "yes", "yes", "wait")
                    for name in ("Viewer", "Wave"):
                        if name == "Wave":
                            refused = files(author, "play", "no", name=name, denied=True)
                            assert "declined" in refused and "Playing Verified" not in refused
                        out = files(author, *play, name=name)
                        assert f"Play verified trio.webm r1 · {seconds} s" in out, out[-2500:]
                        assert "Read private trio.webm r1" in out and "Playback complete" in out, out[-2500:]
            print("Viewer and Wave opened r1 under separate approvals", flush=True)

            select, field, save, finish = ([], 7, 9, 10) if editor == "Notes" else (["next"]*3, 41, 42, 43)
            text = "Friday at six"
            switch = ["host", *["next"]*4, "enter", *(["next"] if nav == "sidebar" else []), "enter", "back"]
            compose = ["activate 22", "change 103 Friday at the Village Hall", "change 105 trio", "change 108 invitation",
                       "activate 1", *select, "enter", f"change {field} {text}", *switch,
                       f"activate {save}", "yes", f"activate {finish}", "yes", "activate 5", "yes"]

            def pick(role, filename):
                return ["change 108 " + role, "activate 2", "enter", "activate 1", "yes",
                        "activate 10", filename, "activate 90", "yes"]

            out = run(author, "Publisher", [*compose, *pick("recording", "trio.webm"),
                      "change 108 photograph", "change 109 " + private, "activate 3",
                      "activate 6", "no", "activate 202", *pick("photograph", "hall.jpg"),
                      "activate 6", "no", "activate 6", "yes"])
            version = json.loads((PACKAGES / f"{editor.lower()}.json").read_bytes())["release"]
            for marker in ["Signed edition accepted", "Identity linkage", people["dragon"], f"{editor} {version}",
                           "Go to Publisher", "Denied", "Reference returned"]:
                assert marker in out.replace("\n", ""), (marker, out[-3300:])
            assert text in out.split("Reference returned", 1)[1]
            for line in out.splitlines():
                left, divider, _ = line.partition("|")
                if divider:
                    assert text not in left and "trio.webm" not in left and "hall.jpg" not in left, line
            edition = author.tn("publication", "open", home)
            assert edition["publisher"] == people["nightingale"]
            document = edition["document"]
            refs = {r["name"]: r["address"] for r in document["entries"][0]["references"]}
            assert set(refs) == {"recording", "photograph", "invitation"} and private not in refs.values()
            for role, filename in [("recording", film.name), ("photograph", "hall.jpg")]:
                assert refs[role].endswith("&rev=1&digest=" + accepted[filename])
            print("Published selections match accepted file revisions", accepted, flush=True)
            assert author.tn("get", refs["invitation"])["value"] == text
            out = run(author, "Publisher", ["activate 19", "activate 8", "yes", "yes", "change 112 " + edition["exact"],
                                            "activate 9", "yes", "yes"])
            assert "Server location is public." in out and "Public release sequence 1" in out, out[-2500:]
            verified = reader.tn("publication", "public", home)
            assert verified["exact"] == edition["exact"] and verified["document"] == document
            for ref in refs.values():
                denied = subprocess.run(["tn", "get", ref], cwd=reader.root, env=reader.env, capture_output=True)
                assert denied.returncode and not denied.stdout, denied.stdout[:200]
            for name in ["Reader", "Gazette"]:
                out = run(reader, name, ["change 100 " + home, "activate 2", "yes", "activate 12", "yes"])
                assert "3 distinct targets" in out and "Playing" not in out, out[-2400:]
            print("Public signature verified", edition["exact"],
                  "private references denied", flush=True)
            link = root / "jo.link"
            out = files(author, "library", "search", "trio.webm", "share", "Trio", "", "",
                        people["jo"], "", "yes", "yes", "link", "following", str(link), "yes",
                        report="grant")
            assert "Private link saved" in out and link.stat().st_mode & 0o777 == 0o600
            received = ("received", "open", str(link), "yes")
            copied = files(reader, *received, "download", "yes", "yes", name="Viewer", report="copy")
            assert f"Download verified · {film.stat().st_size} bytes" in copied, copied[-2500:]
            decision = re.search(r"Accepted share revision 1 · ([0-9a-f]{64})", out)
            assert decision and decision[1] not in str(document)
            print("Private share r1", decision[1], "verified offline bytes", film.stat().st_size, flush=True)
            for withdrawn in [False, True]:
                if withdrawn:
                    files(author, "shares", "stop", "yes", report="withdrawal")
                    assert "Unavailable" in files(reader, *received, name="Viewer", denied=True)
                    assert reader.tn("publication", "public", home)["exact"] == edition["exact"]
                out = files(reader, *play, name="Viewer", offline=True,
                            report="playback" if withdrawn else None)
                assert "Open offline trio.webm r1" in out and "Playback complete" in out, out[-2500:]
            out = run(author, "Publisher", ["change 112 " + home, "change 113 1", "activate 10", "yes", "yes"])
            assert "Suspended at sequence 2" in out and reader.tn("publication", "public", home)["withdrawn"]
            print(nav, editor, "share withdrawn, offline copy playable, announcement suspended separately", flush=True)

    # Both agents and the operator have stopped. Review only the selected sessions
    # from this installation, keeping the publisher's own earlier previews out.
    def review(app, subject, *reports):
        for report in reports:
            assert (app.root / report).stat().st_mode & 0o777 == 0o600
        identity = list(UUID(subject).bytes)
        network, = {str(UUID(bytes=bytes(event["network"]))) for report in reports
                    for event in json.loads((app.root / report).read_bytes())["events"]
                    if event["subject"] == identity}
        args = ["review", network, subject, *reports, "--trace"]
        cli = json.loads(app.run(*args))
        desktop = json.loads(subprocess.check_output(["tn-app", *args], cwd=app.root,
                                                     env=app.env, timeout=10))
        assert cli == desktop and cli["events"]
        assert not cli["coverage"]["gaps"] and not cli["coverage"]["truncated"]
        assert all(event["subject"] == identity for event in cli["events"])
        assert str(link) not in json.dumps(cli)
        return cli["events"]

    def confirmed(events, operation):
        return [e for e in events if e["operation"] == operation and
                e["detail"] == {"Outcome": "Acknowledged"}]

    published = review(author, people["nightingale"], "grant", "withdrawal")
    assert len(confirmed(published, "Grant")) == len(confirmed(published, "Revoke")) == 1
    assert not any(e["operation"] in ("Play", "ReceiveBlocks") for e in published)
    received = review(reader, people["jo"], "copy", "playback")
    assert not any(e["operation"] in ("Grant", "Revoke") for e in received)
    assert sum(e["detail"]["Blocks"]["bytes"] for e in received
               if e["operation"] == "ReceiveBlocks" and "Blocks" in e["detail"]) > 0
    played, = confirmed(received, "Play")
    assert played["guest"] == "Viewer"
    assert not any("Sent" in e["detail"] and e["session"] == played["session"]
                   and e["recipient"] != "Agent" for e in received)
    print("Publisher observed grant and withdrawal. Only Jo observed delivery and offline playback.", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--matrix", action="store_true", help="repeat the full service story for all four pairs")
    args = parser.parse_args()
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        seconds = 4 if args.matrix else 1
        subprocess.run(["python3", "-B", ROOT / "tests/media/webm.py", "--fixture",
                        root / "film", "320x180", "25", "1", str(seconds), "1100k", "96k"], check=True)
        film = root / "trio.webm"
        shutil.copy(root / "film/film.webm", film)
        pairs = product(("sidebar", "shortcuts"), ("Notes", "Quill")) if args.matrix else [("sidebar", "Notes")]
        for nav, editor in pairs:
            case = root / (nav + editor)
            case.mkdir()
            trial(case, film, nav, editor, seconds)
