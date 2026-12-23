"""Drive real signed forms with scripted replies. No files, supplier or clock in the guest."""
import json
from pathlib import Path
import sys

from publications import run


def activate(n):
    return {"Activate": n}


def edit(n, text):
    return {"Change": [n, text]}


def presentation_traces(home):
    # The recorded replies are inputs. Compare every resulting proposal, including
    # silence on an edit or refusal. Never route by visible text.
    cases = json.loads(Path(__file__).with_name("presentation-traces.json").read_bytes())
    for name, case in cases.items():
        events, expected = zip(*case["turns"])
        frames = list(run(home, name, case["features"], events, packages=home / "packages",
                          shortcuts=case.get("shortcuts", [])))
        assert [f["proposal"] for f in frames] == [None, *expected], name
        for before, event in zip(frames[:-1], events, strict=True):
            if "Activate" in event:
                assert any(c.get("Button", [None])[0] == event["Activate"]
                           for c in before["controls"]), (name, event)
        fields = {str(field["id"]): field["value"] for c in frames[-1]["controls"]
                  for kind, field in c.items() if kind in ("TextField", "Multiline")}
        for key, value in case.get("retained", {}).items():
            assert fields[key] == value, name
    print("Presentation traces matched for", ", ".join(cases))


def check(home):
    presentation_traces(home)

    def turns(name, features, events):
        return list(run(home, name, features, events, packages=home / "packages"))

    quote = dict(part=7, unit=41, valid_from=100, valid_until=200, revision=1, digest="a"*64)
    events = [edit(101, "3"), activate(1), dict(Reply=dict(Price=quote)),
              activate(2), dict(Reply=dict(Refused="Indeterminate")), edit(100, "8"),
              activate(6), dict(Reply=dict(Stock=[7, 12])), edit(102, str(2**64 - 1))]
    frames = turns("panels", ["Prices", "Orders"], events)
    assert [frame["proposal"] for frame in frames if frame["proposal"]] == [
        {"Price": 7}, {"Order": {"Stock": 7}}, {"Order": "Reconcile"}]
    assert {"Label": "Total 123 credits"} in frames[3]["controls"]
    assert "Indeterminate" in str(frames[5]["controls"])
    assert "Catalog r1" not in str(frames[6]["controls"])
    assert "Current part differs" in "".join(c.get("Label", "") for c in frames[8]["controls"])
    assert "sufficient" not in str(frames[8]["controls"])
    assert "within range" in str(frames[-1]["controls"])

    # Check the query shape and absence of a follow-up on refusal. The order
    # journal and supplier balances have separate service tests.
    for button, operation in [(3, {"Reserve": 7}), (4, "Cancel"), (5, "Purchase")]:
        frames = turns("panels", ["Orders"], [activate(button), dict(Reply=dict(Refused="Denied"))])
        assert frames[1]["proposal"] == {"Order": operation}
        assert "Denied" in str(frames[2]["controls"]) and not frames[2]["proposal"]

    image = dict(Reply=dict(Image=dict(width=8, height=6, prior=None)))
    for name, changes, rect in [
            ("crop", [edit(10, "5 4 10 10")], (5, 4, 3, 2)),
            ("square", [], (1, 0, 6, 6))]:
        frames = turns(name, ["Images", "Recipes"], [
            activate(1), image, *changes, activate(2), dict(Reply=dict(Refused="Denied"))])
        assert frames[1]["proposal"] == {"Image": "Select"}
        rectangle = dict(zip(("left", "top", "width", "height"), rect))
        assert frames[-2]["proposal"] == {"Image": {"Preview": rectangle}}
        assert all("Save recipe" not in str(frame["controls"]) for frame in frames)
    print("Private edits, price pin, late stock, bounded preview and refusal passed")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
