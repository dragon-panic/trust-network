"""GTK presentation for tn-app. Rust owns the session, decisions and effects."""
import json
import sys

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, GLib, Gtk, Pango  # noqa: E402


def box(*classes, row=False):
    widget = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL if row else Gtk.Orientation.VERTICAL)
    widget.set_css_classes(classes)
    return widget


def label(text, *classes):
    # No Pango markup, mnemonic parsing or link activation on guest strings.
    widget = Gtk.Label(label=text.replace("\0", "�"), xalign=0, wrap=True,
                       wrap_mode=Pango.WrapMode.WORD_CHAR, hexpand=True)
    widget.set_css_classes(classes)
    if "heading" in classes or "title" in classes:
        widget.set_accessible_role(Gtk.AccessibleRole.HEADING)
    if "status" in classes or "notice" in classes:
        widget.set_accessible_role(Gtk.AccessibleRole.STATUS)
    return widget


def button(text, callback, *classes):
    widget = Gtk.Button()
    caption = label(text)
    caption.set_hexpand(False)
    widget.set_child(caption)
    for style in classes:
        widget.add_css_class(style)
    widget.connect("clicked", lambda _: callback())
    return widget


def mark(_, pen, width, height):
    """The three connected points on the Trust Network masthead."""
    pen.translate((width - 30) / 2, (height - 30) / 2)
    pen.scale(30 / 48, 30 / 48)
    pen.set_source_rgb(.1, .34, .26)
    pen.set_line_width(4)
    points = [(24, 8), (7.5, 36), (40.5, 36)]
    for x, y in points:
        pen.move_to(24, 26)
        pen.line_to(x, y)
    pen.move_to(*points[-1])
    for x, y in points:
        pen.line_to(x, y)
    pen.stroke()
    for x, y in points:
        pen.arc(x, y, 6.8, 0, 6.284)
        pen.fill()


def css(theme, zoom):
    # Rust validates colours, font names, spacing and contrast. Guest roles
    # stop at .guest. Host identity, decisions and focus use fixed colours.
    size = theme["size"] + zoom
    pad = theme["spacing"]
    radius = theme["radius"]
    compact = theme["compact"]
    return f"""
    window {{ background:#faf9f3; color:#21362e; font:{16 + zoom}px sans-serif; }}
    button, entry {{ background:#fffefa; color:#21362e; padding:8px 12px; transition:none;
        border:1px solid #b8c8c0; border-radius:8px; box-shadow:none; text-shadow:none; }}
    button:hover {{ background:#e6eee2; }}
    button:disabled {{ opacity:.55; }}
    .bar {{ background:#fffefa; border-bottom:1px solid #ccd6ce; padding:10px 16px; }}
    .brand {{ font-size:1.1em; font-weight:800; color:#145640; }}
    .meta {{ font-size:.88em; color:#43554d; }}
    .toolbar {{ padding:6px 12px; background:#e6eee2; }}
    .toolbar button {{ font-size:.9em; padding:5px 9px; }}
    .toolbar .nav {{ background:transparent; border-color:transparent; font-weight:600; }}
    .toolbar .nav:hover {{ background:#fffefa; }}
    .row {{ border-radius:8px; padding:12px 16px; }}
    .alert {{ padding:12px 18px; background:#ffdfa7; color:#533500; font-weight:700; }}
    .notice {{ background:#e6eee2; color:#21362e; font-size:.92em; padding:8px 16px; }}
    .body {{ padding:20px; }}
    .title {{ font-size:1.55em; font-weight:700; }}
    .terms {{ padding:16px; background:#fffefa; border:1px solid #ccd6ce; border-radius:12px; }}
    .decisions {{ background:#fffefa; padding:12px 16px; border-top:1px solid #ccd6ce; }}
    .allow {{ background:#145640; color:#fffefa; font-weight:700; }}
    .allow:hover {{ background:#21362e; }}
    .guest {{ background:{theme['paper']}; color:{theme['ink']}; font-size:{size}px; }}
    .guest .body {{ padding:{pad}px; }}
    .guest .title {{ font:{"bold" if compact else "normal"} {size * (1.55 if compact else 2.2)}px {theme['font']}; }}
    .guest .heading {{ font:{"bold" if compact else "normal"} {size * (1.14 if compact else 1.38)}px {theme['font']}; }}
    .guest .caption {{ font-size:.87em; font-weight:bold; }}
    .guest .copy {{ font-family:monospace; font-size:.9em; }}
    .guest .text {{ color:{theme['muted']}; }}
    .guest .panel {{ padding:{pad//2}px; border:1px solid {theme['soft']};
        background:{theme['panel']}; border-radius:{radius}px; }}
    .guest .status {{ padding:{max(6,pad//2)}px; background:{theme['soft']};
        border-left:3px solid {theme['accent']}; }}
    .guest button {{ padding:{max(5,pad//2)}px {pad}px; color:{theme['accent']};
        background:{theme['panel']}; border:1px solid {theme['muted']};
        border-radius:{radius//2}px; font-size:.92em; font-weight:600; }}
    .guest button:hover {{ background:{theme['soft']}; }}
    .guest .action {{ background:transparent; border-color:{theme['soft']}; }}
    .guest .action:hover {{ background:{theme['soft']}; }}
    .guest .primary {{ color:{theme['panel']}; background:{theme['accent']}; }}
    .guest .primary:hover {{ background:{theme['ink']}; }}
    .guest entry, .guest textview, .guest textview text {{
        color:{theme['ink']}; background:{theme['paper']}; caret-color:{theme['ink']};
        font:{size}px {theme['font']}; }}
    .guest entry, .guest textview {{ padding:{max(6,pad//2)}px; border-radius:{radius//2}px;
        border:1px solid {theme['muted']}; }}
    .guest button.public-action, .guest button.public-action:hover {{
        background:#145640; color:#fffefa; font:bold {16 + zoom}px sans-serif;
        padding:10px 14px; border:1px solid #145640; }}
    .guest button.public-action:hover {{ background:#21362e; }}
    selection {{ background:#195eaf; color:white; }}
    .review-term:focus, button:focus, entry:focus-within, textview:focus, expander:focus {{
        outline:3px solid #cc6328; outline-offset:1px; box-shadow:0 0 0 2px white; }}
    """


def value(widget):
    if isinstance(widget, Gtk.TextView):
        buf = widget.get_buffer()
        return buf.get_text(*buf.get_bounds(), True)
    return widget.get_text()


def replace(widget, text):
    if isinstance(widget, Gtk.TextView):
        widget.get_buffer().set_text(text)
    else:
        widget.set_text(text)


def structure(frame):
    # The native editor owns its caret, selection and input method. A normal
    # edit can update the accepted value without replacing its widget.
    controls = []
    for control in frame["controls"]:
        kind, data = next(iter(control.items()))
        if kind in ("Multiline", "TextField"):
            data = (data["id"], data["label"])
        controls.append((kind, data))
    return (frame["kind"], frame["instance"], frame["navigating"], frame["context"],
            frame["title"], frame["rows"], controls)


class Desktop:
    def __init__(self, submit):
        self.submit = submit
        self.window = Gtk.Window(title="Trust Network", default_width=890, default_height=740)
        self.window.connect("close-request", self.close)
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(self.window.get_display(), self.provider,
                                                  Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.frame = self.ticket = self.pending = None
        self.generation = self.zoom = 0
        self.has_copy = False
        self.root = box()
        self.window.set_child(self.root)
        self.toolbar()
        self.content = box()
        self.content.set_vexpand(True)
        self.root.append(self.content)
        self.notice = label("", "notice")
        self.root.append(self.notice)
        keys = Gtk.EventControllerKey()
        keys.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.key)
        self.window.add_controller(keys)

    def close(self, *_):
        self.send("quit")
        return False

    def toolbar(self):
        bar = box("bar", row=True)
        bar.set_spacing(12)
        try:
            gi.require_foreign("cairo")
        except ImportError:
            pass
        else:
            icon = Gtk.DrawingArea(content_width=30, content_height=30)
            icon.set_draw_func(mark)
            bar.append(icon)
        brand = label("Trust Network", "brand")
        brand.set_hexpand(False)
        bar.append(brand)
        self.identity = label("", "meta")
        bar.append(self.identity)
        self.theme = button("", lambda: self.send("theme"))
        bar.append(self.theme)
        self.root.append(bar)
        self.tools = box("toolbar", row=True)
        self.tools.set_spacing(6)
        for text, action in (("Back", "back"), ("Home · F2", "nav"), ("Host · F10", "host")):
            item = button(text, lambda a=action: self.send(a), "nav")
            self.tools.append(item)
            if action == "nav":
                self.nav = item
        self.root.append(self.tools)
        self.preview = box("toolbar", row=True)
        self.preview.set_spacing(6)
        self.preview.append(label("Appearance preview", "meta"))
        for text, action in (("Save", "theme-save"), ("Discard", "theme-cancel"),
                             ("Reset", "theme-reset")):
            self.preview.append(button(text, lambda a=action: self.send(a)))
        self.root.append(self.preview)
        for row in (bar, self.preview):
            item = row.get_first_child()
            while item:
                item.set_focus_on_click(False)
                item = item.get_next_sibling()

    def style(self):
        self.provider.load_from_data(css(self.frame["theme"], self.zoom).encode())

    def key(self, _, key, code, state):
        if self.ticket is None:
            return True
        if key == Gdk.KEY_Escape:
            self.send("deny" if self.protected else "back")
        elif state & Gdk.ModifierType.CONTROL_MASK and key in (Gdk.KEY_plus, Gdk.KEY_equal,
                                                               Gdk.KEY_minus, Gdk.KEY_0):
            self.zoom = 0 if key == Gdk.KEY_0 else max(-2, min(10, self.zoom + (-1 if key == Gdk.KEY_minus else 1)))
            self.style()
        elif self.protected and key == Gdk.KEY_F6 and self.terms:
            self.focus_term(0)
        elif self.protected and key in (Gdk.KEY_Tab, Gdk.KEY_ISO_Left_Tab) and self.window.get_focus() in self.terms:
            back = key == Gdk.KEY_ISO_Left_Tab or state & Gdk.ModifierType.SHIFT_MASK
            self.focus_term(self.terms.index(self.window.get_focus()) + (-1 if back else 1))
        elif not self.protected and key in (Gdk.KEY_F2, Gdk.KEY_F10):
            self.send("nav" if key == Gdk.KEY_F2 else "host")
        elif self.protected and (key in (Gdk.KEY_Page_Down, Gdk.KEY_Page_Up)
                                 or key == Gdk.KEY_End and self.frame["kind"] == "review"):
            adj = self.scroll.get_vadjustment()
            delta = adj.get_page_size() * (.9 if key == Gdk.KEY_Page_Down else -.9)
            adj.set_value(adj.get_upper() if key == Gdk.KEY_End else adj.get_value() + delta)
        else:
            return False
        return True

    def send(self, action, **fields):
        if self.ticket is None:
            return
        ticket, self.ticket = self.ticket, None
        self.pending = action
        self.editing = fields.get("id") if action == "change" else None
        self.submit(dict(ticket=ticket, action=action, **fields))

    def command(self, action, **fields):
        # A callback from a removed button cannot consume a newer ticket.
        generation = self.generation

        def act():
            if generation == self.generation:
                self.send(action, **fields)
        return act

    def display(self, frame):
        prev = self.frame
        self.frame = frame
        self.ticket = None
        kind = frame["kind"]
        self.protected = kind in ("review", "file")
        themed = self.pending and self.pending.startswith("theme")
        same = prev and (themed or self.pending in ("change", "copy", "paste-address")) and (
            structure(prev) == structure(frame))
        if not prev or prev["theme"] != frame["theme"]:
            self.style()
        self.identity.set_text(frame["mode"] + "  ·  " + frame["context"])
        self.nav.get_child().set_text("Return · F2" if frame["navigating"] else "Home · F2")
        self.tools.set_visible(not self.protected)
        self.theme.set_visible(kind != "file")
        self.theme.get_child().set_text("Try Journal" if frame["theme"]["compact"] else "Try Compact")
        self.preview.set_visible(frame["preview"] and kind != "file")
        self.message(frame["notice"])
        if self.pending == "copy" and frame.get("copied"):
            self.window.get_clipboard().set(frame["copied"])
            self.has_copy = True
        if same:
            if themed and kind == "form":
                self.spacing()
            if themed and kind == "review" and prev["preview"] != frame["preview"]:
                adj = self.scroll.get_vadjustment()
                if adj.get_page_size() > 0 and adj.get_value() + adj.get_page_size() >= adj.get_upper() - 1:
                    # The preview toolbar changes the available height.
                    # Keep an already reached last line in view.
                    def follow_end(*_):
                        adj.disconnect(handler)
                        adj.set_value(adj.get_upper())
                    handler = adj.connect("notify::page-size", follow_end)
            for i, control in enumerate(frame["controls"]):
                field = control.get("Multiline") or control.get("TextField")
                if field and value(self.targets[i]) != field["value"]:
                    replace(self.targets[i], field["value"])
        else:
            focus = frame["focus"]
            if (self.pending == "change" and kind == "form" and prev["instance"] == frame["instance"]
                    and prev["context"] == frame["context"]):
                # A status can appear or disappear while typing, moving the
                # edited control. Restore focus by live field ID, never index.
                for i, control in enumerate(frame["controls"]):
                    field = control.get("Multiline") or control.get("TextField")
                    if field and field["id"] == self.editing:
                        focus = i
                        break
            self.build(focus)
        self.ticket = frame["ticket"]
        self.pending = None

    def message(self, text):
        self.notice.set_text(text)
        self.notice.set_visible(bool(text))

    def build(self, focus):
        self.generation += 1
        self.targets = {}
        self.groups = []
        self.terms = []
        self.cancel = self.allow = None
        while child := self.content.get_first_child():
            self.content.remove(child)
        frame = self.frame
        if self.protected:
            self.content.append(label("Host review  ·  " + frame["context"], "alert"))
        self.scroll = Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.content.append(self.scroll)
        body = box("body")
        self.scroll.set_child(body)
        body.set_spacing(12)
        body.append(label(frame["title"], "title"))
        if self.protected:
            self.review(body)
            return
        if frame["kind"] == "form":
            self.scroll.add_css_class("guest")
            self.group(body, 0, len(frame["controls"]), focus)
            self.spacing()
        else:
            for i, text in enumerate(frame["rows"]):
                item = button(text, self.command("choose", id=i), "row")
                body.append(item)
                self.targets[i] = item
        if self.targets:
            target = self.targets.get(focus, next(iter(self.targets.values())))
            if isinstance(target, Gtk.Entry):
                target.grab_focus_without_selecting()
                target.set_position(-1)
            else:
                target.grab_focus()

    def spacing(self):
        for body in self.groups:
            body.set_spacing(max(7, self.frame["theme"]["spacing"] // 2))
        for item in self.targets.values():
            if item.has_css_class("primary"):
                item.set_halign(Gtk.Align.FILL if self.frame["theme"]["compact"] else Gtk.Align.END)

    def group(self, body, start, end, focus):
        controls = self.frame["controls"]
        self.groups.append(body)
        i = start
        while i < end:
            kind, field = next(iter(controls[i].items()))
            if kind == "Group":
                stop = i + 1 + field["count"]
                child = box("panel")
                heading = label(field["label"], "heading")
                if field["kind"] == "Details":
                    details = Gtk.Expander(label_widget=heading, child=child)
                    details.set_expanded(i < focus < stop)
                    body.append(details)
                else:
                    child.append(heading)
                    body.append(child)
                self.group(child, i + 1, stop, focus)
                i = stop
                continue
            if kind == "Button":
                ident, text = field
                style = "primary" if not any(isinstance(w, Gtk.Button) for w in self.targets.values()) else "action"
                item = button(text, self.command("activate", id=ident), style)
                if ident == self.frame.get("public_action"):
                    item.add_css_class("public-action")
                body.append(item)
                self.targets[i] = item
            elif kind in ("Multiline", "TextField"):
                self.editor(body, i, field, kind == "Multiline")
            elif kind == "Address":
                panel = box("panel")
                panel.set_spacing(10)
                panel.append(label(field["label"], "caption"))
                address = label(field["value"], "copy")
                address.set_selectable(True)
                panel.append(address)
                copy = button("Copy address", self.command("copy", id=field["id"]))
                panel.append(copy)
                self.targets[i] = copy
                body.append(panel)
            else:
                body.append(label(field, {"Heading":"heading", "Label":"text", "Status":"status"}[kind]))
            i += 1

    def editor(self, body, i, field, multiline):
        name = label(field["label"], "caption")
        body.append(name)
        if multiline:
            editor = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR, accepts_tab=False)
            area = Gtk.ScrolledWindow(child=editor, min_content_height=120, max_content_height=260,
                                      propagate_natural_height=True)
            body.append(area)
        else:
            editor = Gtk.Entry()
            body.append(editor)
        name.set_mnemonic_widget(editor)
        editor.update_property([Gtk.AccessibleProperty.LABEL], [field["label"]])
        if self.frame.get("public_action") and i == 2:
            controls = self.frame["controls"]
            editor.update_property([Gtk.AccessibleProperty.DESCRIPTION],
                                   [controls[0]["Group"]["label"] + ". " + controls[1]["Label"]])
        replace(editor, field["value"])
        if self.has_copy and not any(isinstance(w, (Gtk.TextView, Gtk.Entry)) for w in self.targets.values()):
            body.append(button("Paste copied address", self.command("paste-address")))
        self.targets[i] = editor
        generation = self.generation

        def changed(_):
            if self.ticket is None or generation != self.generation:
                return
            text = value(editor)
            if len(text.encode()) > 4000:
                self.ticket, original = None, self.ticket
                old = next(iter(self.frame["controls"][i].values()))
                replace(editor, old["value"])
                self.ticket = original
                self.message("That edit exceeds 4,000 bytes. The previous text is still here.")
                return
            self.send("change", id=field["id"], value=text)

        (editor.get_buffer() if multiline else editor).connect("changed", changed)

    def focus_term(self, index):
        if 0 <= index < len(self.terms):
            term = self.terms[index]
            term.grab_focus()
            adj = self.scroll.get_vadjustment()
            adj.set_value(0 if index == 0 else term.get_allocation().y + term.get_parent().get_allocation().y)
        else:
            self.cancel.grab_focus()

    def review(self, body):
        frame = self.frame
        file = frame["kind"] == "file"
        terms = box("terms")
        terms.set_spacing(9)
        for row in frame["rows"]:
            # Focus a plain container. A selectable label can publish a
            # primary selection just by receiving keyboard focus.
            line = box("review-term")
            line.set_accessible_role(Gtk.AccessibleRole.LABEL)
            line.set_focusable(True)
            line.update_property([Gtk.AccessibleProperty.LABEL], [row])
            line.append(label(row))
            terms.append(line)
            self.terms.append(line)
        if frame["rows"]:
            body.append(terms)
        decisions = box("decisions", row=True)
        decisions.set_spacing(10)
        self.content.append(decisions)
        cancel = button("Cancel", self.command("deny"))
        decisions.append(cancel)
        self.cancel = cancel
        hint = label("", "meta")
        decisions.append(hint)
        if file:
            body.append(label(frame["question"]))
        if file and not frame["confirm"]:
            editor = Gtk.Entry()
            editor.update_property([Gtk.AccessibleProperty.LABEL], [frame["question"]])
            body.append(editor)
            self.targets[0] = editor
            generation = self.generation

            def answer():
                if generation == self.generation:
                    text = editor.get_text()
                    if len(text.encode()) > 4096 or any(ord(c) < 32 or 127 <= ord(c) < 160 for c in text):
                        self.message("Enter one line of up to 4,096 bytes.")
                        return
                    self.send("answer", value=text)
            decisions.append(button("Continue", answer, "allow"))
            editor.connect("activate", lambda _: answer())
            editor.grab_focus()
            return
        if file:
            cancel = button("No", self.command("answer", value="no"))
            decisions.append(cancel)
        positive = self.command("answer", value="yes") if file else self.command("allow")
        allow = button("Yes" if file else "Allow", lambda: allow.get_sensitive() and positive(), "allow")
        decisions.append(allow)
        topic = frame["question"] if file else next(iter(frame["rows"]), frame["title"])
        description = "Host review. " + frame["context"] + ". " + topic
        if self.terms:
            description += " Press F6 for the terms. Tab moves to the next line."
        for decision in (cancel, allow):
            decision.update_property([Gtk.AccessibleProperty.DESCRIPTION], [description])
        cancel.grab_focus()
        self.allow = allow
        allow.set_sensitive(False)
        generation = self.generation
        adj = self.scroll.get_vadjustment()
        ready = False

        def gate(*_):
            visible = adj.get_page_size()
            bottom = visible > 0 and adj.get_value() + visible >= adj.get_upper() - 1
            hint.set_text("" if bottom else "Scroll to the end")
            allow.set_sensitive(ready and bottom and generation == self.generation)

        def arm():
            nonlocal ready
            ready = True
            gate()
            return GLib.SOURCE_REMOVE

        adj.connect("changed", gate)
        adj.connect("value-changed", gate)
        # Do not carry a double click through to the next approval.
        GLib.timeout_add(500, arm)


def main():
    if not Gdk.Display.get_default():
        raise SystemExit("A local display is required for --gui")
    loop = GLib.MainLoop()

    def receive(*_):
        line = sys.stdin.buffer.readline()
        if not line:
            loop.quit()
            return GLib.SOURCE_REMOVE
        desktop.display(json.loads(line))
        return GLib.SOURCE_CONTINUE

    def submit(response):
        print(json.dumps(response, ensure_ascii=False), flush=True)
        if response["action"] == "quit":
            loop.quit()
        elif response["action"] == "change":
            # No service call can follow a change. Consume the accepted draft
            # before processing another keystroke in the same native widget.
            receive()

    desktop = Desktop(submit)
    desktop.window.connect("close-request", lambda _: loop.quit())
    GLib.io_add_watch(sys.stdin, GLib.PRIORITY_DEFAULT, GLib.IO_IN | GLib.IO_HUP, receive)
    desktop.window.present()
    loop.run()
    desktop.window.destroy()


if __name__ == "__main__":
    main()
