"""Install new signed guests into a disposable copy of the frozen host."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from desktop_lab import BIN, ROOT, require_offline
from errand import trial as errand
from print_check import Transcript
from presentation import Window

sys.path.insert(0, str(ROOT / "runtime/tn-app/tests"))
from terminal import Terminal

HERE = Path(__file__).resolve().parent
THEME = ROOT / "runtime/tn-app/themes/chestnut.json"
SEEDS = HERE / "seeds/seeds.tnapp"
HASH = "5723f92031db3c5afbdd5cdef0032f5ff3e126f132441ed98418e3fb03377c58"


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def installation(root):
    directory = root / "bin"
    directory.mkdir()
    for name in ("tn-app", "tn-worker", "admissions.json"):
        shutil.copy(BIN / name, directory)
    shutil.copytree(BIN / "packages", directory / "packages")
    host = directory / "tn-app"
    assert digest(SEEDS) == HASH
    for path in (host, directory / "tn-worker", THEME, SEEDS):
        print(path.name, digest(path), flush=True)
    subprocess.run([host, "releases", "approve", SEEDS, HASH, "application"], check=True)
    subprocess.run([host, "releases", "install", SEEDS], check=True)
    assert digest(directory / "packages/seeds.tnapp") == HASH
    return host


def run(root, renderer=Transcript):
    host = installation(root)
    profile = root / "profile"
    styling = json.loads(THEME.read_bytes())

    class Private(renderer):
        def __init__(self, shortcut, *args):
            self.shortcut = shortcut
            self.interrupt = False
            self.proc = subprocess.Popen(
                [host, "--profile", profile, "--shortcut", shortcut, "--view-stream", *args],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    with Private("Seeds", "--theme", THEME) as desk:
        assert desk.view["release_digest"] == HASH and desk.view["preview"]
        assert desk.view["theme"] == styling
        desk.contains("Total packets 14")
        desk.change(100, "kale")
        assert "Basil" not in str(desk.view["controls"])
        desk.button("Kale (5)")
        desk.change(101, "8")
        before = desk.view
        desk.send("theme-save")
        assert not desk.view["preview"] and desk.view["theme"] == styling
        assert before["controls"] == desk.view["controls"]
        desk.button("Save locally")
        desk.contains("Saved Kale")
        desk.contains("Total packets 17")
    with Private("Notes") as notes:
        assert notes.view["theme"] == styling
        notes.change(7, "Friday")
    with Private("Seeds") as desk:
        desk.button("Kale (8)")
        desk.change(101, "10000")
        desk.button("Save locally")
        desk.contains("Enter a whole number")
        desk.button("Cancel")
        desk.contains("Total packets 17")
    # Use only the host's startup option, with the selected Home unavailable.
    subprocess.run([host, "--line", "--profile", profile, "--home", "none", "--theme", "reset"],
                   input="quit\n", text=True, stdout=subprocess.DEVNULL, check=True)
    with Private("Notes") as notes:
        assert not notes.view["theme"]["compact"] and notes.view["theme"]["size"] == 18
        notes.contains("Friday")
    with Private("Seeds") as desk:
        desk.contains("Kale (8)")
        desk.contains("Total packets 17")
    errand.check(root, host, Private)
    if renderer is Transcript:
        errand.keyboard(host, Terminal)
    assert digest(host) == digest(BIN / "tn-app")
    assert digest(host.parent / "tn-worker") == digest(BIN / "tn-worker")
    print(renderer.__name__, "restored Seeds and Notes after theme reset without Home", flush=True)
    return host


def terminal(host):
    profile = host.parent.parent / "terminal"
    args = [host, "--profile", profile, "--shortcut", "Seeds"]
    with Terminal(*args, "--theme", THEME) as tty:
        tty.frame(None, "Seeds")
        tty.frame(b"\r", "Total packets 14")
        for c in b"kale":
            tty.frame(bytes([c]))
        tty.frame(b"\t", "Clear search")
        tty.frame(b"\t", "Kale (5)")
        tty.frame(b"\r", "Packets")
        tty.frame(b"\x15")
        tty.frame(b"8")
        tty.frame(b"\t", "Save locally")
        tty.frame(b"\r", "Total packets 17")
        tty.exit(b"\x04")
    result = subprocess.run([*args, "--line"], input="enter\nquit\n", text=True,
                            capture_output=True, check=True)
    assert "Kale (8)" in result.stdout and "Total packets 17" in result.stdout
    print("Keyboard search, edit and local save reopened in line mode")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as tmp:
        if sys.argv[1:] == ["--model"]:
            from chromium import model
            with model() as call:
                class Model(Window):
                    def read(self):
                        super().read()
                        assert call("show", dict(self.view, ticket=str(self.view["ticket"]))) is None

                    def send(self, action, **fields):
                        result = call("exercise", dict(action=action, **fields))
                        assert result == dict(ticket=str(self.view["ticket"]), action=action, **fields)
                        super().send(action, **fields)

                run(Path(tmp), Model)
        else:
            terminal(run(Path(tmp)))
