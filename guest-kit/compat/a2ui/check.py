"""Offline interoperability examples. Run with Python 3.11+ from any directory."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys

from upstream.validate import BASIC, validate_message, verify_pins

HERE = Path(__file__).resolve().parent


def load(name):
    return json.loads((HERE / name).read_bytes())


PROFILE = load("profile.json")
FORMS = load("forms.json")["catalogId"]


def require(condition):
    if not condition:
        raise ValueError("outside tn-forms/1")


def key(binding):
    require(list(binding) == ["@path"])
    path = binding["@path"]
    require(path.startswith("/") and path[1:].isascii() and path[1:].isidentifier())
    return path[1:]


class Reader:
    """Independent consumer for the published traces. No service or guest interface."""

    def __init__(self, initial):
        validate_message(initial)
        surface = initial["createSurface"]
        self.catalog = surface["catalogId"]
        require(self.catalog in PROFILE["catalogs"] and surface["sendDataModel"] is False)
        self.surface = surface["surfaceId"]
        self.model = surface["dataModel"].copy()
        self.nodes = {}
        self.replace(surface["components"])
        self.ticket = 2**63 + 1

    def replace(self, components):
        replacements = {c["id"]: c for c in components}
        require(len(replacements) == len(components))
        nodes = self.nodes | replacements
        require(nodes["root"]["component"] == "Column")
        order, seen = [], set()

        def visit(name, depth):
            require(name not in seen and depth <= 9 and name in nodes)
            seen.add(name)
            c = nodes[name]
            kind = c["component"]
            if depth:
                order.append(name)
            if kind in ("Column", "List", "Details", "PublicFeed"):
                require(isinstance(c["children"], list) and (not depth or c["children"]))
                for child in c["children"]:
                    visit(child, depth + 1)
                if kind == "PublicFeed":
                    require(depth == 1 and len(c["children"]) == 3)
                    require(c["draftId"] in c["children"] and c["actionId"] in c["children"])
                    draft = nodes[c["draftId"]]
                    require(draft["component"] == "TextField" and draft["variant"] == "longText")
                    button = nodes[c["actionId"]]
                    require(button["component"] == "Button")
                    require(draft["value"] in button["action"]["event"]["context"].values())
                    require(any(nodes[n]["component"] == "Text" for n in c["children"]))
            elif kind in ("Button", "Shortcut"):
                label = c["child"]
                require(label in nodes and label not in seen)
                seen.add(label)
                require(nodes[label]["component"] == "Text" and isinstance(nodes[label]["text"], str))
                require("event" in c["action"])
                for binding in c["action"]["event"]["context"].values():
                    require(key(binding) in self.model)
            elif kind == "TextField":
                require(c["variant"] in ("shortText", "longText"))
                require(isinstance(self.model.get(key(c["value"])), str))
            elif kind == "Text":
                if not isinstance(c["text"], str):
                    require(isinstance(self.model.get(key(c["text"])), str))
                require(c.get("@accessibility", {"live": "polite"}) == {"live": "polite"})
            else:
                require(kind in ("Status", "Heading", "Address"))

        visit("root", 0)
        require(len(order) <= 64 and replacements.keys() <= seen)
        self.nodes = {name: nodes[name] for name in seen}
        self.order = order

    def update(self, message):
        validate_message(message, catalog_id=self.catalog)
        if "updateComponents" in message:
            update = message["updateComponents"]
            require(update["surfaceId"] == self.surface)
            self.replace(update["components"])
        elif "updateDataModel" in message:
            update = message["updateDataModel"]
            require(update["surfaceId"] == self.surface)
            name = key({"@path": update["path"]})
            require(name in self.model and isinstance(update["value"], str))
            self.model[name] = update["value"]
        else:
            require(message["deleteSurface"]["surfaceId"] == self.surface)
            self.nodes.clear()
            self.model.clear()
            self.order.clear()
        self.ticket += 1

    def edit(self, edits):
        for name, value in edits.items():
            c = self.nodes[name]
            require(c["component"] == "TextField" and len(value.encode()) <= 4000)
            self.model[key(c["value"])] = value

    def click(self, ticket, name, timestamp):
        if self.ticket != ticket or name not in self.nodes:
            return None
        event = self.nodes[name]["action"]["event"]
        context = {k: self.model[key(v)] for k, v in event["context"].items()}
        self.ticket += 1
        return {"version": "1.0", "action": {
            "surfaceId": self.surface, "sourceComponentId": name, "name": event["name"],
            "timestamp": timestamp, "context": context}}


def exercise(trace, button, edited=None):
    reader = Reader(trace["initial"])
    assert reader.order == trace["order"]
    reader.edit(trace["edits"])
    ticket = reader.ticket
    expected = trace["action"]
    validate_message(expected)
    assert reader.click(ticket, button, expected["action"]["timestamp"]) == expected
    assert reader.click(ticket, button, expected["action"]["timestamp"]) is None
    for number, update in enumerate(trace["updates"], 1):
        reader.update(update)
        if edited is not None and number == 2:
            # Notes adds a status after the edit. Save requires a new click.
            compare_notes(reader, edited)
            assert reader.click(ticket, button, expected["action"]["timestamp"]) is None
            ticket = reader.ticket
            assert reader.click(ticket, button, expected["action"]["timestamp"]) == expected
    baseline = reader.model.copy()
    reader.edit(trace["cancel"])
    assert baseline != reader.model
    reader.model = baseline
    stale = trace["stale"]["action"]
    assert trace["stale"] == expected
    assert reader.click(ticket, stale["sourceComponentId"], stale["timestamp"]) is None
    return reader


def compare_notes(reader, controls):
    def span(name):
        return sum(1 + span(child) for child in reader.nodes[name].get("children", []))

    actual = []
    for name in reader.order:
        c = reader.nodes[name]
        kind = c["component"]
        if kind == "Column":
            kind = "Group"
            value = {"kind": "Section", "label": c["@accessibility"]["label"], "count": span(name)}
        elif kind == "Button":
            value = [int(name[1:]), reader.nodes[c["child"]]["text"]]
        elif kind == "TextField":
            kind = "Multiline" if c["variant"] == "longText" else "TextField"
            value = {"id": int(name[1:]), "label": c["label"], "value": reader.model[key(c["value"])]}
        else:
            if kind == "Text":
                kind = "Label"
            value = c["text"]
        actual.append({kind: value})
    assert actual == controls, actual


def rejections(shopping, roles):
    # One changed property per case, including otherwise valid Basic behavior.
    for example, name, changes in [
        (shopping, "caption", {"text": {"@path": "/note"}}),
        (shopping, "add", {"child": "missing"}),
        (shopping, "_01", {"variant": "number"}),
        (shopping, "_1", {"value": {"@path": "/missing"}}),
        (shopping, "basket", {"children": ["root"]}),
        (shopping, "milk", {"id": "001"}),
        (shopping, "tea", {"id": "milk"}),
        (shopping, "result", {"@accessibility": {"hidden": True}}),
        (roles, "title", {"text": 1}),
        (roles, "notice", {"text": False}),
        (roles, "more", {"children": []}),
        (roles, "copy", {"value": "split address"}),
        (roles, "go", {"target": -1}),
        (roles, "feed", {"draftId": "audience"}),
        (roles, "feed", {"actionId": "go"}),
        (roles, "send", {"action": {"event": {"name": "post", "context": {}}}}),
    ]:
        bad = deepcopy(example)
        next(c for c in bad["createSurface"]["components"] if c["id"] == name).update(changes)
        try:
            Reader(bad)
        except ValueError:
            continue
        raise AssertionError((name, changes))


def main():
    if not __debug__:
        sys.exit("Run without -O so assertions check the expected results.")
    verify_pins()
    assert PROFILE == {"profile": "tn-forms/1", "version": "1.0", "catalogs": [BASIC, FORMS]}
    shopping = load("shopping.json")
    shop = exercise(shopping, "add")
    assert shop.order == shopping["after"]
    assert shop.model[key(shop.nodes["echo"]["text"])] == "Café"
    assert shop.model["result"] == "Added Café" and "add" not in shop.nodes
    shop.update(shopping["delete"])
    assert not shop.order and not shop.model
    notes = load("notes/trace.json")
    native = load("notes/native.json")
    compare_notes(Reader(notes["initial"]), native["initial"])
    compare_notes(exercise(notes, "c9", native["edited"]), native["denied"])
    roles = load("roles.json")
    Reader(roles)
    rejections(shopping["initial"], roles)
    for name in ("text", "map", "selected"):
        validate_message(load(f"graphics/{name}.json"))
    subprocess.run([sys.executable, "-B", HERE / "graphics/check.py"], check=True)
    print("tn-forms/1 passed shopping, Notes, extended roles, refusals and simulated graphics")


if __name__ == "__main__":
    main()
