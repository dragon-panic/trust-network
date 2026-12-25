"""Try all signed applications on a fresh local network. Closing the desktop discards the session."""
import argparse
from contextlib import contextmanager
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "runtime/tn-app/linux"))
sys.path.insert(0, str(ROOT / "tests/fixtures"))
import install
from participants import Installation

MANAGERS = {"Applications": "Application Manager", "NetworkManager": "Network Manager"}


def packages(bins):
    # Managers are opt-in outside this exercise. Only add the exact releases
    # reviewed for the window trials, never every file in the fixture directory.
    cases = json.loads((ROOT / "tests/application-runtime/presentation-traces.json").read_bytes())
    for name in MANAGERS:
        key = name.lower()
        package = install.FIXTURES / f"{key}.tnapp"
        for args in (("approve", package, cases[key]["sha256"], "application"), ("install", package)):
            subprocess.run([bins / "tn-app", "releases", *args], check=True, timeout=20,
                           stdout=subprocess.DEVNULL)
    inventory = json.loads((bins / "admissions.json").read_bytes())
    apps = [item["app"] for item in inventory if item["kind"] != "home"]
    return sorted(apps)


@contextmanager
def session(root, bins):
    packages(bins)
    film = root / "sample"
    subprocess.run(["sh", ROOT / "tests/media/short.sh", film], check=True)
    photo = root / "photo"
    photo.write_text(json.dumps(dict(width=128, height=96, pixels=list(range(128)) * 96)))

    lab = Installation(root, bins)
    lab.tn("init", "--network", "home", "--console-stdin", data=lab.password * 2)
    # Only the operator and signing agent read scripted input. The desktop
    # handles its own permissions and records decisions in Observer.
    with lab.operator(64, "--records", "--archive") as ready:
        services = json.loads(ready)
        with lab.agent(128):
            subjects = {}
            for person in ("jo", "mira"):
                lab.tn("persona", "create", person)
                subjects[person] = lab.tn("network", "enroll", person, "--network", "home")["subject"]
            lab.tn("persona", "use", "mira", "--network", "home")
            for name, schema in (("notes", "personal/note/1"), ("tn-publications", "tn/publication/1"),
                                 ("tn-works", "tn/work/post/1")):
                lab.tn("collection", "create", name, "--schema", schema)
            reading = lab.tn("private", "create", "reading")["collection"]
            lab.tn("collections")
            lab.tn("channel", "create", "water", "--directory", services["directory"],
                   "--member", subjects["jo"])
        with lab.agent(4096, "--desktop", "--publications", "--channels", "--files",
                       "--reading-collection", reading, "--idle-seconds", "86400"):
            for action in ("bind", "use"):
                lab.tn("program", "--network", "home", action, "tn-app", "mira")
            command = [bins / "tn-app", "--playground", "--network", "home",
                       "--supplier", services["supplier"]]
            yield command, lab.env


def main():
    parser = argparse.ArgumentParser(prog="./desktop", description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--gui", action="store_true", help="open a GTK 4 window (default with a display)")
    modes.add_argument("--tui", action="store_true", help="use the current terminal")
    modes.add_argument("--line", action="store_true", help="read one trusted command per line")
    modes.add_argument("--build-only", action="store_true", help="warm the offline build and check packages")
    args = parser.parse_args()
    if args.tui and not (sys.stdin.isatty() and sys.stdout.isatty()):
        parser.error("--tui needs an interactive terminal")
    os.umask(0o077)
    for key in list(os.environ):
        if key.startswith("TN_"):
            del os.environ[key]
    with tempfile.TemporaryDirectory(prefix="tn-desk-", dir="/tmp") as work:
        root = Path(work)
        bins = root / "bin"
        install.install(bins, ROOT / "target/tn-linux", "display", participant=True, playground=True)
        if args.build_only:
            print("Ready to open", ", ".join(MANAGERS.get(app, app) for app in packages(bins)))
            return
        print("Starting a temporary desktop as Mira. Closing it discards all changes.\n"
              "Sample permissions are automatic. Open Observer to review activity. Use test data only.",
              flush=True)
        with session(root, bins) as (cmd, env):
            if args.line:
                cmd.append("--line")
            elif args.tui:
                cmd.append("--tui")
            elif args.gui:
                cmd.append("--gui")
            elif env.get("WAYLAND_DISPLAY") or env.get("DISPLAY"):
                probe = "import gi; gi.require_version('Gtk', '4.0'); from gi.repository import Gtk"
                if subprocess.run(["/usr/bin/python3", "-I", "-B", "-c", probe],
                                  stderr=subprocess.DEVNULL).returncode == 0:
                    cmd.append("--gui")
                else:
                    print("GTK 4 or PyGObject unavailable. Using the terminal.", file=sys.stderr)
            subprocess.run(cmd, cwd=root, env=env, check=True)


if __name__ == "__main__":
    def stop(*_):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, stop)
    try:
        main()
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, subprocess.SubprocessError) as error:
        sys.exit(f"Desktop failed. {error}")
