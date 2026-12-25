"""Replay each workspace member's signed form and compare every worker turn."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

from publications import FIXTURES, ROOT, run

sys.path.insert(0, str(ROOT / "guest-kit/compat/a2ui"))
from consumer import Consumer, FORMS


def projection(view, defaults):
    # These traces use the signed default language. Check that each guest
    # fallback is exactly the corresponding constant before dropping the keys.
    seen = set()
    for message in view["messages"]:
        index = message["index"]
        assert 0 <= index < len(view["controls"]) and index not in seen
        seen.add(index)
        assert not message["arguments"]
        (kind, value), = view["controls"][index].items()
        if kind == "Button":
            value = value[1]
        elif isinstance(value, dict):
            value = value["label"]
        assert defaults[message["key"]] == value, message
    return dict(controls=view["controls"], bindings=view["bindings"])


def native(home, name, case, packages, events):
    frames = list(run(home, name, case["features"], events, packages=packages,
                      shortcuts=case.get("shortcuts", []), request=case.get("request")))
    for i, (event, expected) in enumerate(case["turns"]):
        before, after = frames[i], frames[i + 1]
        assert ("Reply" in event) == (before["proposal"] is not None), (name, i)
        if "Activate" in event:
            assert any(c.get("Button", [None])[0] == event["Activate"]
                       for c in before["controls"]), (name, event)
        assert after["proposal"] == expected, (name, i, after["proposal"])
    assert frames[-1]["proposal"] is None
    fields = {str(field["id"]): field["value"] for c in frames[-1]["controls"]
              for kind, field in c.items() if kind in ("TextField", "Multiline")}
    for key, value in case.get("retained", {}).items():
        assert fields[key] == value, name
    return frames


def bridge(form):
    result = subprocess.run([Path(os.environ["TN_APP_BIN"]) / "tn-app", "test-form"],
                            input=json.dumps(form).encode(), stdout=subprocess.PIPE,
                            check=True, timeout=10)
    return json.loads(result.stdout)


def bindings(consumer):
    result = []
    for ident in consumer.order:
        node = consumer.nodes[ident]
        if node["component"] == "Shortcut":
            result.append(dict(Navigate=[int(ident[1:]), node["target"]]))
        if node["component"] == "PublicFeed":
            result.append(dict(PublicPost=dict(action=int(node["actionId"][1:]),
                                               draft=int(node["draftId"][1:]),
                                               destination=node["destination"])))
    return result


def interchange(name, forms, events):
    replay = []
    for i, form in enumerate(forms):
        result = bridge(form)
        assert result["button"] is None and not result["changes"]
        consumer = Consumer(result["form"])
        assert consumer.controls == form["controls"], (name, i)
        assert bindings(consumer) == form["bindings"], (name, i)
        if i == len(events):
            break
        event = events[i]
        if "Reply" in event:
            # The host owns the reply. No guest state or effect goes to the consumer.
            replay.append(event)
            continue
        edits = {}
        if "Change" in event:
            field, value = event["Change"]
            edits[f"c{field}"] = value
            button = events[i + 1]["Activate"]
        else:
            button = event["Activate"]
        action = consumer.event(f"c{button}", edits)
        returned = bridge(form | dict(action=action))
        assert returned["form"] == result["form"] and returned["button"] == button, (name, i)
        if edits:
            # Consume only the edit. The next turn must activate again using
            # the new frame, even when the caption and numeric ID survive.
            change, = returned["changes"]
            replay.append(dict(Change=change))
        else:
            assert not returned["changes"]
            replay.append(dict(Activate=returned["button"]))
        assert replay[-1] == event, (name, i, replay[-1])
    return replay


def report(name, case, frames, events):
    roles = {value["kind"] if kind == "Group" else kind
             for view in frames for c in view["controls"] for kind, value in c.items()}
    record = dict(target=name, sha256=case["sha256"], catalog=FORMS, frames=len(frames),
                  controls=sorted(roles), edits=[e["Change"][0] for e in events if "Change" in e],
                  buttons=[e["Activate"] for e in events if "Activate" in e],
                  refusals=[e["Reply"]["Refused"] for e in events if "Refused" in e.get("Reply", {})],
                  native="matched", interchange="matched")
    assert record["buttons"] and record["refusals"], name
    print("A2UI", json.dumps(record), flush=True)


def presentation_traces(home):
    cases = json.loads(Path(__file__).with_name("presentation-traces.json").read_bytes())
    workspace = tomllib.loads((ROOT / "applications/Cargo.toml").read_text())["workspace"]
    assert sorted(cases) == sorted(workspace["members"]), "Missing or extra signed form trace"
    if "TN_APP_BIN" not in os.environ:
        print("Standalone native checks only. Run tn-ipc-test apps forms for A2UI interchange.")
    with tempfile.TemporaryDirectory() as tmp:
        for name, case in cases.items():
            optional = name in ("applications", "networkmanager")
            packages = FIXTURES if optional else home / "packages"
            package = packages / f"{name}.tnapp"
            data = package.read_bytes()
            assert sha256(data).hexdigest() == case["sha256"], name
            declaration = json.loads(data[68:68 + int.from_bytes(data[64:68], "little")])
            assert declaration["app"].lower() == name
            defaults = {e["key"]: e["other"] for e in declaration.get("inventory", {}).get("entries", [])}
            trial = home
            if optional:
                # Each optional manager gets a separate copy of the admission list.
                trial = Path(tmp) / name
                trial.mkdir()
                for filename in ("tn-app", "tn-worker", "admissions.json"):
                    shutil.copy(home / filename, trial)
                subprocess.run([trial / "tn-app", "releases", "approve", package,
                                case["sha256"], "application"], check=True, timeout=10)
            events = [event for event, _ in case["turns"]]
            frames = native(trial, name, case, packages, events)
            forms = [projection(view, defaults) for view in frames]
            if "TN_APP_BIN" in os.environ:
                replay = interchange(name, forms, events)
                assert native(trial, name, case, packages, replay) == frames, name
                report(name, case, frames, events)
    print("Presentation traces matched for", ", ".join(cases))
