"""Consume the public kit's form messages without a guest, worker or Rust bindings."""
import sys

from check import FORMS, Reader, key, load, validate_message

GROUPS = {"Column": "Section", "List": "List", "Details": "Details", "PublicFeed": "PublicFeed"}


class Consumer(Reader):
    def __init__(self, message):
        super().__init__(message)
        assert self.catalog == FORMS
        self.fields = {key(c["value"]): c["id"] for c in self.nodes.values()
                       if c["component"] == "TextField"}
        assert self.fields.keys() == self.model.keys()
        self.buttons = {}
        self.public = None
        self.controls = []
        for child in self.nodes["root"]["children"]:
            self.visit(child)
        assert len(self.controls) == len(self.order)

    def visit(self, name):
        node = self.nodes[name]
        kind = node["component"]
        if kind in GROUPS:
            start = len(self.controls)
            group = dict(kind=GROUPS[kind], label=node.get("@accessibility", {}).get("label", ""))
            self.controls.append({"Group": group})
            for child in node["children"]:
                self.visit(child)
            group["count"] = len(self.controls) - start - 1
            if kind == "PublicFeed":
                assert self.public is None
                self.public = node
            return
        if kind in ("Button", "Shortcut"):
            ident = int(name.removeprefix("c"))
            assert node["child"] == f"t{ident}"
            caption = self.nodes[node["child"]]["text"]
            event = node["action"]["event"]
            assert event["name"] == "activate"
            assert event["context"] == {k: {"@path": "/" + k} for k in self.fields}
            self.buttons[name] = caption
            kind, value = "Button", [ident, caption]
        elif kind in ("TextField", "Address"):
            ident = int(name.removeprefix("c"))
            text = node["value"]
            if kind == "TextField":
                kind = {"shortText": "TextField", "longText": "Multiline"}[node["variant"]]
                assert key(text) == f"f{ident}"
                text = self.model[key(text)]
            value = dict(id=ident, label=node["label"], value=text)
        else:
            kind = {"Text": "Label", "Heading": "Heading", "Status": "Status"}[kind]
            value = node["text"]
        self.controls.append({kind: value})

    def button(self, caption):
        button, = [name for name, text in self.buttons.items() if text == caption]
        return button

    def event(self, source, edits=None):
        if edits:
            self.edit(edits)
        message = self.click(self.ticket, source, "2026-12-24T12:00:00.000Z")
        validate_message(message)
        return message


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Run without -O so assertions check the expected results.")
    sample = load("notes/trace.json")
    consumer = Consumer(sample["initial"])
    assert consumer.order == sample["order"]
    assert consumer.controls == load("notes/native.json")["initial"]
    assert consumer.event(consumer.button("Save note"), sample["edits"]) == sample["action"]
    print("Consumed the complete Notes form and returned its declared Save action.")
    sample = load("publisher.json")
    consumer = Consumer(sample["initial"])
    assert consumer.order == sample["order"]
    feed = consumer.public
    assert feed["destination"] == "home"
    assert feed["actionId"] == consumer.button("Post publicly to Personal feed")
    assert feed["draftId"] == consumer.fields["f116"]
    assert consumer.event(feed["actionId"], sample["edits"]) == sample["action"]
    print("Consumed the complete Publisher form and returned its declared Post action.")
