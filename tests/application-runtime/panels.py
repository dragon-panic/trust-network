"""Inject only verified counts from the acceptance harness into installed Panels."""
import json
from pathlib import Path
import sys

from publications import run


def evaluate(home, fields):
    part, count = fields["part"], fields["available"]
    edits = [dict(Change=[i, str(fields[name])])
             for i, name in enumerate(("part", "quantity", "unit"), 100)]
    events = edits.copy()
    if fields["inquire"]:
        events.append(dict(Activate=2))
    if count is not None:
        events.extend([dict(Activate=6), dict(Reply=dict(Stock=[part, count]))])
    frames = list(run(home, "panels", ["Orders", "Prices"], events, packages=home / "packages"))
    assert all(frame["proposal"] is None for frame in frames[:4])
    lookup = frames[4]["proposal"]["Order"]["Stock"] if fields["inquire"] else None
    labels = [c["Label"] for c in frames[-1]["controls"] if "Label" in c]
    total, = [int(s.split()[1]) for s in labels if s.startswith("Total ")]
    enough = None
    if count is not None:
        assert frames[-2]["proposal"]["Order"] == "Reconcile"
        available, = [s for s in labels if s.startswith(f"Available {count} sufficient ")]
        enough = json.loads(available.split()[-1])
    return dict(total=total, lookup=lookup, sufficient=enough)


if __name__ == "__main__":
    print(json.dumps([evaluate(Path(sys.argv[1]), f) for f in json.load(sys.stdin)]))
