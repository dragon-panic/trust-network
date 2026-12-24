"""Send only an ordinary address to a reader with an independent vault."""
from contextlib import ExitStack
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zlib

from disclosures import deletion_fixture, picture_notices
from playlist import ROOT, activate, install, require_offline


def mixed(root):
    author = install(root, "author", ("sidebar", "publisher", "notes", "files"))
    jo = install(root, "reader", ("sidebar", "reader", "gazette"))
    shutil.copy(author.home / "networks/home", jo.home / "networks/home")

    def desktop(app, name, *events, interrupt=False, export=None, offline=False, link=None):
        cmd = ["tn-app", "--line", "--network", "home", "--shortcut", name]
        cmd.extend(["--offline"] if offline else ["--supplier", supplier])
        if link:
            cmd.extend(["--private-link", link])
        if export:
            cmd.extend(["--export", export])
        env = dict(app.env)
        if interrupt:
            env["TN_INTERRUPT_" + interrupt] = "1"
        result = subprocess.run(cmd, input="\n".join(["enter", *events, "quit", ""]), text=True,
                                capture_output=True, env=env, cwd=app.root, timeout=90)
        out = result.stdout
        assert result.returncode == (86 if interrupt else 0), (out[-2500:], result.stderr[-500:])
        assert not any(marker in out for marker in ["No matching control", "Expired or invalid",
                       "Simulation", "Worker lost"]), (name, out[-3000:])
        return out

    def publish(*events, **options):
        return desktop(author, "Publisher", *events, **options)

    def orders():
        return len(list(author.home.rglob("market/orders/*/*.json")))

    def content(out):
        return "".join(line.partition("|")[2].strip() for line in out.splitlines())

    def announce(sequence):
        out = publish("activate 6", "yes")
        assert "Signed edition accepted" in out, out[-2600:]
        edition = author.tn("publication", "open", home)
        if sequence == 1:
            # The owner has saved a correction without releasing the list.
            # Opening the personal feed must not expose that private draft.
            before = author.tn("ls", "tn-works")["records"]
            out = publish("activate 23", "activate 25", "yes", "activate 22")
            assert "Your home has unpublished changes" in content(out), out[-2400:]
            assert "Post publicly to Personal feed" not in out
            assert author.tn("ls", "tn-works")["records"] == before
            assert author.tn("publication", "open", home)["exact"] == edition["exact"]
            assert author.tn("publication", "public", home)["exact"] != edition["exact"]
        out = publish("change 112 " + edition["exact"], f"change 113 {sequence}", "activate 9", "yes", "yes")
        assert f"Public release sequence {sequence+1}" in out, out[-2600:]
        return edition["document"]["entries"]

    with ExitStack() as services:
        ready = services.enter_context(author.operator(500, "--archive", "--records"))
        supplier = json.loads(ready)["supplier"]
        for app, name in [(author, "nightingale"), (jo, "jo")]:
            with app.agent(200):
                app.tn("persona", "create", name)
                subject = app.tn("network", "enroll", name, "--network", "home")["subject"]
                app.tn("persona", "use", name, "--network", "home")
                if app is author:
                    schemas = ["tn/work/" + kind + "/1" for kind in
                                                       ["post", "markdown", "jpeg", "png", "webm", "file"]]
                    app.tn("collection", "create", "tn-publications", "--schema", "tn/publication/1")
                    app.tn("collection", "create", "tn-works",
                           *[arg for s in schemas for arg in ["--schema", s]])
                    app.tn("collection", "create", "notes", "--schema", "personal/note/1")
                    app.tn("collections")
                    home = app.tn("publication", "home")
                    flags = ["--publications", "--files"]
                else:
                    jo_id = subject
                    reading = app.tn("private", "create", "reading")["collection"]
                    flags = ["--reading-collection", reading]
            services.enter_context(app.agent(800, "--desktop", *flags))
            app.tn("program", "--network", "home", "bind", "tn-app", name)
            app.tn("program", "--network", "home", "use", "tn-app", name)

        for helper in ("tn-decode", "tn-present"):
            (jo.root / "bin" / helper).rename(jo.root / helper)
        first = "The north door is locked. Use the garden entrance."
        out = publish("activate 22", "activate 19", "activate 8", "yes", "yes",
                      "change 103 Concert", "change 105 venue",
                      "change 108 notice", "change 116 " + first, "activate 14", "no")
        assert "You approve publishing separately." in out, out[-2400:]
        assert "Denied" in out and not author.tn("ls", "tn-works")["records"]
        out = publish("activate 14", "yes", "no")
        assert "Anyone can find the server for your posts and works." in out
        assert "Feed or publication" not in out and not author.tn("ls", "tn-works")["records"]
        publish("activate 15", "yes", interrupt="EDITION")
        out = publish("activate 7", "yes", "activate 9", "yes", "yes", "yes")
        assert "Anyone can find the server for your posts and works." in out
        assert "Publish this post for everyone?" in out and "Your feed stays unchanged." in out
        assert "Work reconciled" in out and "Public release sequence 1" in out, out[-3000:]
        out = publish("activate 7", "yes")
        assert "Recovered accepted work" in out and "Public status unchecked" in content(out), out[-1900:]
        entry, = announce(0)
        old = entry["references"][0]["address"]
        assert entry["id"] == "venue" and "?schema=tn/work/post/1&rev=1" in old
        read = ["change 100 " + home, "activate 2", "yes"]
        out = desktop(jo, "Reader", *read, "activate 1001", "yes", "no")
        assert "Open venue / notice" in out and "Denied" in out and "north door" not in out
        out = desktop(jo, "Reader", *read, "activate 1001", "yes", "yes",
                      "change 104 " + reading, "activate 6", "yes")
        assert first in content(out), out[-2700:]
        follow = re.search(r"Private follow ([a-f0-9]{64})", content(out))[1]
        refresh = ["change 104 " + reading, "change 105 " + follow, "activate 9", "yes", "yes"]
        out = desktop(jo, "Gazette", *refresh)
        assert 'New entries ["venue"]' in out, out[-2500:]
        revised = "Use the east garden entrance."
        out = publish("change 101 1", "change 113 1", "change 116 " + revised, "activate 14", "yes", "yes")
        assert "Make your publications discoverable?" not in out
        assert "Post public at sequence 2" in out, out[-2600:]
        entry, = announce(1)
        new = entry["references"][0]["address"]
        assert old.partition("&rev=")[0] == new.partition("&rev=")[0] and "&rev=2" in new
        out = desktop(jo, "Reader", *refresh, "activate 1001", "yes", "yes")
        assert 'New entries []' in out and revised in out and not orders(), out[-3000:]
        out = desktop(jo, "Reader", "change 100 " + old, "activate 2", "yes")
        assert "Failed" in out and revised not in out
        for helper in ("tn-decode", "tn-present"):
            (jo.root / helper).rename(jo.root / "bin" / helper)
        print("A recovered post and a correction shared one address and one feed alert", flush=True)

        def files(*events):
            return desktop(author, "Files", *map(activate, events))

        files("setup", "yes", "yes")
        article = root / "article.md"
        article.write_text("# The concert\n\n![No external image](https://example.invalid/x.jpg)\n\n"
                           + "Roses in the garden.\n" * 1800 + "Final encore.")
        photo = root / "rose.jpg"
        subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=red:s=64x64",
                        "-frames:v", "1", "-threads", "1", photo], check=True)
        poster = root / "poster.png"
        subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=96x64",
                        "-frames:v", "1", "-threads", "1", poster], check=True)
        marker = b"Description\0Private venue coordinates"
        chunk = b"tEXt" + marker
        raw = poster.read_bytes()
        poster.write_bytes(raw[:33] + len(marker).to_bytes(4, "big") + chunk
                           + zlib.crc32(chunk).to_bytes(4, "big") + raw[33:])
        recording = root / "movie"
        subprocess.run(["python3", "-B", ROOT / "tests/media/webm.py", "--fixture",
                        recording, "320x180", "25", "1", "3", "1100k", "96k"], check=True)
        video = recording / "film.webm"
        binary = root / "concert.bin"
        binary.write_bytes(bytes(range(256)) * 300)
        sources = {"article": article, "photo": photo, "concert": video, "data": binary, "poster": poster}
        out = files("unlock", "yes", "library", "import", *map(str, sources.values()), "", "", "", "yes", "yes")
        assert all("Saved " + path.name in out for path in sources.values()), out[-2200:]
        for helper in ("tn-decode", "tn-present"):
            (author.root / "bin" / helper).rename(author.root / helper)
        for role, path in sources.items():
            pick = ["change 105 friday", "change 108 " + role, "change 117 0", "activate 2", "enter",
                    "activate 1", "yes", "activate 10", path.name, "activate 90", "yes"]
            out = publish(*pick, "activate 16", "yes", "yes", "change 113 0", "activate 9", "yes", "yes", "yes")
            assert "Work accepted" in out and "Public release sequence 1" in out, out[-2600:]
            print("Released", role, path.stat().st_size, flush=True)
        for helper in ("tn-decode", "tn-present"):
            (author.root / helper).rename(author.root / "bin" / helper)
        out = publish("change 108 flat", *pick[2:], "activate 17", "yes", "no",
                      "activate 17", "yes", "yes", "activate 9", "yes", "yes", "yes")
        assert "Flattened PNG 96 x 64" in out and "Denied" in out and "Public release sequence 1" in out, out[-3500:]
        note = "Meet the musicians after the show."
        out = publish("change 108 note", "activate 1", "enter", "change 7 " + note,
                      "activate 9", "yes", "activate 10", "yes", "activate 16", "yes", "yes",
                      "activate 9", "yes", "yes")
        assert note in out and "Public release sequence 1" in out, out[-3500:]
        publish("change 101 2")
        venue, friday = announce(2)
        assert venue == entry and friday["id"] == "friday"
        before_posts = author.tn("ls", "tn-works")["records"]
        out = publish("activate 23", "activate 25", "yes", "activate 22")
        assert "Your home lists other content" in content(out), out[-2400:]
        assert "Post publicly to Personal feed" not in out
        assert author.tn("ls", "tn-works")["records"] == before_posts
        assert author.tn("publication", "public", home)["document"]["entries"] == [venue, friday]
        refs = {r["name"]: r["address"] for r in friday["references"]}
        assert refs.keys() == sources.keys() | {"flat", "note"} and all("?schema=tn/work/" in r and "&rev=1" in r for r in refs.values())
        assert not any(path.name in json.dumps(friday) for path in sources.values())
        before = orders()
        out = desktop(jo, "Gazette", *refresh)
        assert 'Newentries["friday"]' in ''.join(content(out).split()) and orders() == before, (content(out)[-1100:],orders(),before)
        denied = desktop(jo, "Reader", *read, "activate 1002", "yes", "no")
        assert "Denied" in denied and orders() == before and "Roses" not in denied
        out = desktop(jo, "Reader", *read, "activate 1002", "yes", "yes", "activate 16")
        assert "Roses in the garden." in out and "Page 2/" in out and orders() > before, out[-2600:]
        print("Only the selected article fetched blocks", flush=True)
        for i, (role, path) in enumerate(sources.items(), start=2):
            target = root / ("jo-" + path.name)
            out = desktop(jo, "Reader", *read, f"activate {1000+i}", "yes", "yes", export=target)
            assert "Saved verified work" in out and target.read_bytes() == path.read_bytes(), out[-2500:]
        flat = root / "flat.png"
        out = desktop(jo, "Reader", *read, "activate 1007", "yes", "yes", export=flat)
        assert "Saved verified work" in out and marker not in flat.read_bytes(), out[-2500:]
        def pixels(path):
            return subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i", path,
                                            "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
        assert pixels(flat) == pixels(poster)
        out = desktop(jo, "Reader", *read, "activate 1008", "yes", "yes", "activate 14", "yes",
                      "activate 1009", "yes", "yes")
        assert note in content(out) and "Previously opened edition" in out and revised in out, out[-3000:]
        print("Only the flattened copy dropped the metadata. Returned to the same list", flush=True)
        print("All original downloads matched. Jo has no private file grants", flush=True)
        for i, path, mode, w in [(3, photo, "--jpeg", 64), (6, poster, "--png", 96)]:
            def decode(data):
                return subprocess.run([jo.root / "bin/tn-decode", mode], env={}, cwd=jo.root,
                                      input=data, capture_output=True, timeout=6)
            malformed = decode(path.read_bytes()[:20])
            assert malformed.returncode and malformed.stdout == b"TNI1"
            decoded = decode(path.read_bytes())
            assert not decoded.returncode and not decoded.stderr, (decoded.returncode, decoded.stderr)
            assert decoded.stdout[:12] == b"TNI1" + w.to_bytes(4, "little") + (64).to_bytes(4, "little")
            rgb = decoded.stdout[12:12+w*64*3]
            reference = subprocess.check_output(["ffmpeg", "-loglevel", "error", "-i", path,
                                                 "-pix_fmt", "rgb24", "-f", "rawvideo", "-"])
            assert len(rgb) == len(reference) and max(abs(a-b) for a,b in zip(rgb, reference)) <= (2 if i == 3 else 0)
            out = desktop(jo, "Reader", *read, f"activate {1000+i}", "yes", "yes", "wait", "stop")
            assert sha256(rgb).hexdigest() in content(out) and "Showing photograph" in out, out[-3100:]
        print("JPEG and PNG pixels reached the display. Truncated images were refused", flush=True)
        before = orders()
        (jo.root / "bin/tn-present").rename(jo.root / "tn-present")
        out = desktop(jo, "Reader", *read, "activate 1004", "yes")
        assert "Unavailable" in out and orders() == before
        (jo.root / "tn-present").rename(jo.root / "bin/tn-present")
        out = desktop(jo, "Reader", *read, "activate 1004", "yes", "yes", "wait")
        assert "Playing Verified recording" in out and "Playback complete" in out, out[-3300:]
        print("Verified public recording played from the feed", flush=True)
        out = desktop(jo, "Reader", "change 100 " + refs["concert"], "change 103 " + supplier, "activate 3", "yes")
        assert "Saved verified copy" in out, out[-1700:]
        before = orders()
        out = desktop(jo, "Gazette", "change 100 " + refs["concert"], "activate 4", "yes", "yes", "wait", offline=True)
        assert "Historical copy only" in out and "Playback complete" in out and orders() == before, out[-2600:]
        out = publish("change 112 " + refs["data"].partition("&rev=")[0], "change 113 1", "activate 10", "yes", "yes")
        assert "Suspended at sequence 2" in out, out[-2200:]
        before = orders()
        out = desktop(jo, "Reader", *read, "activate 1005", "yes", export=root / "withdrawn")
        assert "Open friday / data" in out and "Failed" in out and orders() == before
        assert not (root / "withdrawn").exists()

        # Jo exported this picture earlier under its public release.
        picture = refs["poster"]
        download = root / ("jo-" + poster.name)
        picture_notices(author, jo, jo_id, picture)
        out = publish("change 112 " + picture, "change 113 1", "activate 10", "yes", "yes")
        assert "Suspended at sequence 2" in out and "Earlier copies" in out, out[-2300:]
        out = desktop(jo, "Reader", *read, "activate 1006", "yes", export=root / "unpublished")
        assert "Failed" in out and not (root / "unpublished").exists()
        assert download.read_bytes() == poster.read_bytes()
        deletion_fixture(author, jo, picture, download)

        # A public program can cite the ordinary share address. Its named
        # reader must bring the separate link and still hold the IDS grant.
        link = root / "jo.ticket"
        prepare = ["unlock", "yes", "library", "search", video.name, "share", "Afterparty", "", "",
                   jo_id, "", "yes", "yes"]
        out = desktop(author, "Files", *map(activate, prepare), interrupt="GRANT")
        assert "Grant accepted" in out and not link.exists()
        out = files("unlock", "yes", "retry", "yes", "link", "exact", str(link), "yes")
        assert "Accepted share revision 1" in out, out[-1900:]
        assert "Private link saved" in out, out[-2000:]
        address = json.loads(link.read_bytes())["address"]
        assert "personal/share/1" in address and address in out
        out = publish(*["activate 200"] * 8, "change 105 encore", "change 108 recording",
                      "change 109 " + address, "activate 3", "change 101 3")
        entry, = announce(3)
        assert entry["references"] == [{"name": "recording", "address": address}]
        assert "Afterparty" not in json.dumps(entry) and jo_id not in json.dumps(entry)
        chosen = [*read, "activate 1001"]
        before = orders()
        out = desktop(jo, "Reader", *chosen)
        assert "Unavailable" in out and "Afterparty" not in out and orders() == before, out[-1700:]
        out = desktop(jo, "Reader", *chosen, "yes", "activate 1002", "no", link=link)
        assert "Named share Afterparty" in out and "Denied" in out and orders() == before, out[-2200:]
        out = desktop(jo, "Reader", *chosen, "yes", "activate 1002", "yes", "wait", link=link)
        assert "Playback complete" in out and orders() > before, out[-2600:]
        out = files("unlock", "yes", "shares", "stop", "yes")
        assert "Accepted share revision 2" in out, out[-1700:]
        before = orders()
        out = desktop(jo, "Reader", *chosen, "yes", link=link)
        assert "Failed" in out and "Afterparty" not in out and orders() == before, out[-1700:]
        print("Named link, read approval and current grant checked separately from public listing", flush=True)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        mixed(Path(folder))
