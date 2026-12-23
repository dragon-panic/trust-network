"""Plain text display for the trusted Linux window channel.

Give one Display the host's decoded JSON frames in order. Print show(frame)
in full. At the end of a review call reached_end(ticket) on a separate user
gesture. Send one respond(action, **fields) as compact UTF-8 JSON with LF.
Delayed callbacks must pass ticket= from the frame that installed them.
Discard the display on disconnect. It never opens a pipe or a service.

Supports lists, forms, address transfer through the host, review and theme
commands. This transcript uses English headings and reports language,
direction and theme as metadata. It has no Files, styling or clipboard API.
The host checks releases, validates guest content and verifies review facts.
"""

import json
import time


def _quote(value):
    # Quote literal backslashes too, so a printed escape stays distinguishable
    # from a control, bidi override or line separator supplied by the guest.
    text = json.dumps(value, ensure_ascii=False)
    return "".join(c if c.isprintable() else ascii(c)[1:-1] for c in text)


def _form(frame, targets):
    controls = frame["controls"]
    ends = []
    ids = set()
    for index, record in enumerate(controls):
        while ends and index == ends[-1]:
            ends.pop()
        ((kind, body),) = record.items()
        focus = ">" if frame["focus"] == index else " "
        prefix = f"  | {focus}{index + 1:2}. " + "  " * len(ends)
        if kind in ("Label", "Heading", "Status"):
            yield f"{prefix}{kind} {_quote(body)}"
            continue
        if kind == "Group":
            end = index + 1 + body["count"]
            if not index + 1 < end <= (ends[-1] if ends else len(controls)):
                raise ValueError("Invalid group range")
            ends.append(end)
            yield f"{prefix}Group {_quote(body['kind'])} {_quote(body['label'])}"
            continue

        if kind == "Button":
            key, label = body
        elif kind in ("TextField", "Multiline", "Address"):
            key, label = body["id"], body["label"]
        else:
            raise ValueError("Unsupported control")
        if type(key) is not int or key < 0 or key in ids:
            raise ValueError("Invalid control ID")
        ids.add(key)
        caption = f"{prefix}{kind} id={key} {_quote(label)}"
        if kind == "Button":
            targets["activate"].add(key)
            if key == frame.get("public_action"):
                caption += " [PUBLIC POST]"
            yield caption
            continue

        value = body["value"]
        if kind == "Address":
            targets["copy"].add(key)
        else:
            targets["change"].add(key)
            if not value:
                targets["paste-address"].add(key)
            if key == frame.get("public_draft"):
                caption += f" [PUBLIC] {_quote(frame['public_description'])}"
        yield caption
        for line in value.split("\n"):
            yield "  | " + "  " * len(ends) + "      " + _quote(line)


class Display:
    def __init__(self):
        self._ticket = None

    def show(self, frame: dict) -> str:
        self._ticket = None  # Even a failed redraw invalidates every callback.
        ticket = frame["ticket"]
        if type(ticket) is not int or not 0 <= ticket < 2**64:
            raise ValueError("Invalid ticket")
        kind = frame["kind"]
        lines = [f"1. Host (ticket {ticket})"]
        for name in (
            "mode", "context", "instance", "title", "release_digest", "notice", "navigating",
            "host_language", "language", "direction", "translation_source",
            "theme", "preview", "copied",
        ):
            if frame.get(name) is not None:
                lines.append(f"  {name} = {_quote(frame[name])}")

        self._commands = {"quit", "theme"}
        if frame["preview"]:
            self._commands.update(("theme-save", "theme-cancel"))
        self._targets = {}
        self._complete = self._at_end = False
        if kind == "review":
            lines.append("2. Host review")
            rows = frame["rows"]
            for index, row in enumerate(rows, 1):
                lines.append(f"  {index}. {_quote(row)}")
            deny, allow = frame.get("deny_label"), frame.get("allow_label")
            self._commands.add("deny")
            lines.append("3. Host actions")
            lines.append(f"  > deny {_quote(deny)} (default)")
            if (
                isinstance(rows, list) and rows and all(isinstance(row, str) for row in rows)
                and frame["controls"] == []
                and isinstance(deny, str) and deny.strip()
                and isinstance(allow, str) and allow.strip()
            ):
                self._complete = True
                lines.append(f"    allow {_quote(allow)} (after reaching the end)")
            lines.append("    " + ", ".join(sorted(self._commands - {"deny"})))
        elif kind in ("list", "form"):
            self._commands.update(("back", "theme-reset", "language", "host"))
            if kind == "list":
                lines.append("2. List")
                self._targets["choose"] = range(len(frame["rows"]))
                for index, row in enumerate(frame["rows"]):
                    focus = ">" if frame["focus"] == index else " "
                    lines.append(f"  {focus} id={index} {_quote(row)}")
            else:
                lines.append("2. Application")
                self._commands.add("nav")
                self._targets = {k: set() for k in ("activate", "copy", "change", "paste-address")}
                self._limit = frame["max_edit_bytes"]
                lines.extend(_form(frame, self._targets))
            lines.append("3. Host actions")
            lines.append("  " + ", ".join(sorted(self._commands)))
            for action, ids in self._targets.items():
                if ids:
                    lines.append(f"  {action} by ID" + (" with value" if action == "change" else ""))
        else:
            raise ValueError("Unsupported window kind, close the channel")
        self._ticket = ticket
        self._ready = time.monotonic() + 0.25
        return "\n".join(lines)

    def _check(self, ticket):
        if type(ticket) is not int or ticket != self._ticket:
            raise ValueError("Expired frame")

    def reached_end(self, ticket):
        self._check(ticket)
        if not self._complete:
            raise ValueError("No complete review")
        self._at_end = True

    def respond(self, action: str, **fields) -> dict:
        ticket = fields.pop("ticket", self._ticket)
        self._check(ticket)
        if action in self._targets:
            expected = {"id", "value"} if action == "change" else {"id"}
            if fields.keys() != expected or type(fields["id"]) is not int:
                raise ValueError("Invalid action fields")
            if fields["id"] not in self._targets[action]:
                raise ValueError("No such target in this view")
            if action == "change":
                value = fields["value"]
                if not isinstance(value, str) or len(value.encode()) > self._limit:
                    raise ValueError("Invalid edit")
        elif action == "allow":
            if fields or not self._at_end or time.monotonic() < self._ready:
                raise ValueError("Action unavailable")
        elif fields or action not in self._commands:
            raise ValueError("Action unavailable")
        reply = {"ticket": ticket, "action": action, **fields}
        if len(json.dumps(reply, ensure_ascii=False, separators=(",", ":")).encode()) + 1 > 32768:
            raise ValueError("Reply too long")
        self._ticket = None
        return reply
