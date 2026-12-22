"""Check the portable publication proposals at the restricted worker boundary."""
import json
from pathlib import Path
import struct
import subprocess
import sys

from player import frame, FIXTURES


def run(home, app, features, events, state=None, packages=FIXTURES):
    data = (packages / (app + ".tnapp")).read_bytes()
    state = state or []
    with subprocess.Popen([home / "tn-worker", "--load"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, env={}) as child:
        try:
            assert child.stdout.read(4) == b"TNR2"
            child.stdin.write(frame(data))
            child.stdin.flush()
            assert child.stdout.read(4) == b"TNA1"
            start = dict(Open=dict(request=None, available=features, shortcuts=[]))
            for event in [start, *events]:
                child.stdin.write(frame(json.dumps([state, event]).encode()))
                child.stdin.flush()
                header = child.stdout.read(4)
                assert header, (app, event, len(state))
                size, = struct.unpack("<I", header)
                assert 0 < size <= 256 * 1024
                view = json.loads(child.stdout.read(size))["Ok"]
                state = view["state"]
                assert len(state) <= 16384 and len(view["controls"]) <= 64
                assert not view["proposal"] or "Activate" in event
                yield view
            child.stdin.close()
            assert child.wait(timeout=3) == 0
        finally:
            if child.poll() is None:
                child.kill()


def check(home):
    fixture = json.loads((FIXTURES.parents[2] / "interop/publications.json").read_bytes())
    address = fixture["home"]
    activate = lambda n: dict(Activate=n)
    change = lambda n, value: dict(Change=[n, value])
    denied = dict(Reply=dict(Refused="Denied"))
    features = ["Intents", "Text", "Editions"]
    for form, variant in (("feed", "Feed"), ("single", "Single"), ("set", "Set"),
                          ("ordered_list", "OrderedList")):
        events = [change(102, form), change(103, "Harvest"), change(109, address)]
        count = 1 if form == "single" else 9
        for i in range(count):
            events.extend([change(105, f"fruit-{i}"), activate(3)])
        events.extend([activate(6), denied, activate(6)])
        turns = list(run(home, "publisher", features, events))
        assert turns[-3]["proposal"] == turns[-1]["proposal"]
        proposal = turns[-1]["proposal"]["Editions"]["Submit"]
        assert proposal["form"] == variant
        assert [e["id"] for e in proposal["entries"]] == [f"fruit-{i}" for i in range(count)]
        assert all(e["references"][0]["target"] == {"Address": address} for e in proposal["entries"])
    events = [activate(2), dict(Reply=dict(Completed=dict(token=2**63+1, schema="tn/sealed-file"))),
              activate(6)]
    last = list(run(home, "publisher", features, events))[-1]
    assert last["proposal"]["Editions"]["Submit"]["entries"][0]["references"][0]["target"][
        "Selected"]["token"] == 2**63+1
    restored = list(run(home, "publisher", features, [activate(6)], last["state"]))[-1]
    assert not restored["proposal"] and "expired selection" in str(restored["controls"])
    events = [change(116, "Meet at noon"), activate(14), denied, activate(14),
              dict(Reply=dict(Work=dict(entry_id="entry-1", name="item", address=address,
                                        revision=1, status="Work accepted"))), activate(6)]
    turns = list(run(home, "publisher", features, events))
    work = turns[-3]["proposal"]["Editions"]["Work"]
    assert work == turns[-5]["proposal"]["Editions"]["Work"]
    assert work["source"] == dict(Text="Meet at noon") and work["publish"] == 0
    citation = turns[-1]["proposal"]["Editions"]["Submit"]["entries"][0]["references"][0]
    assert citation["target"] == dict(Address=address) and not citation["following"]
    item = dict(token=2**63 + 7, schema="tn/sealed-file")
    events = [activate(2), dict(Reply=dict(Completed=item)), activate(17), denied, activate(16)]
    turns = list(run(home, "publisher", features, events))
    for turn, source in ((turns[-3], "Rendition"), (turns[-1], "Selected")):
        work = turn["proposal"]["Editions"]["Work"]
        assert work["source"] == {source: item} and work["publish"] is None
    events = [change(100, address), activate(2), denied, activate(2),
              dict(Reply=dict(Content="x"*768))]
    for reader in ["reader", "gazette"]:
        turns = list(run(home, reader, ["Reading"], events))
        assert turns[-4]["proposal"] == turns[-2]["proposal"]
        assert turns[-2]["proposal"]["Reading"]["Public"]["address"] == address
        choices = [dict(id=i, label="track") for i in range(3, 11)]
        opened = dict(Reply=dict(Edition=["x" * 768, choices]))
        turns = list(run(home, reader, ["Reading"], [activate(2), opened, activate(1003), denied, activate(14)]))
        assert turns[-3]["proposal"]["Reading"] == dict(OpenReference=3)
        assert turns[-1]["proposal"]["Reading"] == "ReturnToList"
        assert "track" not in str(turns[-2]["controls"])
    print("All four forms, nine references, one-use selections and both readers passed")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
