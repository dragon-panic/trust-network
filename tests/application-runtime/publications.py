"""Check the portable publication proposals at the restricted worker boundary."""
import json
from pathlib import Path
import struct
import subprocess
import sys

from player import FIXTURES, ROOT, frame


def run(home, app, features, events, state=None, packages=FIXTURES, shortcuts=(), request=None):
    data = (packages / (app + ".tnapp")).read_bytes()
    state = state or []
    with subprocess.Popen([home / "tn-worker", "--load"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, env={}) as child:
        try:
            assert child.stdout.read(4) == b"TNR2"
            child.stdin.write(frame(data))
            child.stdin.flush()
            assert child.stdout.read(4) == b"TNA1"
            start = dict(Open=dict(request=request, available=features, shortcuts=shortcuts))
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
    fixture = json.loads((ROOT / "interop/publications.json").read_bytes())
    address = fixture["home"]
    activate = lambda n: dict(Activate=n)
    change = lambda n, value: dict(Change=[n, value])
    denied = dict(Reply=dict(Refused="Denied"))
    features = ["Intents", "Text", "Editions"]

    def publisher(events, state=None):
        return list(run(home, "publisher", features, events, state))

    def post(view):
        return next(field["value"] for c in view["controls"] for kind, field in c.items()
                    if kind in ("Multiline", "TextField") and field["id"] == 116)

    # Portable replay for renderers. Keep the worker check independent of them.
    composer = json.loads(Path(__file__).with_name("publisher-composer.json").read_bytes())
    ready = dict(Reply=dict(Completed=None))
    choose, setup, refused, _, initial, empty, editor = publisher(
        [activate(25), denied, activate(25), ready, activate(20), activate(22)])
    for view in (choose, refused, publisher([], setup["state"])[0]):
        assert not any("Multiline" in c for c in view["controls"])
        assert dict(Button=[25, "Personal feed"]) in view["controls"]
    assert setup["proposal"] == dict(Editions=dict(SetupFeed="home"))
    assert initial["controls"] == composer["controls"]
    assert initial["bindings"] == composer["bindings"]
    assert not empty["proposal"] and "Write a post first" in str(empty["controls"])
    assert dict(Button=[23, "Back to my feed"]) in editor["controls"]

    draft = "The roses are blooming.\nFriday 🌹"
    assert composer["events"] == [change(116, draft), activate(20)]
    assert composer["reply"] == denied["Reply"]
    accepted = dict(Reply=dict(Work=dict(entry_id="post-1", name="post", address=address,
                                         revision=1, status="Posted to your feed.")))
    turns = publisher([*composer["events"], denied, activate(21),
                       dict(Reply=dict(Address=address)), activate(7), accepted], initial["state"])
    assert turns[0]["controls"] == composer["controls"]
    assert post(turns[1]) == draft and turns[1]["proposal"] is None
    request = turns[2]["proposal"]
    assert request == composer["proposal"] == dict(Editions=dict(Work=dict(
        destination="home", entry_id="", name="post", source=dict(Text=draft), expected=0, publish=0)))
    assert dict(Status=composer["status"]) in turns[3]["controls"]
    assert post(turns[3]) == draft
    resumed = publisher([activate(7), accepted], turns[2]["state"])
    assert post(resumed[0]) == post(resumed[-1]) == draft
    assert turns[4]["proposal"] == dict(Editions=dict(Disclose="home-link"))
    link, = [c["Address"] for c in turns[5]["controls"] if "Address" in c]
    assert link == dict(id=24, label="Feed link", value=address) and post(turns[5]) == draft
    assert not any("Address" in c for c in turns[7]["controls"])
    plain = publisher([activate(21), dict(Reply=dict(Content=address))], initial["state"])[-1]
    assert dict(Status=address) in plain["controls"]
    assert not any("Address" in c for c in plain["controls"])
    copied = link["value"]
    _, pasted, opened = run(home, "reader", ["Reading"], [change(100, copied), activate(2)])
    assert pasted["proposal"] is None and pasted["controls"][0]["TextField"]["value"] == address
    assert opened["proposal"]["Reading"]["Public"]["address"] == address
    assert turns[6]["proposal"] == dict(Editions="Reconcile")
    assert post(turns[7]) == draft
    turns = publisher([activate(22), change(116, "Separate draft"), activate(23),
                       activate(20), accepted, activate(22)], turns[-1]["state"])
    assert post(turns[0]) == post(turns[3]) == draft
    assert post(turns[1]) == "" and turns[4]["proposal"] == request
    assert post(turns[5]) == "" and "Posted to your feed." in str(turns[5]["controls"])
    assert post(turns[6]) == "Separate draft"
    assert not any("Remove " in str(c) for c in turns[6]["controls"])
    again = publisher([activate(23), change(116, "A new post"), activate(20),
                       dict(Reply=dict(Content="Feed unavailable"))], turns[6]["state"])
    assert post(again[0]) == "Separate draft" and post(again[1]) == ""
    assert post(again[-1]) == "A new post"

    # Select a destination before editing. Local switches neither propose
    # another setup nor transfer a draft from a different feed.
    invalid = ["", "Personal FEED", "_hidden", "a/b", "a"*41, "other\nname"]
    turns = publisher([event for name in invalid for event in (change(118, name), activate(26))])
    assert all(not t["proposal"] for t in turns)
    setup = publisher([activate(27), change(118, "  The orchard  "), activate(26),
                       denied, activate(26), ready], again[-1]["state"])
    assert setup[3]["proposal"] == setup[5]["proposal"] == dict(Editions=dict(SetupFeed="feed:The orchard"))
    assert post(setup[-1]) == ""
    named = publisher([change(116, "Another post"), activate(20), denied, activate(21),
                       denied, activate(27), activate(25), activate(27), activate(30)], setup[-1]["state"])
    assert named[2]["proposal"]["Editions"]["Work"]["destination"] == "feed:The orchard"
    assert named[4]["proposal"] == dict(Editions=dict(Disclose="feed-link:The orchard"))
    assert post(named[7]) == "A new post"
    assert post(named[-1]) == "Another post"
    assert not any(t["proposal"] for t in named[6:])
    repeated = publisher([activate(27), change(118, "The orchard"), activate(26)], named[-1]["state"])
    assert not repeated[-1]["proposal"] and "already here" in str(repeated[-1]["controls"])
    events = [activate(27)]
    for n in range(6):
        events.extend([change(118, f"Feed {n}"), activate(26), ready, activate(27)])
    full = publisher(events, named[-1]["state"])[-1]["controls"]
    assert dict(Button=[36, "Feed 5"]) in full
    assert not any("TextField" in c or c.get("Button", [0])[0] == 26 for c in full)

    def advanced(events):
        return publisher(events, editor["state"])

    views = advanced([change(102, "set"), change(100, address), change(100, ""),
                      change(100, "home"), change(102, "feed")])
    destinations = ["Your personal feed", "Your home publication", "Publication at the address above",
                    "Enter home or a publication address", "Your home publication", "Your personal feed"]
    for view, destination in zip(views, destinations, strict=True):
        controls = view["controls"]
        assert controls[0]["TextField"]["id"] == 100
        assert controls[1:3] == [dict(Label=destination), dict(Label="If published, everyone can read it.")]
        assert dict(Button=[14, "Publish post for everyone"]) in controls
        assert dict(Button=[9, "Release or restore exact edition for everyone"]) in controls
        assert dict(Button=[19, "Advanced settings"]) in controls
        assert all(c.get("Button", [None])[0] not in (8, 18) for c in controls)
    for button, target in [(8, "home"), (18, "tn-works")]:
        events = [change(116, "Still editing"), activate(19), activate(99), activate(19), activate(button)]
        _, form_view, settings, restored, _, request = advanced(events)
        assert restored["controls"] == form_view["controls"]
        assert [c["Button"][0] for c in settings["controls"] if "Button" in c] == [8, 18, 99]
        assert request["proposal"]["Editions"]["Disclose"] == target
    for form, variant in (("feed", "Feed"), ("single", "Single"), ("set", "Set"),
                          ("ordered_list", "OrderedList")):
        events = [change(102, form), change(103, "Harvest"), change(109, address)]
        count = 1 if form == "single" else 9
        for i in range(count):
            events.extend([change(105, f"fruit-{i}"), activate(3)])
        events.extend([activate(6), denied, activate(6)])
        turns = advanced(events)
        assert turns[-3]["proposal"] == turns[-1]["proposal"]
        proposal = turns[-1]["proposal"]["Editions"]["Submit"]
        assert proposal["form"] == variant
        assert [e["id"] for e in proposal["entries"]] == [f"fruit-{i}" for i in range(count)]
        assert all(e["references"][0]["target"] == {"Address": address} for e in proposal["entries"])
    events = [activate(2), dict(Reply=dict(Completed=dict(token=2**63+1, schema="tn/sealed-file"))),
              activate(6)]
    last = advanced(events)[-1]
    assert last["proposal"]["Editions"]["Submit"]["entries"][0]["references"][0]["target"][
        "Selected"]["token"] == 2**63+1
    restored = publisher([activate(6)], last["state"])[-1]
    assert not restored["proposal"] and "expired selection" in str(restored["controls"])
    events = [change(116, "Meet at noon"), activate(14), denied, activate(14),
              dict(Reply=dict(Work=dict(entry_id="entry-1", name="item", address=address,
                                        revision=1, status="Work accepted"))), activate(6)]
    turns = advanced(events)
    work = turns[-3]["proposal"]["Editions"]["Work"]
    assert work == turns[-5]["proposal"]["Editions"]["Work"]
    assert work["source"] == dict(Text="Meet at noon") and work["publish"] == 0
    citation = turns[-1]["proposal"]["Editions"]["Submit"]["entries"][0]["references"][0]
    assert citation["target"] == dict(Address=address) and not citation["following"]
    item = dict(token=2**63 + 7, schema="tn/sealed-file")
    events = [activate(2), dict(Reply=dict(Completed=item)), activate(17), denied, activate(16)]
    turns = advanced(events)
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
        if reader == "reader":
            controls = turns[2]["controls"]
            assert controls[0]["TextField"]["id"] == 100
            assert controls[1:4] == [dict(Button=[2, "Read public edition or work"]),
                                      dict(Group=dict(label="Entries", kind="List", count=8)),
                                      dict(Button=[1003, "Open track"])]
        assert turns[-3]["proposal"]["Reading"] == dict(OpenReference=3)
        assert turns[-1]["proposal"]["Reading"] == "ReturnToList"
        assert "track" not in str(turns[-2]["controls"])
    print("Personal feed, independent drafts, four forms, nine references, selections and both readers passed")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
