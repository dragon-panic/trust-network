"""The same workshop source, read through three independently signed clients."""
from pathlib import Path
from hashlib import sha256
import json
import subprocess
import tempfile

from desktop_lab import Installation, require_offline, BIN, PACKAGES


def trial(root):
    lab = Installation(root, BIN)
    lab.tn("init", "--network", "home", "--console-stdin", data=lab.password * 2)

    def launch(person, app, *events, profile="private", interrupt=None, attachment=None, export=None):
        policy = ["program", "--network", "home"]
        binding = lab.tn(*policy, "show", "tn-app")
        if person not in binding["personas"]:
            lab.tn(*policy, "bind", "tn-app", person)
        if binding["active"] != person:
            lab.tn(*policy, "use", "tn-app", person)
        program = ["tn-app", "--network", "home", "--packages", PACKAGES,
                   "--profile", root / profile, "--shortcut", "Resources", "--line"]
        if attachment:
            program.extend(["--channel-attachment", attachment])
        if export:
            program.extend(["--export", export])
        # Choose Just once, so each selection exercises the host chooser.
        select = ["next"] * {"Publisher": 0, "Reader": 3, "Chat": 6}[app]
        calls = ["enter", "activate 102", "yes", "activate 2", *select, "enter",
                 "activate 2", "yes", *events, "quit", ""]
        env = dict(lab.env)
        if interrupt:
            env["TN_INTERRUPT_CHANNEL"] = interrupt
        result = subprocess.run(program, cwd=root, env=env, input="\n".join(calls),
                                capture_output=True, text=True, timeout=75)
        output = result.stdout
        assert result.returncode == (86 if interrupt else 0), (result.stderr, output[-2500:])
        for marker in ("Open with", app + " · Private channel", "#water", "0 source gaps"):
            assert marker in output, (marker, output[-3200:])
        for failure in ("Worker lost", "Expired or invalid control", "No matching control"):
            assert failure not in output, (failure, output[-2600:])
        return output

    def inspect_delivery():
        from presentation import Window

        with Window(lab, "lee", "Resources", profile="private") as p:
            p.send("activate", id=102)
            p.decide()
            p.send("activate", id=2)
            p.send("choose", id=3)
            assert p.view["title"] == "Reader"
            p.send("activate", id=2)
            p.decide()
            p.contains("Friday workshop")
            p.contains("See you there")
            p.send("inspect")
            panel = p.view["inspector"]
            deliveries = [row for row in panel["rows"] if row["cells"][-1].startswith("Delivered ·")]
            assert sorted(r["cells"][-1] for r in deliveries) == [
                "Delivered · 13 B text", "Delivered · 15 B text"]
            assert any(row["cells"][2] == "ReadChannel" and row["cells"][4].endswith(" B")
                       for row in panel["rows"])
            p.send("inspect-choose", id=deliveries[0]["id"])
            panel = p.view["inspector"]
            assert "Local text delivery" in str(panel["details"])
            for private in ("Friday workshop", "See you there"):
                assert private not in str(panel)

    with lab.operator(120, "--records") as ready:
        directory = json.loads(ready)["directory"]
        with lab.agent(150, "--desktop", "--publications"):
            people = {}
            for name in ("mira", "jo", "lee"):
                lab.tn("persona", "create", name)
                people[name] = lab.tn("network", "enroll", name, "--network", "home")["subject"]
            lab.tn("persona", "use", "mira", "--network", "home")
            setup = lab.tn("channel", "create", "water", "--directory", directory,
                           "--member", people["jo"], "--member", people["lee"])
            for person in ("jo", "lee"):
                authors = [arg for author in people.values() for arg in ("--author", author)]
                lab.tn("--context", person + "@home", "channel", "follow", setup["channel"], *authors)
            blocked = launch("mira", "Publisher", "change 1 Not public", "activate 12", "yes")
            assert "Sent. Refresh" not in blocked, blocked[-2600:]
        with lab.agent(500, "--desktop", "--channels"):
            cancelled = launch("mira", "Publisher", "change 1 Keep this draft", "activate 12", "no")
            assert "Send a new private post?" in cancelled and "Draft retained" in cancelled, cancelled[-2600:]
            stale = launch("mira", "Publisher", "activate 12", "networks", "yes", "back")
            assert "Keep this draft" in stale and "Send a new private post?" in stale, stale[-2600:]
            assert "Draft retained" in stale and "Sent. Refresh" not in stale, stale[-2600:]
            other = launch("jo", "Publisher")
            assert "Keep this draft" not in other and "0 events" in other, other[-2600:]
            first = launch("mira", "Publisher", "change 1 Friday workshop", "activate 12", "yes")
            assert "Sent. Refresh" in first, first[-2600:]
            read = launch("jo", "Reader", "activate 17", "yes")
            assert "Friday workshop" in read and "Reading position saved" in read, read[-2600:]
            reply = launch("jo", "Chat", "change 1 See you there", "activate 15", "yes")
            for expected in ("Friday workshop", "· read", "Reply to", "Sent. Refresh"):
                assert expected in reply, (expected, reply[-3000:])
            for app in ("Reader", "Chat"):
                seen = launch("lee", app)
                for marker in ("Friday workshop", "See you there", "reply to", "2 events"):
                    assert marker in seen, (marker, seen[-2600:])
            inspect_delivery()
            pin = launch("jo", "Reader", "activate 16", "yes")
            assert "Pinned exact event" in pin, pin[-2600:]
            correction = launch("mira", "Publisher", "change 1 Corrected Friday", "activate 19", "yes")
            assert "Sent. Refresh" in correction, correction[-2600:]
            earlier = launch("jo", "Chat", "activate 13", "yes")
            for marker in ("Friday workshop", "· pinned", "correction 2", "Corrected Friday"):
                assert marker in earlier, (marker, earlier[-3200:])
            withdrawn = launch("mira", "Chat", "activate 13", "yes", "activate 21", "yes")
            assert "Withdrawal accepted." in withdrawn, withdrawn[-2600:]
            hidden = launch("lee", "Reader", "activate 13", "yes")
            for marker in ("withdrawn", "See you there", "Corrected Friday"):
                assert marker in hidden, (marker, hidden[-3200:])
            assert "Friday workshop" not in hidden, hidden[-3200:]
            print("Three signed applications share exact pins, replies, corrections and withdrawals")

            # A second independent profile occupies the sequence while the
            # first one holds a signed proposal with no acceptance receipt.
            launch("mira", "Chat", "change 1 Stale operation", "activate 12", "yes", interrupt="before")
            launch("mira", "Publisher", "change 1 Alternate writer", "activate 12", "yes",
                   profile="second", interrupt="after")
            recovered = launch("mira", "Chat", profile="second")
            assert "Recovered prior acceptance" in recovered, recovered[-3200:]
            cancelled = launch("mira", "Chat", "activate 12", "no")
            assert "Retire signed operation" in cancelled and "Draft retained" in cancelled, cancelled[-3200:]
            retired = launch("mira", "Chat", "activate 12", "yes")
            assert "Retired superseded operation" in retired, retired[-3200:]

            # Deliberately span several attachment frames. Choosing a photo
            # leaves the ordinary text button unchanged.
            photo = root / "ditch.png"
            subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=320x240",
                            "-frames:v", "1", "-threads", "1", "-compression_level", "0", photo], check=True)
            original = photo.read_bytes()
            assert len(original) > 128 * 1024
            # A fresh operation can survive a crash and a change of client.
            launch("mira", "Chat", "change 1 Last word", "activate 12", "yes", interrupt="before",
                   attachment=photo)
            retry = launch("mira", "Publisher", "activate 12", "yes")
            assert "Recovered the exact signed operation" in retry, retry[-3200:]
            latest = launch("lee", "Reader")
            for marker in ("6 events", "Alternate writer", "Last word"):
                assert marker in latest, (marker, latest[-3200:])
            assert "Stale operation" not in latest, latest[-3200:]
            assert "Save attachment" not in latest, latest[-3200:]
            print("Restart recovered acceptance, retired a conflict and retried exactly once")

            # Cancellation consumes the photo selection. A second attempt
            # from this frame cannot reuse the trusted file choice.
            cancelled = launch("mira", "Chat", "change 1 Photo review", "activate 13", "no",
                               "activate 13", attachment=photo)
            assert cancelled.count("Send this private post with the selected original photo?") == 1, cancelled[-3200:]
            assert "Draft retained" in cancelled and "Sent. Refresh" not in cancelled, cancelled[-3200:]
            sent = launch("mira", "Publisher", "change 1 Friday photo", "activate 13", "yes",
                          attachment=photo)
            for marker in ("Send with selected photo", "Members of", photo.name, str(len(original)),
                           sha256(original).hexdigest(), "metadata", "Sent. Refresh"):
                assert marker in sent.replace("\n", ""), (marker, sent[-3600:])
            copy = root / "saved.png"
            seen = launch("lee", "Reader", export=copy)
            assert "Save attachment" in seen and not copy.exists(), seen[-3200:]
            declined = launch("lee", "Reader", "activate 26", "no", export=copy)
            assert "Save verified attachment" in declined and not copy.exists(), declined[-3200:]
            saved = launch("lee", "Reader", "activate 26", "yes", export=copy)
            assert "verified bytes" in saved and copy.read_bytes() == original, saved[-3200:]
            removed = launch("mira", "Chat", "activate 30", "yes")
            assert "Withdrawal accepted." in removed, removed[-3200:]
            unavailable = launch("lee", "Reader")
            assert "withdrawn" in unavailable and "Save attachment" not in unavailable, unavailable[-3200:]
            assert copy.read_bytes() == original
            print("Deliberate photo send and save preserved an earlier copy across withdrawal")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
