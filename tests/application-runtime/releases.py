"""Install, replace and withdraw an independently built editor without a rebuild."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "experiments/local-applications"))
from sign import package
sys.path.insert(0, str(HERE.parents[1] / "applications/tn-app/tests"))
from terminal import Terminal

LETTER = "a700f44101a5294c1f9676da030989d68622437c9eea059cc4e3967c49be345b"


def test(home):
    host = home / "tn-app"
    worker = home / "tn-worker"
    packages = home / "packages"
    inputs = home.parent / "inbox"
    profile = home.parent / "profile"

    def binaries():
        return [sha256(path.read_bytes()).hexdigest() for path in (host, worker)]

    def release(*args, ok=True):
        reply = subprocess.run([host, "releases", *args], cwd=home.parent, env={},
                               capture_output=True, text=True, timeout=6)
        assert (reply.returncode == 0) == ok, reply
        return reply.stdout

    def desktop(events):
        result = subprocess.run([host, "--demo", "--packages", packages, "--library", "--line",
                                 "--profile", profile], input="\n".join(events + ["quit", ""]),
                                capture_output=True, text=True, check=True, timeout=12)
        return result.stdout

    def private(*events):
        result = subprocess.run([host, "--shortcut", "Letter", "--line",
                                 "--profile", home.parent / "private"], env={},
                                input="\n".join(["enter", *events, "quit", ""]),
                                capture_output=True, text=True, check=True, timeout=15)
        assert "Letter (" in result.stdout
        return result.stdout

    def admits(data, allowed):
        response = subprocess.run([worker, "--load"], cwd=home.parent, env={},
                                  input=struct.pack("<I", len(data)) + data,
                                  capture_output=True, timeout=6)
        assert response.stdout == (b"TNR2TNA1" if allowed else b"TNR2"), response
        assert response.returncode == (0 if allowed else 1)

    before = binaries()
    assert "Browse recordings" in release("preview", packages / "player.tnapp")
    assert "Browse screenings" in release("preview", packages / "screenings.tnapp")
    letter = HERE / "letter.tnapp"
    data = letter.read_bytes()
    assert sha256(data).hexdigest() == LETTER
    raw = data[68 + int.from_bytes(data[64:68], "little"):]
    assert json.loads(release("inspect", letter))["sha256"] == LETTER
    release("receive", letter, "0" * 64, inputs, ok=False)
    assert not inputs.exists()
    release("receive", letter, LETTER, inputs)
    for command in ["install", "preview"]:
        release(command, inputs, ok=False)
    assert "Letter" not in release("list")
    admits(data, False)
    release("approve", inputs, "0" * 64, "application", ok=False)
    release("approve", inputs, LETTER, "application")
    assert "Letter" not in release("list")
    assert "Letter (0 lines)" in release("preview", inputs)
    release("install", inputs)
    admits(data, True)
    admits(raw, False)
    for offset in [0, 72, -1]:
        altered = bytearray(data)
        altered[offset] ^= 1
        inputs.write_bytes(altered)
        release("install", inputs, ok=False)
        admits(altered, False)
    # The same public test key can sign a different declaration over the very
    # same reviewed code. Neither host nor worker may inherit that approval.
    version = package(raw, "Letter", interface="tn:host-trial@0.7.0", world="sandbox",
                      state="private-2", release="1.0.1", features=[], optional=["text"],
                      offers=[["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]])
    inputs.write_bytes(version)
    release("install", inputs, ok=False)
    admits(version, False)

    hidden = home.parent / "hidden"
    worker.rename(hidden)
    assert "Letter" in release("list")
    hidden.rename(worker)
    launch = ["enter", "next", "enter", "next", "enter", "activate 1"]
    choose = launch + ["next"] * 7 + ["enter"]
    edit = desktop(choose + ["change 7 Invitation", "activate 9", "yes", "activate 10", "yes",
                             "activate 5", "yes"])
    assert "Letter (1 lines): Invitation" in edit and "Reference returned" in edit
    assert "list=0 read=1 write=1" in edit
    remembered = desktop(launch)
    assert "Letter (0 lines)" in remembered and "Open with" not in remembered
    assert "list=0 read=0 write=0" in remembered

    assert "Orchard draft" in private("change 7 Orchard draft")
    assert "Orchard draft" in private()

    # A menu selection and a draft each refer to the exact package seen.
    with Terminal(host, "--demo", "--packages", packages, "--library") as terminal:
        terminal.frame(None, "Sidebar")
        terminal.frame(b"\r", "> Resources")
        terminal.frame(b"\t", "> Applications")

        def open_letter():
            terminal.frame(b"\r", "> Notes")
            terminal.frame(b"\x1b[A", "> Letter")
            return terminal.frame(b"\r", "Letter (")

        assert "0 lines" in open_letter()
        for key in b"private draft":
            terminal.frame(bytes([key]), "Letter (1 lines)")
        terminal.frame(b"\x1b", "> Letter")
        release("approve", inputs, sha256(version).hexdigest(), "application")
        assert "Letter" not in release("list")
        admits(data, False)
        release("install", inputs)
        terminal.frame(b"\r", "Package or restricted worker unavailable")
        terminal.frame(b"\x1b[12~", "> Applications")
        assert "private draft" not in open_letter()
        assert "Orchard draft" not in private()
        assert "New edition" in private("change 7 New edition")
        terminal.frame(b"\x1b", "> Letter")
        release("approve", letter, LETTER, "application")
        release("install", letter)
        terminal.frame(b"\x1b[12~", "> Applications")
        assert "private draft" in open_letter()
        previous = private()
        assert "Orchard draft" in previous and "New edition" not in previous
        terminal.exit(b"\x04")
    release("approve", inputs, sha256(version).hexdigest(), "application")
    release("install", inputs)
    admits(version, True)
    assert "New edition" in private()
    assert "Handler changed" in desktop(launch)
    release("remove", "Letter")
    admits(version, False)
    assert "Letter" not in release("list") and not (packages / "letter.tnapp").exists()
    assert "Handler changed" in desktop(launch)
    for name in ("Sidebar","Shortcuts"):
        release("remove", name)
    recovered = desktop(["host", "next", "next", "next", "next", "next", "enter",
                         "enter", "next", "enter", "enter", "change 7 Recovered"])
    assert "No Home" in recovered and "Text: Recovered" in recovered
    assert binaries() == before
    print("Letter received, denied, approved, previewed, installed, used, updated and removed")
    print("Same binaries, zero reads from remembered choice, recovery without either Home")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(shutil.copytree(sys.argv[1], Path(tmp) / "installation")))
