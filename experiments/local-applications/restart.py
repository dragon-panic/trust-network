"""Interrupt a real IDS save. Run with the installed IPC launcher."""
import os
from hashlib import sha256
from pathlib import Path
import shutil
import subprocess
import tempfile

from desktop_lab import BIN, HERE, ROOT, Installation, install, require_offline, serve

RECONCILE = ["host", *(["next"] * 7), "enter"]
EDIT = ["next", "enter", "activate 1", "yes", "activate 2", "enter"]


def trial(root):
    app = Installation(root, BIN)
    other = Installation(root / "second", BIN)
    other.root.mkdir()
    for site, name in [(app, "home"), (other, "second")]:
        site.tn("init", "--network", name, "--console-stdin", data=site.password * 2)
    shutil.copy(other.home / "networks/second", app.home / "networks/second")
    profile = app.home / "work"

    def run(*events, network="home", interrupt=False, different=False):
        env = dict(app.env)
        if interrupt:
            env["TN_INTERRUPT_AFTER_COMMIT"] = "1"
        flags = ["--network", network] if network else []
        if different:
            flags.append("--different")
        result = subprocess.run(["tn-app", "--packages", HERE.parents[1] / "applications/guest-kit/fixtures",
                                 "--line", "--profile", profile, *flags],
                                env=env, cwd=root, timeout=60, text=True, capture_output=True,
                                input="\n".join([*events, "quit", ""]))
        assert result.returncode == (86 if interrupt else 0), (result.stderr, result.stdout[-2400:])
        assert "Simulation" not in result.stdout
        return result.stdout

    def agent(choice=b""):
        return serve(app, ["tn-agent", "serve", "--desktop"],
                     app.password + choice + b"yes\n" * 120, ["agent", "lock"])

    with serve(app, ["tn", "start"], b"yes\n" * 80, ["stop"]), \
         serve(other, ["tn", "start"], b"yes\n" * 80, ["stop"]):
        with serve(app, ["tn-agent", "serve"], app.password + b"yes\n" * 120, ["agent", "lock"]):
            for name in ("mira", "lee"):
                app.tn("persona", "create", name)
                for network in (["home", "second"] if name == "mira" else ["home"]):
                    app.tn("network", "enroll", name, "--network", network)
                    app.tn("--context", f"{name}@{network}", "collection", "create", "notes",
                           "--schema", "personal/note/1")
            app.tn("persona", "use", "mira", "--network", "home")
            assert not app.tn("collections")["incomplete"]

        with agent(b"remember mira\n"):
            new = ["enter", "enter"]
            secret = "Orchard gates"
            out = run(*new, "change 7 " + secret, "activate 9", "no")
            assert "Denied" in out and not app.tn("ls", "notes")["records"], out
            assert secret in run(*new)
            assert secret not in run(*new, network="second")
            assert secret not in run(*new, network=None)
            assert secret not in run("enter", "next", "enter")
            run(*new, "activate 9", "yes", interrupt=True)
            first, = app.tn("ls", "notes")["records"]
            key = "notes/" + first["key"]
            assert first["revision"] == 1 and app.tn("get", key)["value"] == secret
            out = run(*new, "activate 9", "yes")
            assert "Indeterminate" in out and app.tn("ls", "notes")["records"] == [first], out
            assert "Save confirmed" in (out := run(*RECONCILE)), out
            assert "No unresolved save" in run(*RECONCILE)
            assert app.tn("ls", "notes")["records"] == [first]
            print("Confirmed one signed operation after host loss, zero duplicate writes", flush=True)
            assert secret not in (out := run(*EDIT, "activate 8", "no")), out
            out = run(*EDIT, "activate 8", "yes")
            assert "Text: " + secret in out, out
            run(*EDIT, "change 7 Earlier version", "activate 9", "yes", interrupt=True)
            assert app.tn("get", key)["value"] == "Earlier version"
            path = root / "other.txt"
            path.write_text("Competing edit")
            app.tn("put", key, path, "--schema", "personal/note/1", "--expected", "2")
            assert "Competing revision retained" in (out := run(*RECONCILE)), out
            assert app.tn("get", key)["value"] == "Competing edit"
            assert "No unresolved save" in run(*RECONCILE)
            assert "Earlier version" in run("host", *(["next"] * 8), "enter")
            print("Preserved the later signed revision without resubmission", flush=True)
            for i in range(6):
                address = "notes/" + sha256(str(i).encode()).hexdigest()
                app.tn("put", address, path, "--schema", "personal/note/1", "--expected", "0")
            listed = run("next", "enter", "activate 1", "yes")
            assert listed.count("Edit text ") == 7 and "Competing edit" not in listed, listed

        with agent(b"once lee\n"):
            assert secret not in run(*new, different=True)
            assert secret in run(*new)
        print("Persona, network, offline and editor drafts remained separate", flush=True)


if __name__ == "__main__":
    require_offline()
    if "TN_APP_BIN" not in os.environ:
        install.cargo(BIN.parent, install.LINUX / "worker", "--bin", "tn-worker")
        shutil.copy(BIN.parent / "release/tn-worker", BIN / "tn-worker")
        install.seed_inventory(BIN)
        install.cargo(BIN.parent, ROOT, "-p", "tn-app", "--features", "desktop,test-interrupt",
                      pins={"TN_WORKER_SHA256": install.sha256(BIN / "tn-worker")}, release=False)
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
