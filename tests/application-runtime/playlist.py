"""Three private installations, one changing program and no screening adapters."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "experiments/local-applications"))
from desktop_lab import Installation, require_offline, serve
from files_trial import activate
from media.host import until

PROGRAMS = ("tn", "tn-node", "tn-agent", "tn-app", "tn-worker", "tn-present", "tn-decode",
            "admissions.json")


def install(root, name, packages=("sidebar", "files", "viewer", "wave"), *, text=False):
    folder = root / name
    bins = folder / "bin"
    bins.mkdir(parents=True)
    source = Path(os.environ["TN_APP_BIN"])
    for program in PROGRAMS:
        if text and program in ("tn-present", "tn-decode"):
            continue
        origin = Path(os.environ["TN_TEXT_BIN"]) if text and program == "tn-app" else source
        shutil.copy(origin / program, bins)
    (bins / "packages").mkdir()
    for app in packages:
        shutil.copy(source / "packages" / f"{app}.tnapp", bins / "packages")
    app = Installation(folder, bins)
    app.env.pop("TN_APP_BIN", None)
    app.env.pop("TN_TEST_BIN", None)
    app.env.pop("TN_TEXT_BIN", None)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    return app


def playlist(root, *, text=False):
    author, jo, lee = [install(root, name, text=text) for name in ("author", "jo", "lee")]
    for app in (jo, lee):
        shutil.copy(author.home / "networks/home", app.home / "networks/home")

    def command(app, viewer, offline=False):
        args = ["tn-app", "--line", "--network", "home", "--shortcut", viewer]
        args.extend(["--offline"] if offline else ["--supplier", supplier])
        return args

    def events(*actions, setup=False):
        start = ["setup", "yes", "yes"] if setup else ["unlock", "yes"]
        return "\n".join(["enter", *map(activate, [*start, *actions]), ""]).encode()

    def run(app, *actions, viewer="Files", denied=False, setup=False, offline=False):
        reply = subprocess.run(command(app, viewer, offline), cwd=app.root, env=app.env,
                               input=events(*actions, setup=setup) + b"quit\n",
                               capture_output=True, timeout=60, check=True)
        text = reply.stdout.decode()
        forbidden = ["Worker lost", "No matching control", "Expired or invalid", "Playback unavailable"]
        if not denied:
            forbidden.extend(["Unavailable", "declined", "Failed"])
        assert not any(error in text for error in forbidden), text[-3500:]
        return text

    def blocks():
        return {p: p.stat().st_mtime_ns for p in author.home.rglob("market/blocks/*") if p.is_file()}

    def traffic():
        orders = author.home.rglob("market/orders/*/*.json")
        return sum(event["Dispatched"]["body"]["block"]["bytes"] for path in orders
                   if "Dispatched" in (event := json.loads(path.read_bytes())))

    with ExitStack() as services:
        ready = services.enter_context(serve(author, ["tn", "start", "--archive", "--records"],
                                             b"yes\n" * 200, ["stop"]))
        supplier = json.loads(ready)["supplier"]
        identities = {}
        for name, app in [("nightingale", author), ("jo", jo), ("lee", lee)]:
            services.enter_context(serve(app, ["tn-agent", "serve", "--desktop", "--files"],
                                         app.password + b"yes\n" * 250, ["agent", "lock"]))
            app.tn("persona", "create", name)
            identities[name] = app.tn("network", "enroll", name, "--network", "home")["subject"]
            app.tn("persona", "use", name, "--network", "home")
            app.tn("app", "bind", "tn-app", name)
            app.tn("app", "use", "tn-app", name)
            run(app, setup=True)
        films = []
        for count in (3, 4, 5):
            folder = root / str(count)
            subprocess.run(["python3", "-B", ROOT / "tests/media/webm.py", "--fixture",
                            folder, "320x180", "25", "1", str(count), "1100k", "96k"], check=True)
            film = root / f"take{count}.webm"
            shutil.copy(folder / "film.webm", film)
            films.append(str(film))
        output = run(author, "library", "import", *films, "", "", "", "yes", "yes")
        assert all(f"Saved {Path(f).name}" in output for f in films), output[-2000:]
        retained = blocks()
        assert retained, "no retained inventory"
        link, exact = str(root / "program"), str(root / "cut")
        output = run(author, "new", "1 2 3", "Friday", "", "", identities["jo"], "", "yes", "yes",
                     "link", "following", link, "yes", "link", "exact", exact, "yes")
        assert "Share limits" in output and f"Audience {identities['jo']}" in output
        read = ("received", "open", link, "yes")
        first = run(jo, *read, viewer="Viewer")
        names = re.findall(r"(take[345]\.webm)   r1", first)
        assert len(names) == len(set(names)) == 3, first[-2000:]
        denied = run(lee, *read, viewer="Viewer", denied=True)
        assert "Unavailable" in denied and "Friday" not in denied and ".webm" not in denied
        assert not traffic()
        print("Named link disclosed the three titles to Jo alone", names, flush=True)

        if text:
            denied = run(jo, *read, "select 2", "play", viewer="Viewer", denied=True)
            assert "playback unavailable" in denied and not traffic(), denied[-2000:]
            print("Text-only author shared three recordings. Playback declined before delivery.")
            return

        # Stop after the first second reaches the virtual device.
        with subprocess.Popen(command(jo, "Viewer"), cwd=jo.root, env=jo.env, bufsize=0,
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE) as child:
            try:
                child.stdin.write(events(*read, "select 2", "play", "yes", "yes"))
                out = until(child, b"Playing Verified recording  00:01")
                assert f"Play verified {names[1]} r1".encode() in out
                child.stdin.write(b"stop\nquit\n")
                assert b"Playback stopped" in child.communicate(timeout=10)[0] and not child.returncode
            finally:
                if child.poll() is None:
                    child.kill()
        delivered = traffic()
        assert delivered > 0
        copied = run(jo, *read, "select 2", "download", "yes", "yes", viewer="Viewer")
        assert f"Download verified · {(root / names[1]).stat().st_size} bytes" in copied
        out = run(author, "edit", "", "", "", "yes", "2 3 1", "no", "yes")
        assert "Accepted share revision 2" in out and blocks() == retained
        refused = run(jo, "received", "open", exact, "yes", viewer="Viewer", denied=True)
        assert "exact revision unavailable" in refused
        refused = run(jo, *read, "play", "no", viewer="Wave", denied=True)
        assert "declined" in refused and "Resume at" not in refused and "Playing Verified" not in refused
        assert traffic() == delivered
        out = run(jo, *read, "play", "yes", "yes", "wait", viewer="Wave")
        assert f"Resume at 1 s · Play verified {names[1]} r2" in out, out[-3000:]
        assert "Playing Verified recording  00:01" in out and "Playback complete" in out
        assert traffic() == delivered
        print("Reordered without new blocks. Wave required approval and resumed the same cut", flush=True)
        run(author, "stop", "yes")
        assert "Unavailable" in run(jo, *read, viewer="Viewer", denied=True)
        out = run(jo, "play", "yes", "yes", "wait", viewer="Viewer", offline=True)
        assert "Resume at" not in out and "Playing Verified recording  00:00" in out
        assert "Playback complete" in out and traffic() == delivered
        print("Withdrawal blocked fresh access. Saved copy replayed from zero", flush=True)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        playlist(Path(folder), text=sys.argv[1:] == ["--text"])
