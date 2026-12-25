"""Compare the published sample with signed Notes on a disposable installation."""
from hashlib import sha256
import json

from desktop_lab import PACKAGES, ROOT

FIXTURE = ROOT / "guest-kit/compat/a2ui/notes/native.json"
DRAFT = "Meet at the mill.\nBring café."


def check(app, window):
    release = sha256((PACKAGES / "notes.tnapp").read_bytes()).hexdigest()
    assert not app.tn("ls", "notes")["records"]
    with window(app, "mira", "Notes", profile="sample") as notes:
        def controls():
            assert notes.view["kind"] == "form" and notes.view["release_digest"] == release
            assert notes.view["language"] == "en" and notes.view["direction"] == "ltr"
            return notes.view["controls"]

        sample = {"release_digest": release, "max_edit_bytes": notes.view["max_edit_bytes"],
                  "initial": controls()}
        old = notes.view["ticket"]
        notes.change(7, DRAFT)
        sample["edited"] = controls()
        notes.send("activate", ticket=old, id=9)
        assert controls() == sample["edited"]
        current = notes.view["ticket"]
        notes.send("activate", id=9)
        notes.contains("Create text once?")
        prompt = notes.view["rows"]
        assert r'"Meet at the mill.\nBring caf\u{e9}."' in notes.view["rows"]
        notes.decide(False)
        sample["denied"] = controls()
        notes.send("activate", ticket=current, id=9)
        assert controls() == sample["denied"]
    assert not app.tn("ls", "notes")["records"]
    assert sample == json.loads(FIXTURE.read_bytes()), sample
    print("Signed Notes matched the sample before and after editing and refusal. Stale saves left no records.")
    return prompt
