"""Local defaults and a disposable library. No service credentials."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile

app = Path(sys.argv[1]).resolve() / "tn-app"
packages = Path(__file__).resolve().parents[2] / "applications/guest-kit/fixtures"


def session(profile, events):
    result = subprocess.run(
        [app, "--demo", "--packages", packages, "--profile", profile,
         "--library", "--line"], input=events + "quit\n", text=True,
        capture_output=True, check=True, timeout=15)
    return result.stdout


with tempfile.TemporaryDirectory() as profile:
    edit = "enter\nenter\nenter\nyes\nenter\n"
    text = session(profile, edit + "next\nenter\nactivate 8\nno\nactivate 8\nyes\n"
                   "back\nnext\nenter\nactivate 8\nno\n")
    assert text.count("Read text item 1 revision 1 once?") == 2
    assert text.count("Read text item 2 revision 1 once?") == 1
    assert "Text: Friday at six" in text and "Text: Sunday rehearsal" not in text
    path = Path(profile) / "desktop-v1.json"
    saved = path.read_text()
    assert "Friday" not in saved and "read" not in saved
    assert "Open with" not in session(profile, edit)
    assert "Open with" in session(profile, "enter\nenter\nenter\nyes\nopen-with\n")
    assert "Open with" in session(profile, "host\nenter\nnext\nenter\nenter\nenter\nyes\nenter\n")
    assert "Open with" in session(profile, "next\nnext\n" + edit)
    prefs = json.loads(saved)
    prefs["defaults"][0]["handler"]["digest"][0] ^= 1
    path.write_text(json.dumps(prefs))
    assert "Handler changed" in session(profile, edit)
    path.write_text(saved)
    assert "Always ask" in session(profile, "host\nnext\nenter\nenter\n")
    assert "Open with" in session(profile, edit)
    session(profile, "host\nnext\nnext\nnext\nnext\nenter\nnext\nenter\n")
    assert "Go to Personal" in session(profile, "")
print("Scoped defaults, edit override, changed release, Home and one-use permissions passed")
