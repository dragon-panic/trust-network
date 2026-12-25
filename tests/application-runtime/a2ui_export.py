"""Compare signed guest exports with native controls, reviews and service records."""
from hashlib import sha256
import json
from pathlib import Path
import sys

import a2ui_notes
from desktop_lab import PACKAGES, ROOT

sys.path.insert(0, str(ROOT / "guest-kit/compat/a2ui"))
from consumer import Consumer, load


def compare_example(sample, window, action):
    # Only the surface name is private to the current instance.
    initial = sample["initial"]
    initial["createSurface"]["surfaceId"] = window.form.surface
    sample["action"]["action"]["surfaceId"] = window.form.surface
    assert initial == window.view["a2ui"]
    assert sample["action"] == action


def signed_notes(app, window, prompt):
    sample = json.loads(a2ui_notes.FIXTURE.read_bytes())
    with window(app, "mira", "Notes", profile="export") as notes:
        assert notes.view["release_digest"] == sample["release_digest"]
        assert notes.form.controls == sample["initial"]
        field, = notes.form.fields.values()
        save = notes.form.button("Save note")
        message = notes.form.event(save, {field: a2ui_notes.DRAFT})
        compare_example(load("notes/trace.json"), notes, message)

        # Wrong source or a hidden context value must fail before even one edit.
        for changed in (dict(sourceComponentId=field), dict(surfaceId="elsewhere"),
                        dict(context={}), dict(context=message["action"]["context"] | {"extra": "x"})):
            notes.exchange(message | {"action": message["action"] | changed})
            assert notes.form.controls == sample["initial"]
        stale = notes.view["ticket"]
        notes.exchange(message)
        # The edit adds Unsaved changes. Require a new click on the new view.
        assert notes.form.controls == sample["edited"]
        notes.exchange(message, stale)
        assert notes.form.controls == sample["edited"]
        notes.exchange(notes.form.event(save))
        assert notes.view["kind"] == "review" and notes.view["rows"] == prompt
        notes.exchange(message)
        assert notes.view["kind"] == "review" and notes.view["rows"] == prompt
        notes.decide(False)
        assert notes.form.controls == sample["denied"]
        assert not app.tn("ls", "notes")["records"]

        ticket = notes.view["ticket"]
        retry = notes.form.event(save)
        notes.exchange(retry)
        assert notes.view["kind"] == "review" and notes.view["rows"] == prompt
        notes.decide()
        accepted = notes.form.controls
        notes.exchange(retry, ticket)
        assert notes.form.controls == accepted
    record, = app.tn("ls", "notes")["records"]
    assert record["revision"] == 1
    assert app.tn("get", "notes/" + record["key"])["value"] == a2ui_notes.DRAFT
    print("A2UI Notes matched the native approval, retained a refused draft and wrote once.")


def signed_publisher(app, home, native, window):
    fixture = json.loads(Path(__file__).with_name("publisher-composer.json").read_bytes())
    post = fixture["proposal"]["Editions"]["Work"]["source"]["Text"]
    with native(app, "mira", "Publisher") as publisher:
        publisher.button("Personal feed")
        publisher.decide()
        publisher.decide()
        assert publisher.view["controls"] == fixture["controls"], publisher.view
        publisher.change(publisher.view["public_draft"], post)
        publisher.send("activate", id=publisher.view["public_action"])
        publisher.contains("Posted to your feed.")
        completed = publisher.view["controls"]
    first, = app.tn("publication", "public", home)["document"]["entries"]

    with window(app, "mira", "Publisher") as publisher:
        release = sha256((PACKAGES / "publisher.tnapp").read_bytes()).hexdigest()
        assert publisher.view["release_digest"] == release
        form = publisher.form
        assert form.controls == fixture["controls"]
        group = form.public
        assert group["destination"] == "home"
        assert group["actionId"] == f'c{publisher.view["public_action"]}'
        assert group["draftId"] == f'c{publisher.view["public_draft"]}'
        ticket = publisher.view["ticket"]
        event = form.event(group["actionId"], {group["draftId"]: post})
        compare_example(load("publisher.json"), publisher, event)
        publisher.exchange(event)
        assert publisher.form.controls == completed
        publisher.exchange(event, ticket)
        assert publisher.form.controls == completed
    works = app.tn("ls", "tn-works")["records"]
    assert len(works) == 2 and all(work["revision"] == 1 for work in works)
    second, prior = app.tn("publication", "public", home)["document"]["entries"]
    assert prior == first and first != second
    # Resolve both entries through the ordinary reader, independent of the writer.
    for number in (1, 2):
        with native(app, "jo", "Reader", profile=f"read-{number}") as reader:
            reader.change(100, home)
            reader.button("Read public edition or work")
            reader.decide()
            reader.button(f"Open post {number}")
            reader.decide()
            reader.decide()
            reader.contains(post.splitlines()[0])
            reader.contains(post.splitlines()[1])
    print("A2UI and native Publisher posted the same complete text once per click.")


def check(app, home, reading, window):
    class Export(window):
        stream = "--a2ui-stream"

        def read(self):
            super().read()
            self.form = None
            if self.view["kind"] == "form":
                self.form = Consumer(self.view["a2ui"])
                assert self.form.controls == self.view["controls"], self.view
            else:
                assert "a2ui" not in self.view

        def exchange(self, message, ticket=None):
            self.send("a2ui", ticket=ticket, value=json.dumps(message, ensure_ascii=False))

    prompt = a2ui_notes.check(app, window)
    signed_notes(app, Export, prompt)
    signed_publisher(app, home, window, Export)
    measure(app, window)


def measure(app, window):
    """Compare the same signed edit turn with and without the extra projection."""
    from statistics import median
    from time import perf_counter_ns

    def size(message):
        return len(json.dumps(message, separators=(",", ":"), ensure_ascii=False).encode())

    class Projected(window):
        stream = "--a2ui-stream"

    for name in ("Notes", "Publisher"):
        for driver in (window, Projected):
            with driver(app, "mira", name) as desk:
                field, = [c["Multiline"]["id"] for c in desk.view["controls"] if "Multiline" in c]
                desk.change(field, "Warm up")
                samples = []
                for index in range(30):
                    value = f"Café at the mill.\nItem {index:02}"
                    start = perf_counter_ns()
                    desk.change(field, value)
                    samples.append((perf_counter_ns() - start) / 1e6)
                status = Path(f"/proc/{desk.proc.pid}/status").read_text()
                peak = int(status.split("VmHWM:")[1].split()[0])
                view = desk.view
                print("Edit sample", name, driver.stream, "package", (PACKAGES / (name.lower() + ".tnapp")).stat().st_size,
                      "controls", size(view["controls"]), "projection", size(view["a2ui"]) if "a2ui" in view else 0,
                      "frame", size(view) + 1, "peak KiB", peak, "median ms", round(median(samples), 3))
