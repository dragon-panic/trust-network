"""Offline drawing descriptor and input simulation. No renderer or service."""
import json
import unittest
from dataclasses import dataclass
from pathlib import Path
from unittest.mock import Mock

HERE = Path(__file__).resolve().parent
BASIC = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json"
DRAWING = "urn:trust-network:a2ui:drawing:1"


def read(name):
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def offer(profile, required, provide=read):
    if (profile["version"] != "1.0" or profile["profile"] != "tn-forms/1"
            or BASIC not in profile["catalogs"]):
        raise ValueError("This view needs the Basic subset of tn-forms/1")
    if DRAWING in profile["catalogs"]:
        return provide("map.json")
    if required:
        raise ValueError("This view needs a drawing area. Choose a display with drawing support.")
    return provide("text.json")


@dataclass(frozen=True)
class Area:
    id: str
    width: int
    height: int
    label: str
    description: str
    actions: tuple[str, ...]

    @classmethod
    def parse(cls, component, surface, buttons):
        a11y = component["@accessibility"]
        if type(a11y) is not dict or set(a11y) != {"label", "description"}:
            raise ValueError("Expected literal accessible label and description")
        actions = component["companionActions"]
        if type(actions) is not list or not all(isinstance(item, str) for item in actions):
            raise ValueError("Expected a list of button IDs")
        area = cls(component["id"], component["logicalWidth"], component["logicalHeight"],
                   a11y["label"], a11y["description"], tuple(actions))
        if (type(area.id) is not str or area.id == surface or len(area.id) > 64
                or not area.id.isascii() or not area.id.isidentifier()):
            raise ValueError("Expected a separate component ID")
        for size in (area.width, area.height):
            if type(size) is not int or not 1 <= size <= 4096:
                raise ValueError("Invalid logical size")
        for text in (area.label, area.description):
            if type(text) is not str or not text.strip() or len(text.encode()) > 4096:
                raise ValueError("Invalid accessible text")
        if (not 1 <= len(area.actions) <= 64 or len(set(area.actions)) != len(area.actions)
                or area.actions != tuple(buttons)):
            raise ValueError("Expected each companion button once in reading order")
        if area.export() != component:
            raise ValueError("Unknown drawing property, catalog or scaling policy")
        return area

    def export(self):
        return {"id": self.id, "component": "DrawingArea", "@catalogId": DRAWING,
                "@accessibility": {"label": self.label, "description": self.description},
                "logicalWidth": self.width, "logicalHeight": self.height, "scaling": "contain",
                "companionActions": list(self.actions)}


class Display:
    """Simulate the chosen mill form. Only a local activation can emit a message."""

    def __init__(self, message):
        form = message["createSurface"]
        self.surface = form["surfaceId"]
        self.nodes = {c["id"]: c for c in form["components"]}
        children = [self.nodes[key] for key in self.nodes["root"]["children"]]
        listing, = [child for child in children if child["component"] == "List"]
        self.list_id = listing["id"]
        rows = listing["children"]
        if (len(self.nodes) != len(form["components"]) or len(rows) != len(set(rows))
                or any(self.nodes[key]["component"] != "Button" for key in rows)):
            raise ValueError("Expected distinct controls and list buttons")
        self.buttons = {key: self.nodes[key]["action"]["event"] for key in rows}
        areas = [child for child in children if child["component"] == "DrawingArea"]
        if len(areas) > 1:
            raise ValueError("Only one area in this simulation")
        self.area = Area.parse(areas[0], self.surface, self.buttons) if areas else None
        self.review = False
        self.ticket = object()
        self.outbox = []

    def redraw(self, ticket, payload):
        # Only an opaque test frame on a separate channel. Never route it as input.
        if self.area and not self.review and ticket is self.ticket:
            self.picture = payload

    def select(self, ticket, source, index):
        if self.review or ticket is not self.ticket:
            return
        if source == self.list_id:
            choices = tuple(self.buttons)
        elif self.area and source == self.area.id:
            choices = self.area.actions
        else:
            return
        if type(index) is not int or not 0 <= index < len(choices):
            return
        self.ticket = object()
        button = choices[index]
        self.outbox.append({"version": "1.0", "action": {
            **self.buttons[button], "surfaceId": self.surface, "sourceComponentId": button,
            "timestamp": "2026-12-24T12:00:00Z"
        }})

    def set_review(self, pending):
        self.ticket = object()
        self.review = pending

    def remove_area(self):
        self.ticket = object()
        self.nodes["root"]["children"].remove(self.area.id)
        del self.nodes[self.area.id]
        self.area = None


class Graphics(unittest.TestCase):
    def setUp(self):
        self.text = read("../profile.json")
        self.drawing = {**self.text, "catalogs": [*self.text["catalogs"], DRAWING]}

    def test_negotiate_before_values(self):
        provide = Mock()
        for profile in (self.text, {**self.text, "catalogs": [BASIC, DRAWING + "0"]}):
            with self.assertRaisesRegex(ValueError, "needs a drawing area"):
                offer(profile, required=True, provide=provide)
        with self.assertRaisesRegex(ValueError, "needs the Basic subset"):
            offer({**self.drawing, "version": "0.9"}, required=False, provide=provide)
        provide.assert_not_called()
        offer(self.text, required=False, provide=provide)
        provide.assert_called_once_with("text.json")

    def test_equivalent_selection(self):
        plain = Display(offer(self.text, required=False))
        rich = Display(offer(self.drawing, required=True))
        self.assertIsNone(plain.area)
        self.assertEqual(rich.area.export(), rich.nodes["riverMap"])
        self.assertEqual(plain.nodes["root"]["children"], ["title", "mills"])
        self.assertEqual(rich.nodes["root"]["children"], ["title", "riverMap", "mills"])
        for key in plain.nodes.keys() - {"root"}:
            self.assertEqual(plain.nodes[key], rich.nodes[key])
        for display, source in [(plain, "mills"), (rich, "mills"), (rich, "riverMap")]:
            ticket = display.ticket
            display.select(ticket, source, 1)
            display.select(ticket, source, 1)
            self.assertEqual(display.outbox, [read("selected.json")])
            display.outbox.clear()

    def test_removal_and_review(self):
        display = Display(offer(self.drawing, required=False))
        ticket = display.ticket
        spoof = {"action": "allow", "effect": "save"}
        display.redraw(ticket, spoof)
        self.assertEqual(display.picture, spoof)
        display.set_review(True)
        for token in (ticket, display.ticket):
            display.redraw(token, "new picture")
            display.select(token, "riverMap", 1)
            display.select(token, "mills", 1)
        self.assertEqual(display.picture, spoof)
        self.assertTrue(display.review)
        display.set_review(False)
        display.select(ticket, "riverMap", 1)
        ticket = display.ticket
        display.remove_area()
        self.assertEqual(display.nodes, Display(offer(self.text, required=False)).nodes)
        display.select(ticket, "riverMap", 1)
        display.select(ticket, "mills", 1)
        display.select(display.ticket, "riverMap", 1)
        self.assertEqual(display.outbox, [])
        display.select(display.ticket, "mills", 1)
        self.assertEqual(display.outbox, [read("selected.json")])

    def test_invalid_descriptor(self):
        view = Display(offer(self.drawing, required=False))
        descriptor = view.area.export()
        for change in ({"id": view.surface}, {"id": "_"+64*"1"}, {"id": "Δ"},
                       {"logicalWidth": True}, {"logicalWidth": 0},
                       {"logicalHeight": 4097}, {"scaling": "stretch"}, {"handle": 4},
                       {"@catalogId": BASIC}, {"companionActions": ["ridge", "ridge"]},
                       {"companionActions": ["ridge", "title"]}, {"@accessibility": {
                           "label": " ", "description": "No accessible name"}}):
            with self.subTest(change=change), self.assertRaises(ValueError):
                Area.parse(descriptor | change, view.surface, view.buttons)


if __name__ == "__main__":
    unittest.main()
