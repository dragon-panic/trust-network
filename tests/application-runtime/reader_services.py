"""Publish, recover and replace a reader through a real agent and local services."""
from pathlib import Path
from hashlib import sha256
from unittest.mock import patch
import base64
import json
import os
import re
import subprocess
import sys
import tempfile

from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline
from media.host import until

sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
from terminal import Terminal


REVIEW = ["host", "next", "next", "enter", *(["next"] * 8), "enter"]


def action(events, name, guest, follow=None):
    start, = [e for e in events if e["detail"] == "Action" and e["operation"] == name]
    group = [e for e in events if e["action"] == start["sequence"]]
    assert all(e["source"] == "Desktop" and e["guest"] == guest and e["network"] and e["subject"]
               for e in group)
    if follow:
        assert follow not in json.dumps(events) and str(list(bytes.fromhex(follow))) not in json.dumps(events)
    return group


def sent(events, operation):
    return [e for e in events if e["operation"] == operation and "Sent" in e["detail"]]


def key(output, label):
    text = "".join(line.partition("|")[2].strip() for line in output.splitlines())
    match = re.search(label + r" ([0-9a-f]{64})", text)
    assert match, output[-2500:]
    return match[1]


def transfer_link(app, desktop, home):
    # These separate launches also select Mira for Publisher and Lee for Reader.
    def terminal(name):
        return Terminal(BIN / "tn-app", "--network", "home", "--packages", PACKAGES,
                        "--profile", app.root / "keyboard", "--shortcut", name)

    # Home already contains a publication with an ordinary note. Open an
    # independent named feed and keep the original publication intact.
    saved = app.tn("publication", "open", home)["exact"]
    feed = home.replace(sha256(b"home").hexdigest(), sha256(b"tn/feed/1:Plum").hexdigest())
    assert feed != home
    setup = desktop("Publisher", "change 118 Plum", "activate 26", "yes", "yes", profile="keyboard")
    assert "Set up Plum for public posts?" in setup and "Post publicly to Plum" in setup, setup[-2400:]
    assert setup.count("Make your publications discoverable?") == 1
    assert not app.tn("ls", "tn-works")["records"]
    refused = desktop("Publisher", "activate 21", "no", "copy 24", profile="keyboard")
    assert "Copied " not in refused and feed not in refused
    shown = desktop("Publisher", "activate 21", "yes", "copy 24", profile="keyboard")
    assert [s for s in shown.splitlines() if s.startswith("Copied ")] == ["Copied " + feed]

    local = desktop("Publisher", "activate 21", "yes", "copy 24", "nav", "next", "enter",
                    "paste-address", "paste-address", profile="keyboard", flags=["--shortcut", "Reader"])
    frames = local.split("Copied " + feed + "\n")[-1]
    assert "Host approval" not in frames and "Copy an address and select an empty field" in frames
    values = "".join(row.partition("|")[2].strip() for row in frames.splitlines())
    assert "Address: " + feed in values and feed + feed not in values

    # The second named choice has the same visual index as the public
    # action on the next page. Enter must move focus to the draft.
    pear = desktop("Publisher", "activate 27", "change 118 Pear", "activate 26", "yes",
                   "change 116 Keep these pears private", "activate 27", profile="keyboard")
    assert "Set up Pear for public posts?" in pear and "Make your publications discoverable?" not in pear
    with patch.dict(os.environ, app.env, clear=True), terminal("Publisher") as t:
        t.frame(None, "> Publisher")
        t.frame(b"\r", "> [ Personal feed ]")
        t.frame(b"\t", "> [ Plum ]")
        t.frame(b"\t", "> [ Pear ]")
        t.frame(b"\r", "> Post:", "| Keep these pears private_", "Post publicly to Pear")
        t.exit(b"\x04")
    switched = desktop("Publisher", "activate 27", "activate 30", profile="keyboard")
    last = switched.rsplit("Frame ", 1)[-1]
    assert "Post publicly to Plum" in last and "Keep these pears private" not in last
    assert "Host approval" not in switched and not app.tn("ls", "tn-works")["records"]

    with patch.dict(os.environ, app.env, clear=True), terminal("Publisher") as t:
        t.frame(None, "> Publisher")
        t.resize(32, 64)
        t.frame(None, "> Publisher")
        t.frame(b"\r", "> Post:", "Anyone can read and keep these posts.", "Post publicly to Plum")
        t.frame("É".encode(), "| É_")
        t.frame(b"\x14", "Compact", "| É_")
        t.frame(b"\x12", "| É_")
        t.frame(b"\r", "| É ", "| _")
        t.frame("\x1b[200~Mañana\r\n🌹\x1b[201~".encode(), "| É ", "| Mañana ", "| 🌹_")
        # One backspace removes a complete grapheme, including composed input.
        t.frame("\x1b[200~月e\u0301\x1b[201~".encode(), "| 🌹月e\u0301_")
        t.frame(b"\x7f", "| 🌹月_")
        t.frame(b"\x7f", "| 🌹_")
        erased = t.frame(b"\x7f", "| Mañana ", "| _")
        assert r"\u{" not in erased
        t.frame(b"\x15", "> Post:", "| _")
        t.frame(b"\x1b[200~Plums ready tomorrow.\x1b[201~", "| Plums ready tomorrow._")
        t.frame(b"\t", "> [ Post publicly to Plum ]")
        done = t.frame(b"\r", "Posted to your feed.", "> Post:", "| _")
        assert "Host approval" not in done
        t.frame(b"\t", "> [ Post publicly to Plum ]")
        t.frame(b"\t", "> [ Show my feed link ]")
        # A queued approval must be flushed before showing the new prompt.
        t.frame(b"\ry", "Host approval", "Show your permanent feed link")
        t.resize(30, 62)
        t.frame(None, "Host approval", "Show your permanent feed link")
        t.frame(b"\x14", "Host approval", "Show your permanent feed link")
        t.frame(b"\x13", "Host approval", "Show your permanent feed link")
        t.frame(b"\x1b[200~y\r\nremember\x1b[201~", "Host approval")
        revealed = t.frame(b"y", "Feed link")
        assert "\x1b]52;" not in revealed and feed not in revealed
        # Inspect the clipboard write, never the lab shortcut or rejoined rows.
        copied = t.frame(b"\x19")
        encoded, = re.findall(r"\x1b\]52;c;([A-Za-z0-9+/=]+)\x07", copied)
        address = base64.b64decode(encoded, validate=True)
        assert address == feed.encode()
        t.exit(b"\x04")

    assert app.tn("publication", "open", home)["exact"] == saved
    public = app.tn("publication", "public", feed)["document"]
    assert public["title"] == "Plum" and len(public["entries"]) == 1
    desktop("Reader", profile="link")
    with patch.dict(os.environ, app.env, clear=True), terminal("Reader") as t:
        t.frame(None, "> Reader")
        t.resize(32, 64)
        t.frame(None, "> Reader")
        t.frame(b"\r", "Address")
        t.frame(b"\x1b[200~bad\naddress\x1b[201~", "Use a single line", "| _")
        edited = t.frame(b"\x1b[200~" + address + b"\x1b[201~", "ation/1")
        assert "Host approval" not in edited and "Public sequence" not in edited
        t.frame(b"\t", "> [ Read public edition or work ]")
        t.frame(b"\r", "Host approval")
        t.frame(b"y", "Public sequence 1", "Plum", "Open post 1")
        t.exit(b"\x04")
    print("Mira copied a wrapped address at 64 columns. Lee pasted it intact and read the edition.", flush=True)


def trial(root, archive):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    services = ["--records"]
    if archive:
        services.append("--archive")
    with app.operator(320, *services) as ready:
        directory = json.loads(ready)["directory"]
        with app.agent(180):
            for name in ("mira", "lee"):
                app.tn("persona", "create", name)
                app.tn("network", "enroll", name, "--network", "home")
            app.tn("persona", "use", "mira", "--network", "home")
            app.tn("collection", "create", "tn-publications", "--schema", "tn/publication/1")
            app.tn("collection", "create", "tn-works", "--schema", "tn/work/post/1")
            app.tn("collection", "create", "notes", "--schema", "personal/note/1")
            app.tn("collections")
            home = app.tn("publication", "home")
            lee = ["--context", "lee@home"]
            reading = app.tn(*lee, "private", "create", "reading")["collection"]
        print("Two personas, publication collection and private reading collection ready", flush=True)

        def desktop(name, *events, interrupt=None, profile="work", flags=(), person=None, observe=None):
            person = person or ("mira" if name == "Publisher" else "lee")
            env = dict(app.env)
            if observe is not None:
                env["TN_CHECK_ACTIVITY"] = "1"
            if interrupt:
                env[f"TN_INTERRUPT_{interrupt}"] = "1"
            if "--offline" not in flags:
                binding = app.tn("program", "--network", "home", "show", "tn-app")
                assert not binding["manager"]
                if person not in binding["personas"]:
                    app.tn("program", "--network", "home", "bind", "tn-app", person)
                if binding["active"] != person:
                    app.tn("program", "--network", "home", "use", "tn-app", person)
            cmd = ["tn-app", "--network", "home", "--packages", PACKAGES, "--profile", root / profile,
                   "--shortcut", name, "--line", *flags]
            result = subprocess.run(cmd, env=env, cwd=root, capture_output=True, text=True,
                                    timeout=100, input="\n".join(["enter", *events, "quit", ""]))
            out = result.stdout
            assert result.returncode == (86 if interrupt else 0), (result.stderr, out[-3000:])
            assert not any(s in out for s in ["Simulation", "Worker lost", "No matching control",
                                              "Expired or invalid control"]), out[-3000:]
            if observe is not None:
                raw, = [line.split(" ", 1)[1] for line in result.stderr.splitlines()
                        if line.startswith("session-activity ")]
                for secret in (str(root), home, "Orchard gates", "spring", "Concert", "song-0", "signature", "handle"):
                    assert secret not in raw
                snapshot = json.loads(raw)
                assert not snapshot["truncated"] and not snapshot["gaps"]
                observe.extend(snapshot["events"])
            return out

        with app.agent(520, "--desktop", "--publications", "--reading-collection", reading):
            sidebar = desktop("Publisher", "nav", "next", flags=["--shortcut", "Reader",
                              "--shortcut", "Resources", "--shortcut", "Resources"])
            last = sidebar.rsplit("TN Network", 1)[-1]
            assert last.count("Resources") == 1 and "Sidebar" not in last, last
            for cue in ("Networks", "* Home", "In Home", "* Publisher", "> Reader", "Personal feed",
                        "New feed name", "Create public feed", "Advanced publishing"):
                assert cue in last, (cue, last)
            assert "Post publicly" not in last
            assert "Public decision address" not in last and "Expected work revision" not in last, last
            invalid = desktop("Publisher", "activate 22", "activate 12", "change 105 bad id", "change 116 example",
                              "activate 14", profile="validation")
            for marker in ("Review needs an exact revision in Target address", "Entry ID and Reference name"):
                assert marker in invalid, (marker, invalid[-1800:])
            compose = ["activate 22", "change 103 Orchard gates", "change 105 spring", "change 108 essay",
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
            observed = []
            out = desktop("Publisher", "activate 7", "yes", "change 112 " + exact,
                          "activate 9", "yes", "no", "activate 9", "yes", "yes", "no",
                          "activate 9", "yes", "yes", observe=observed)
            assert out.count("Make your publications discoverable?") == 2, out[-3300:]
            assert len(sent(observed, "Release")) == len(sent(observed, "DisclosePlacement")) == 1
            assert [e["detail"]["PublicStatus"] for e in observed if "PublicStatus" in e["detail"]] == [
                {"sequence": 1, "revision": 1}]
            for marker in ["Signed edition reconciled", "Unpublished content stays private.", "Public release sequence 1",
                           "Publish your home publication for everyone?"]:
                assert marker in out, (marker, out[-3300:])
            assert app.tn(*lee, "publication", "public", home)["exact"] == exact
            print("Reconciled signed edition once. Separate placement and public release verified", flush=True)
            seed = ["change 112 " + home, "change 114 " + directory, "activate 11"]
            out = desktop("Publisher", *seed, "no", "activate 11", "yes")
            assert "Seeded" in out and "Denied" in out, out[-3200:]
            if not archive:
                transfer_link(app, desktop, home)
            read = ["change 100 " + home, "change 104 " + reading, "change 102 240"]
            observed = []
            out = desktop("Reader", *read, "change 101 " + directory, "activate 2", "no", "activate 2", "yes",
                          "activate 6", "yes", observe=observed)
            assert "Public sequence 1" in out and "Denied" in out, out[-3200:]
            follow = key(out, "Private follow")
            saved = action(observed, "Follow", "Reader", follow)
            assert len(sent(saved, "Submit")) == 1 and not sent(saved, "Observe") and not sent(saved, "Discover")
            assert len(sent(saved, "Open")) == sum(e["detail"] == {"Outcome": "Stopped"} for e in saved)
            observed = []
            out = desktop("Gazette", *read, "change 105 " + follow, "activate 9", "yes", "no", observe=observed)
            denied = action(observed, "Refresh", "Gazette", follow)
            assert [e["detail"]["Permission"]["allowed"] for e in denied if "Permission" in e["detail"]] == [True, False]
            assert len(sent(denied, "Read")) == len(sent(denied, "PrivateValue")) == 1
            assert denied[-1]["detail"] == {"Outcome": "Refused"}
            assert not any(sent(denied, op) for op in ("Observe", "Discover", "Quote", "Fetch", "Submit"))
            assert "Disclose " + home in out.replace("\n", "") and "Denied" in out, out[-3200:]
            out = desktop("Gazette", "activate 9", "yes", "yes",
                          "change 108 spring", "activate 10", "yes", "change 100 " + exact, "activate 3", "yes")
            assert 'New entries ["spring"]' in out and "Saved verified copy" in out, out[-3200:]
            state = key(out, "Reading state")
            out = desktop("Publisher", "change 112 " + home, "change 113 1", "activate 10", "yes", "no",
                          "activate 10", "yes", "yes")
            assert "Unpublish Version" in out and "Denied" in out
            assert "Suspended at sequence 2" in out, out[-2800:]
            assert app.tn(*lee, "publication", "public", home)["withdrawn"]
            out = desktop("Reader", "change 105 " + follow, "activate 9", "yes", profile="reader-move")
            # This profile has no private collection selection. A key alone conveys no access.
            assert "Withdrawn sequence" not in out
            out = desktop("Reader", *read, "change 105 " + follow, "activate 9", "yes", "yes", profile="reader-move")
            assert "Withdrawn sequence 2" in out, out[-2800:]
            # Switch packages and drop all installation-local history. The
            # collection itself must reject the mirror's older, valid answer.
            observed = []
            out = desktop("Gazette", *read, "change 105 " + follow, "change 101 " + directory,
                          "activate 9", "yes", "yes", profile="stale", observe=observed)
            # Stop before the Directory request. The first approval still
            # opens the local reader's private follow through its own IDS.
            for answer in [("block",), ()]:
                denied_events = []
                blocked = desktop("Gazette", *read, "change 105 " + follow, "change 101 " + directory,
                                  "activate 9", "yes", *answer, profile="blocked", observe=denied_events)
                assert "Denied" in blocked and blocked.count("B blocks Directory") == len(answer), blocked[-2500:]
                assert not sent(denied_events, "Discover") and not sent(denied_events, "Observe")
            stale = action(observed, "Refresh", "Gazette", follow)
            mirror, = sent(stale, "Discover")
            assert mirror["recipient"] == {"Directory": list(bytes.fromhex(directory.replace("-", "")))}
            assert any(e["operation"] == "CheckHistory" and e["detail"] == {"Outcome": "LocalFailure"} for e in stale)
            assert not sent(stale, "Submit") and not sent(stale, "Observe")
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
            def agent_calls():
                return [json.loads(line)["operation"] for line in (app.home / "audit.jsonl").read_bytes().splitlines()]

            saved_copy = ["change 100 " + exact, "activate 4", "yes", "activate 5", "yes"]
            original = root / "original.json"
            start = len(agent_calls())
            desktop("Reader", *saved_copy, flags=["--offline", "--no-activity", "--export", original])
            baseline = agent_calls()[start:]
            output = root / "copy.json"
            observed = []
            start = len(agent_calls())
            out = desktop("Reader", *saved_copy, *REVIEW, flags=["--offline", "--export", output], observe=observed)
            assert baseline.count("check") >= 2 and agent_calls()[start:] == baseline
            assert output.read_bytes() == original.read_bytes()
            historical = action(observed, "Historical", "Reader")
            assert "Activity - Reader and Gazette" in out and "VerifyCopy" in out, out[-2500:]
            assert [e["operation"] for e in historical if "Sent" in e["detail"]] == ["CheckPersona"]
            assert any(e["operation"] == "VerifyCopy" and "Inspected" in e["detail"] for e in historical)
            assert historical[-1]["detail"] == {"Outcome": "Acknowledged"}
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
                out = desktop("Publisher", "activate 22", *edits, "activate 6", "yes", profile=form)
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
                # Leave two profiles with pending decisions. Repeat the same
                # changes from the CLI before each profile checks the result.
                desktop("Publisher", "activate 22", "change 112 " + home, "change 113 3", "activate 10", "yes", "yes",
                        profile="withdraw", interrupt="RELEASE")
                desktop("Publisher", "activate 22", "change 112 " + exact, "change 113 4", "activate 9", "yes", "yes",
                        profile="publish", interrupt="RELEASE")

                def unconfirmed(profile, status):
                    out = desktop("Publisher", "activate 7", "yes", profile=profile)
                    text = "".join(line.partition("|")[2].strip() for line in out.splitlines())
                    assert "Requested decision unconfirmed." in text and status in text, text[-2400:]
                    assert "Nothing resubmitted." in text and "reconciled at sequence" not in text, text[-2400:]
                    return app.tn(*lee, "publication", "public", home)

                assert app.tn("publication", "suspend", home, "--expected", "5")["sequence"] == 6
                current = unconfirmed("withdraw", "Current sequence 6 is suspended")
                assert current["sequence"] == 6 and current["withdrawn"]
                assert app.tn("publication", "release", exact, "--expected", "6")["sequence"] == 7
                current = unconfirmed("publish", "Current sequence 7 is public " + exact)
                assert current["sequence"] == 7 and current["exact"] == exact
                print("Later matching decisions left both interrupted decisions unconfirmed", flush=True)
                return

            supplier = json.loads(ready)["supplier"]
            # One order per selection block, regardless of how many works it names.
            def inventory():
                return {p: p.stat().st_mtime_ns for p in app.home.rglob("market/blocks/*") if p.is_file()}

            def orders():
                return len(list(app.home.rglob("market/orders/*/*.json")))

            def traffic():
                return sum(event["Dispatched"]["body"]["block"]["bytes"]
                           for path in app.home.rglob("market/orders/*/*.json")
                           if "Dispatched" in (event := json.loads(path.read_bytes())))

            def streamed(name, *events, profile="program", **kwargs):
                return desktop(name, *events, flags=["--supplier", supplier], profile=profile, **kwargs)

            program = destination("concert")
            def arrange(revision, order):
                inputs = ["activate 22", "change 100 " + program, f"change 101 {revision}", "change 102 ordered_list",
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
            before, delivered = orders(), traffic()
            observed = []
            out = streamed("Gazette", *refresh, "inspect", "next", "next", "next", "enter", observe=observed)
            changed = action(observed, "Refresh", "Gazette", follow)
            # Opening for review and checking the same value after confirmation are separate reads.
            assert len(sent(changed, "Read")) == 2 and len(sent(changed, "PrivateValue")) == 3
            assert [next(iter(e["recipient"])) for e in sent(changed, "Observe")] == ["Irs", "Ids"]
            assert len(sent(changed, "Submit")) == sum("Accepted" in e["detail"] for e in changed) == 1
            assert len(sent(changed, "Quote")) == orders() - before > 0
            assert len(sent(changed, "Fetch")) >= orders() - before
            peer = {"Archive": list(bytes.fromhex(supplier.replace("-", "")))}
            assert all(e["recipient"] == peer for e in sent(changed, "Fetch"))
            assert sum(e["detail"]["Blocks"]["bytes"] for e in changed
                       if "Blocks" in e["detail"] and e["recipient"] == peer) == traffic() - delivered > 0
            network = out.rsplit("Inspect · Network", 1)[-1].split("Inspect · Storage", 1)[0]
            assert "Gazette" in network and "Refresh" in network and "IRS " in network and "IDS " in network, network[-3000:]
            assert f"{traffic() - delivered} verified block bytes" in out.rsplit("Inspect · Storage", 1)[-1], out[-2200:]
            text = "".join(line.partition("|")[2].strip() for line in out.splitlines())
            assert "New entries []" in text and "song-0" in text, text[-1400:]
            before = orders()
            observed = []
            out = streamed("Reader", *refresh, *REVIEW, observe=observed)
            unchanged = action(observed, "Refresh", "Reader", follow)
            assert len(sent(unchanged, "Observe")) == 2
            assert not any("Archive" in e["recipient"] for e in unchanged)
            assert "Activity - Reader and Gazette" in out and "OpenFollow" in out, out[-2500:]
            assert "No new entries" in out and orders() == before, out[-2800:]
            out = streamed("Publisher", *arrange(1, reversed(range(9))), profile="reorder")
            assert "Signed edition accepted" in out, out[-2800:]
            second = app.tn("address", resource, "--pin")
            # Leave the reviewed version on screen while another profile wins
            # sequence 2. The first approval must never apply to that release.
            cmd = ["tn-app", "--network", "home", "--packages", PACKAGES, "--profile", root / "suspend",
                   "--shortcut", "Publisher", "--line", "--no-activity"]
            with subprocess.Popen(cmd, cwd=root, env=app.env, stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, bufsize=0) as child:
                try:
                    child.stdin.write(f"enter\nactivate 22\nchange 112 {first}\nchange 113 1\nactivate 10\nyes\n".encode())
                    shown = until(child, b"Unpublish Version", timeout=20).decode()
                    assert "Current release" in shown and first in shown.replace("\n", ""), shown[-2400:]
                    out = streamed("Publisher", "change 112 " + second, "change 113 1", "activate 9",
                                   "yes", "yes", "yes", profile="reorder")
                    assert "Publish Version" in out and "Public release sequence 2" in out, out[-2800:]
                    assert inventory().items() >= held.items()
                    result, _ = child.communicate(b"yes\nquit\n", timeout=20)
                    assert child.returncode == 0
                finally:
                    if child.poll() is None:
                        child.kill()
            text = "".join(line.partition("|")[2].strip() for line in result.decode().splitlines())
            assert "No suspension. Current sequence 2" in text and second in text, text[-2100:]
            out = streamed("Publisher", "change 112 " + first, "change 113 2", "activate 10", "yes")
            assert "No suspension" in out and "Unpublish Version" not in out, out[-2800:]
            print("Replacement survived a stale approval and a mismatched exact version", flush=True)
            out = streamed("Reader", *refresh)
            text = "".join(line.partition("|")[2].strip() for line in out.splitlines())
            assert "New entries []" in text and text.index("song-8") < text.index("song-7") and orders() > before, text[-1400:]
            before = orders()
            out = streamed("Reader", "change 100 " + first, "activate 2", "yes")
            assert "Failed" in out and orders() == before, out[-2400:]
            stored = inventory()
            streamed("Publisher", "change 112 " + program, "change 113 2", "activate 10", "yes", "yes",
                     interrupt="RELEASE")
            out = desktop("Publisher", "activate 7", "yes", profile="program", flags=["--no-activity"])
            assert "Suspension reconciled at sequence 3" in out, out[-2400:]
            assert inventory() == stored and orders() == before
            out = streamed("Gazette", *refresh)
            assert "Withdrawn sequence 3" in out and orders() == before, out[-2400:]
            assert app.tn(*lee, "publication", "public", home)["exact"] == exact
            print("Public ordered stream verified, recovered and reordered. No alerts or target delivery on reorder", flush=True)


if __name__ == "__main__":
    require_offline()
    for archive in (True, False):
        with tempfile.TemporaryDirectory() as tmp:
            trial(Path(tmp), archive)
