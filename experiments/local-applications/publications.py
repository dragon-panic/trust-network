"""Publish, recover and replace a reader through a real agent and local services."""
import os
from pathlib import Path
from hashlib import sha256
import json
import re
import shutil
import subprocess
import tempfile

from desktop_lab import BIN, HERE, ROOT, Installation, install, require_offline, serve


def build():
    install.cargo(BIN.parent, install.LINUX / "worker", "--bin", "tn-worker")
    shutil.copy(BIN.parent / "release/tn-worker", BIN / "tn-worker")
    install.seed_inventory(BIN)
    install.cargo(BIN.parent, ROOT, "-p", "tn-app", "--features", "desktop,test-interrupt",
                  pins={"TN_WORKER_SHA256": install.sha256(BIN / "tn-worker")}, release=False)


def key(output, label):
    text = "".join(line.partition("|")[2].strip() for line in output.splitlines())
    match = re.search(label + r" ([0-9a-f]{64})", text)
    assert match, output[-2500:]
    return match[1]


def trial(root, archive):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    services = ["tn", "start", "--records"]
    if archive:
        services.append("--archive")
    with serve(app, services, b"yes\n"*320, ["stop"]) as ready:
        directory = json.loads(ready)["directory"]
        with serve(app, ["tn-agent", "serve"], app.password + b"yes\n"*180, ["agent", "lock"]):
            for name in ("mira", "lee"):
                app.tn("persona", "create", name)
                app.tn("network", "enroll", name, "--network", "home")
            app.tn("persona", "use", "mira", "--network", "home")
            app.tn("collection", "create", "tn-publications", "--schema", "tn/publication/1")
            app.tn("collection", "create", "notes", "--schema", "personal/note/1")
            app.tn("collections")
            home = app.tn("publication", "home")
            lee = ["--context", "lee@home"]
            reading = app.tn(*lee, "private", "create", "reading")["collection"]
        print("Two personas, publication collection and private reading collection ready", flush=True)

        def desktop(name, *events, interrupt=None, profile="work", flags=(), person=None):
            person = person or ("mira" if name == "Publisher" else "lee")
            env = dict(app.env)
            if interrupt:
                env[f"TN_INTERRUPT_{interrupt}"] = "1"
            if "--offline" not in flags:
                binding = app.tn("app", "show", "tn-app")
                assert not binding["manager"]
                if person not in binding["personas"]:
                    app.tn("app", "bind", "tn-app", person)
                if binding["active"] != person:
                    app.tn("app", "use", "tn-app", person)
            cmd = ["tn-app", "--network", "home", "--packages", HERE.parents[1] / "applications/guest-kit/fixtures", "--profile", root / profile,
                   "--shortcut", name, "--line", *flags]
            result = subprocess.run(cmd, env=env, cwd=root, capture_output=True, text=True,
                                    timeout=100, input="\n".join(["enter", *events, "quit", ""]))
            out = result.stdout
            assert result.returncode == (86 if interrupt else 0), (result.stderr, out[-3000:])
            assert not any(s in out for s in ["Simulation", "Worker lost", "No matching control",
                                              "Expired or invalid control"]), out[-3000:]
            return out

        agent = ["tn-agent", "serve", "--desktop", "--publications", "--reading-collection", reading]
        with serve(app, agent, app.password + b"yes\n"*520, ["agent", "lock"]):
            compose = ["change 103 Orchard gates", "change 105 spring", "change 108 essay",
                       "activate 1", "enter", "change 7 Pick our first plums",
                       "activate 9", "yes", "activate 10", "yes", "activate 5", "yes"]
            out = desktop("Publisher", *compose, "activate 6", "no")
            assert "Pick our first plums" in out.split("Reference returned")[-1] and "Denied" in out, out[-3600:]
            assert not app.tn("ls", "tn-publications")["records"]
            note, = app.tn("ls", "notes")["records"]
            target = app.tn("address", "notes/" + note["key"], "--pin")
            # Restart discards the invocation token. Select the address explicitly.
            desktop("Publisher", "activate 200", "change 109 " + target, "activate 3",
                    "activate 6", "yes", interrupt="EDITION")
            edition = app.tn("publication", "open", home)
            exact = edition["exact"]
            assert edition["document"]["title"] == "Orchard gates"
            refs = edition["document"]["entries"][0]["references"]
            assert refs == [dict(name="essay", address=target)]
            out = desktop("Publisher", "activate 7", "yes", "activate 8", "yes", "no",
                          "activate 8", "yes", "yes", "change 112 " + exact, "activate 9", "yes", "no",
                          "activate 9", "yes", "yes")
            for marker in ["Signed edition reconciled", "Placement disclosed", "Public release sequence 1"]:
                assert marker in out, (marker, out[-3300:])
            assert app.tn(*lee, "publication", "public", home)["exact"] == exact
            print("Reconciled signed edition once. Separate placement and public release verified", flush=True)
            seed = ["change 112 " + home, "change 114 " + directory, "activate 11"]
            out = desktop("Publisher", *seed, "no", "activate 11", "yes")
            assert "Seeded" in out and "Denied" in out, out[-3200:]
            read = ["change 100 " + home, "change 104 " + reading, "change 102 240"]
            out = desktop("Reader", *read, "change 101 " + directory, "activate 2", "no", "activate 2", "yes",
                          "activate 6", "yes")
            assert "Public sequence 1" in out and "Denied" in out, out[-3200:]
            follow = key(out, "Private follow")
            out = desktop("Gazette", *read, "change 105 " + follow, "activate 9", "yes", "no")
            assert "Disclose " + home in out.replace("\n", "") and "Denied" in out, out[-3200:]
            out = desktop("Gazette", "activate 9", "yes", "yes",
                          "change 108 spring", "activate 10", "yes", "change 100 " + exact, "activate 3", "yes")
            assert 'New entries ["spring"]' in out and "Saved verified copy" in out, out[-3200:]
            state = key(out, "Reading state")
            out = desktop("Publisher", "change 112 " + home, "change 113 1", "activate 10", "yes")
            assert "Suspended at sequence 2" in out, out[-2800:]
            assert app.tn(*lee, "publication", "public", home)["withdrawn"]
            out = desktop("Reader", "change 105 " + follow, "activate 9", "yes", profile="reader-move")
            # This profile has no private collection selection. A key alone conveys no access.
            assert "Withdrawn sequence" not in out
            out = desktop("Reader", *read, "change 105 " + follow, "activate 9", "yes", "yes", profile="reader-move")
            assert "Withdrawn sequence 2" in out, out[-2800:]
            # Switch packages and drop all installation-local history. The
            # collection itself must reject the mirror's older, valid answer.
            out = desktop("Gazette", *read, "change 105 " + follow, "change 101 " + directory,
                          "activate 9", "yes", "yes", profile="stale")
            assert "Failed" in out and "Public sequence 1" not in out, out[-2800:]
            out = desktop("Gazette", "activate 2", "yes", profile="stale")
            assert "Failed" in out and "Public sequence 1" not in out, out[-2800:]
            print("Fresh reader refused the old mirror using the private withdrawal checkpoint", flush=True)
            out = desktop("Publisher", "change 112 " + exact, "change 113 2", "activate 9", "yes", "yes")
            assert "Public release sequence 3" in out, out[-2800:]
            out = desktop("Gazette", "activate 9", "yes", "yes", "change 107 " + state, "activate 11", "yes")
            assert "No new entries" in out and "Reading r1" in out, out[-2800:]
            assert not app.tn(*lee, "publication", "refresh", "reading", follow, "--public")["new_entries"]
            print("Two readers shared one private follow. Restoring a suspended edition produced no alert", flush=True)
            output = root / "copy.json"
            out = desktop("Reader", "change 100 " + exact, "activate 4", "yes", "activate 5", "yes",
                          flags=["--offline", "--export", output])
            assert "Historical copy" in out and json.loads(output.read_bytes()) == edition["document"], out[-2800:]
            print("Historical proof and independent plaintext extraction verified", flush=True)

            def destination(label):
                return (home.split("?")[0].rsplit("/", 1)[0] + "/" + sha256(label.encode()).hexdigest()
                        + "?schema=tn/publication/1")

            forms = [("single", 1), ("set", 2), ("ordered_list", 9)]
            for form, count in (forms if not archive else []):
                dest = destination(form)
                edits = ["change 100 " + dest, "change 102 " + form, "change 103 Regional " + form,
                         "change 109 " + exact, "change 110 follow"]
                if form == "single":
                    edits += ["change 115 The first orchard", "activate 12", "no", "activate 12", "yes", "change 111 yes"]
                for i in reversed(range(count)):
                    edits += [f"change 105 section-{i}", "activate 3"]
                out = desktop("Publisher", *edits, "activate 6", "yes", profile=form)
                assert "Signed edition accepted" in out, out[-3500:]
                assert ("IDS stream" in out) == (count > 8), out[-3200:]
                item = app.tn("publication", "open", dest)
                entries = item["document"]["entries"]
                expected = list(range(count))
                if form == "ordered_list":
                    expected.reverse()
                assert [e["id"] for e in entries] == [f"section-{i}" for i in expected], entries
                assert all(e["references"][0]["address"] == home for e in entries)
                if form == "single":
                    assert "review" in entries[0]["references"][0]
                direct = desktop("Reader", "change 100 " + dest, "activate 1", "yes", "activate 12", "yes",
                                 person="mira", profile="author")
                assert "Direct edition" in direct and "1 distinct targets" in direct, direct[-2900:]
            if not archive:
                print("Addressed singles, sets, ordered streams, exact reviews, following links and grouping verified", flush=True)
                return

            supplier = json.loads(ready)["supplier"]
            # One order per selection block, regardless of how many works it names.
            def inventory():
                return {p: p.stat().st_mtime_ns for p in app.home.rglob("market/blocks/*") if p.is_file()}

            def orders():
                return len(list(app.home.rglob("market/orders/*/*.json")))

            def streamed(name, *events, profile="program", **kwargs):
                return desktop(name, *events, flags=["--supplier", supplier], profile=profile, **kwargs)

            program = destination("concert")
            def arrange(revision, order):
                inputs = ["change 100 " + program, f"change 101 {revision}", "change 102 ordered_list",
                          "change 103 Concert", "change 109 " + exact]
                for i in order:
                    inputs.extend([f"change 105 song-{i}", "activate 3"])
                return inputs + ["activate 6", "yes", "yes"]

            streamed("Publisher", *arrange(0, range(9)), interrupt="EDITION")
            resource = "tn-publications/" + sha256(b"concert").hexdigest()
            first = app.tn("address", resource, "--pin")
            backing = inventory()
            propose = ["change 112 " + first, "activate 9", "yes"]
            out = streamed("Publisher", "activate 7", "yes", *propose, "no")
            assert "Signed edition reconciled" in out and "Denied" in out and inventory() == backing, out[-2800:]
            out = streamed("Publisher", *propose, "yes", "no")
            held = inventory()
            assert held.keys() > backing.keys() and "Storage confirmed" in out and "Denied" in out, out[-2800:]
            read = ["change 100 " + program, "activate 2", "yes"]
            out = streamed("Reader", *read)
            assert "Public sequence" not in out and not orders(), out[-2400:]
            streamed("Publisher", *propose, "yes", "yes", interrupt="RELEASE")
            out = streamed("Publisher", "activate 7", "no", "activate 7", "yes")
            assert "Denied" in out and "Public release reconciled at sequence 1" in out, out[-2800:]
            assert inventory() == held and not orders()
            out = desktop("Reader", *read, profile="no-supplier")
            assert "Failed" in out and not orders(), out[-2400:]
            out = streamed("Reader", *read, "change 104 " + reading, "activate 6", "yes")
            assert "Public sequence 1" in out and "song-0" in out and orders() == len(held) - len(backing), out[-2800:]
            follow = key(out, "Private follow")
            refresh = ["change 104 " + reading, "change 105 " + follow, "activate 9", "yes", "yes"]
            out = streamed("Gazette", *refresh)
            text = "".join(line.partition("|")[2].strip() for line in out.splitlines())
            assert "New entries []" in text and "song-0" in text, text[-1400:]
            before = orders()
            out = streamed("Reader", *refresh)
            assert "No new entries" in out and orders() == before, out[-2800:]
            out = streamed("Publisher", *arrange(1, reversed(range(9))), profile="reorder")
            assert "Signed edition accepted" in out, out[-2800:]
            second = app.tn("address", resource, "--pin")
            out = streamed("Publisher", "change 112 " + second, "change 113 1", "activate 9",
                           "yes", "yes", "yes", profile="reorder")
            assert "Public release sequence 2" in out and inventory().items() >= held.items(), out[-2800:]
            out = streamed("Reader", *refresh)
            text = "".join(line.partition("|")[2].strip() for line in out.splitlines())
            assert "New entries []" in text and text.index("song-8") < text.index("song-7") and orders() > before, text[-1400:]
            before = orders()
            out = streamed("Reader", "change 100 " + first, "activate 2", "yes")
            assert "Failed" in out and orders() == before, out[-2400:]
            streamed("Publisher", "change 112 " + program, "change 113 2", "activate 10", "yes",
                     interrupt="RELEASE")
            out = streamed("Publisher", "activate 7", "yes")
            assert "Suspension reconciled at sequence 3" in out, out[-2400:]
            out = streamed("Gazette", *refresh)
            assert "Withdrawn sequence 3" in out and orders() == before, out[-2400:]
            assert app.tn(*lee, "publication", "public", home)["exact"] == exact
            print("Public ordered stream verified, recovered and reordered. No alerts or target delivery on reorder", flush=True)


if __name__ == "__main__":
    require_offline()
    if "TN_APP_BIN" not in os.environ:
        build()
    for archive in (True, False):
        with tempfile.TemporaryDirectory() as tmp:
            trial(Path(tmp), archive)
