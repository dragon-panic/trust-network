"""GTK presentation for tn-app. Rust owns the session, decisions and effects."""
import json
import re
import sys
import time

import gi

gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gdk, Gio, GLib, GObject, Gtk, Pango  # noqa: E402


def box(*classes, row=False, **properties):
    widget = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL if row else Gtk.Orientation.VERTICAL, **properties)
    widget.set_css_classes(classes)
    return widget


def label(text, *classes):
    # No Pango markup, mnemonic parsing or link activation on guest strings.
    # The GTK class setter would change the role of all labels.
    role = Gtk.AccessibleRole.LABEL
    if "heading" in classes or "title" in classes:
        role = Gtk.AccessibleRole.HEADING
    if "status" in classes or "notice" in classes:
        role = Gtk.AccessibleRole.STATUS
    widget = Gtk.Label(label=text.replace("\0", "�"), xalign=0, wrap=True,
                       wrap_mode=Pango.WrapMode.WORD_CHAR, hexpand=True, accessible_role=role)
    widget.set_css_classes(classes)
    return widget


def button(text, callback, *classes, **properties):
    widget = Gtk.Button(**properties)
    caption = label(text)
    caption.set_hexpand(False)
    widget.set_child(caption)
    for style in classes:
        widget.add_css_class(style)
    widget.connect("clicked", lambda _: callback())
    return widget


def list_caption(widget, text):
    # Keep the entire accessible name, without parsing markup. Pango counts
    # UTF-8 bytes when styling the lines after the title.
    attrs = Pango.AttrList()
    start = len(text.split("\n", 1)[0].encode()) + 1
    for attr in (Pango.attr_scale_new(.85), Pango.attr_weight_new(Pango.Weight.NORMAL)):
        attr.start_index = start
        attrs.insert(attr)
    widget.set_attributes(attrs)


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
    # use .guest except for draft textviews, which cache ink and font before
    # parenting. Host identity, decisions and focus use fixed colours.
    size = theme["size"] + zoom
    pad = theme["spacing"]
    radius = theme["radius"]
    compact = theme["compact"]
    edge = f"alpha({theme['muted']}, .26)"
    inset = max(8, round(pad * .7))
    return f"""
    window {{ background:#faf9f3; color:#21362e; font:{16 + zoom}px sans-serif; }}
    button, entry {{ background:#fffefa; color:#21362e; padding:8px 12px; transition:none;
        border:1px solid #b8c8c0; border-radius:8px; box-shadow:none; text-shadow:none; }}
    button:hover {{ background:#e6eee2; }}
    button:disabled {{ opacity:.55; }}
    .bar {{ background:#fffefa; border-bottom:1px solid #ccd6ce; padding:8px 16px; }}
    .brand {{ font-size:1.1em; font-weight:800; color:#145640; }}
    .meta {{ font-size:.88em; color:#43554d; }}
    .bar button {{ font-size:.88em; padding:6px 10px; font-weight:600; }}
    .toolbar {{ padding:4px 10px; background:#e6eee2; }}
    .release {{ padding:0 18px 7px; background:#e6eee2; font: {12+zoom}px monospace; }}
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
    .guest .body {{ padding:{inset}px {pad}px {pad}px; }}
    .guest .title {{ color:{theme['ink']}; font:600 {size * (1.55 if compact else 1.88)}px {theme['font']}; }}
    .guest .heading {{ font:600 {size * (1.15 if compact else 1.32)}px {theme['font']}; }}
    .guest .group-title {{ color:{theme['accent']}; font:bold .78em sans-serif; letter-spacing:1.2px; text-transform:uppercase; }}
    .guest .count {{ font-size:.78em; font-weight:bold; color:{theme['accent']};
        background:{theme['soft']}; border-radius:20px; padding:2px 9px; }}
    .guest .caption {{ font-size:.83em; font-weight:600; color:{theme['muted']}; }}
    .guest .copy {{ font-family:monospace; font-size:.9em; }}
    .guest .text {{ font-size:.91em; color:{theme['muted']}; }}
    .guest .panel {{ padding:{inset}px; border:1px solid {edge};
        background:{theme['panel']}; border-radius:{radius}px;
        box-shadow:0 2px 3px alpha(black,.04); }}
    .guest .status {{ font-size:.9em; font-weight:600; padding:{max(6,pad//3)}px {inset}px;
        background:{theme['soft']}; border-radius:{radius//2}px;
        border-left:3px solid {theme['accent']}; }}
    .guest .status:dir(rtl) {{ border-left:none; border-right:3px solid {theme['accent']}; }}
    .guest button {{ padding:{max(5,pad//3)}px {inset}px; color:{theme['accent']};
        background:{theme['panel']}; border:1px solid {edge};
        border-radius:{radius//2}px; font-size:.91em; font-weight:600; }}
    .guest button:hover {{ background:{theme['soft']}; }}
    .guest .primary {{ color:{theme['panel']}; background:{theme['accent']}; border-color:transparent; }}
    .guest .primary:hover {{ background:{theme['ink']}; }}
    .guest .list-row {{ color:{theme['ink']}; background:transparent; border:0;
        border-radius:0; padding:{max(8,pad//2)}px {max(7,pad//2)}px; }}
    .guest .list-row + .list-row {{ box-shadow:inset 0 1px {edge}; }}
    .guest .list-row:hover, .guest .list-row:focus {{ color:{theme['accent']}; background:{theme['soft']}; }}
    .guest .list-row:focus {{ outline-offset:-3px; border-radius:{radius//2}px; }}
    .host-page {{ color:#21362e; background:#faf9f3; }}
    .observations {{ padding:16px; background:#edf2ed; border-radius:10px;
        color:#21362e; font-family:sans-serif; }}
    .inspector {{ background:#f3f6f1; padding:8px; color:#21362e; font-size:.9em; }}
    .inspector button {{ padding:5px 8px; border-radius:5px; }}
    .inspector .tab {{ background:transparent; border-color:transparent; font-weight:600; }}
    .inspector .tab:hover {{ background:#e0e9de; }}
    .inspector .tab.current {{ color:#fffefa; background:#145640; }}
    .inspector columnview {{ color:#21362e; background:#fffefa; }}
    .inspector columnview row:selected {{ background:#d5eade; color:#103e2f; }}
    .inspector columnview row:focus-within {{ outline:2px solid #cc6328; outline-offset:-2px; }}
    .inspector .fields {{ padding:8px; background:#fffefa; font-family:monospace; }}
    .tn-sidebar {{ border-right:1px solid #ccd6ce; }}
    .tn-sidebar .body {{ padding:{inset}px; }}
    .tn-sidebar .title {{ font-size:1.18em; }}
    .tn-navigation, .places {{ color:#21362e; background:#edf2ed; }}
    .places {{ padding:16px 12px 8px; }}
    .places .heading {{ color:#203e32; font-weight:700; }}
    .places .section {{ margin-top:14px; }}
    .places .current {{ color:#fffefa; background:#145640; border-color:#145640; font-weight:600; }}
    .tn-navigation .guest .body {{ padding:0 12px 12px; }}
    .tn-navigation .guest {{ background:transparent; }}
    .tn-sidebar button {{ padding:8px 10px; }}
    .tn-navigation button {{ padding:9px 10px; }}
    .tn-navigation .running button {{ padding:7px 8px; font-weight:600; }}
    .tn-navigation .running .close-page {{ min-width:24px; padding:5px; font-size:1.15em;
        background:transparent; border-color:transparent; }}
    .tn-navigation .running .close-page:hover {{ color:#852d20; background:#ffe6d9; }}
    .guest .choices scrollbar {{ background:transparent; }}
    .guest entry, textview, textview text {{
        color:{theme['ink']}; background:{theme['paper']}; caret-color:{theme['ink']};
        font:{size}px {theme['font']}; }}
    .guest entry, .guest textview {{ padding:{max(6,pad//2)}px; border-radius:{radius//2}px;
        border:1px solid {theme['muted']}; }}
    .guest button.public-action, .guest button.public-action:hover {{
        background:#145640; color:#fffefa; font:bold {16 + zoom}px sans-serif;
        padding:10px 14px; border:1px solid #145640; }}
    .guest button.public-action:hover {{ background:#21362e; }}
    selection {{ background:#195eaf; color:white; }}
    .observations label:focus, .review-term:focus, button:focus, entry:focus-within, textview:focus, expander:focus {{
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
    # An inactive pane has no local draft. Rebuild it even on value-only
    # changes, but keep both panes mounted during a theme preview.
    companion = frame.get("companion")
    other = {k: v for k, v in companion.items() if k not in ("theme", "preview", "notice")} if companion else None
    controls = []
    for control in frame["controls"]:
        kind, data = next(iter(control.items()))
        if kind in ("Multiline", "TextField"):
            data = (data["id"], data["label"])
        elif frame.get("local_form") and kind in ("Label", "Status", "Heading"):
            # An echo of the input can change on every keypress.
            data = None
        controls.append((kind, data))
    return (other, frame["kind"], frame["instance"], frame["navigating"], frame["context"],
            frame["title"], frame["rows"], controls, frame.get("public_action"),
            frame.get("public_draft"), frame.get("public_description"), frame.get("language"),
            frame.get("host_language"), frame.get("translation_source"), frame.get("direction"),
            frame.get("allow_label"), frame.get("deny_label"), frame.get("max_edit_bytes"),
            frame.get("action_count"), frame.get("playground"), frame.get("networks"), frame.get("system"), frame.get("running"))


def selection(widget):
    if isinstance(widget, Gtk.TextView):
        buf = widget.get_buffer()
        return tuple(buf.get_iter_at_mark(mark).get_offset()
                     for mark in (buf.get_insert(), buf.get_selection_bound()))
    cursor = widget.get_position()
    bounds = widget.get_selection_bounds()
    return cursor, next((offset for offset in bounds if offset != cursor), cursor)


def restore_selection(widget, positions):
    cursor, anchor = positions
    if isinstance(widget, Gtk.TextView):
        buf = widget.get_buffer()
        buf.select_range(buf.get_iter_at_offset(cursor), buf.get_iter_at_offset(anchor))
    else:
        widget.select_region(anchor, cursor)


def running_apps(desktop, places, pane):
    pages = desktop.frame.get("running", [])
    places.append(label("Running", "heading", "section"))
    if not pages:
        places.append(label("No open apps", "meta"))
    for i, page in enumerate(pages):
        name = page["name"]
        caption = name + (" · suspended" if page["suspended"] else "")
        row = box("running", row=True, spacing=4, sensitive=page["movable"])
        switch = button(caption, pane.command("switch-page", id=i) if pane else lambda: None)
        switch.set_hexpand(True)
        if page["active"]:
            switch.add_css_class("current")
        close = button("×", pane.command("close-page", id=i) if pane else lambda: None, "close-page")
        close.set_tooltip_text("Close " + name)
        close.update_property([Gtk.AccessibleProperty.LABEL], ["Close " + name])
        row.append(switch)
        row.append(close)
        places.append(row)
        desktop.running_buttons.append((switch, close))


def sidebar_content(desktop, pane=None):
    # Network buttons belong to the host, outside Home's control ID space.
    # Exclusive host interactions carry only labels, never guest controls.
    column = box(sensitive=pane is not None)
    places = box("places", spacing=8)
    places.append(label("Networks", "heading"))
    for i, network in enumerate(desktop.frame.get("networks", [])):
        caption = network["label"] + (" · current" if network["current"] else "")
        item = button(caption, pane.command("network", id=i) if pane else lambda: None)
        if network["current"]:
            item.add_css_class("current")
        places.append(item)
        if pane:
            pane.network_buttons.append(item)
    running_apps(desktop, places, pane)
    places.append(label("System", "heading", "section"))
    column.append(places)
    guest = box("guest")
    column.append(guest)
    if pane is None:
        body = box("body", spacing=12)
        for name in desktop.frame["system"]:
            body.append(button(name, lambda: None))
        guest.append(body)
    desktop.sidebar.set_child(column)
    return guest


class Pane:
    """A single host-provided view. Control IDs and widgets are local to this pane."""

    def __init__(self, desktop, frame, focus, active):
        self.desktop = desktop
        self.frame = frame
        self.active = active
        self.targets = {}
        self.network_buttons = []
        self.passive = {}
        self.groups = []
        self.columns = self.list_scroll = None
        body = box("body", spacing=12)
        if not active and desktop.frame.get("playground"):
            self.scroll = desktop.sidebar
            guest = sidebar_content(desktop, self)
            guest.append(body)
        else:
            self.scroll = Gtk.ScrolledWindow(vexpand=True, hscrollbar_policy=Gtk.PolicyType.NEVER)
            self.scroll.get_hadjustment().connect("notify::page-size", desktop.resize)
            guest = self.scroll
            if frame["kind"] != "form":
                self.scroll.add_css_class("host-page")
            self.scroll.set_child(body)
            body.append(label(frame["title"], "title"))
        self.scroll.set_direction(Gtk.TextDirection.RTL if frame.get("direction") == "rtl"
                                  else Gtk.TextDirection.LTR)
        self.body = body
        if desktop.protected:
            return
        if not active:
            source = frame.get("translation_source")
            if source:
                body.append(label(source, "text"))
            if not frame["navigating"]:
                # Focusing an app through its preview must never also press a
                # button under the pointer or change an unfocused draft.
                body.set_sensitive(False)
                body.set_can_target(False)
                click = Gtk.GestureClick(button=1)
                change = self.command("nav")
                click.connect("released", lambda *_: change())
                self.scroll.add_controller(click)
        if frame["kind"] == "form":
            guest.add_css_class("guest")
            self.form(body, focus)
            self.spacing()
        else:
            if frame.get("budget"):
                body.append(label("Shared by all applications on this desktop", "heading"))
                body.append(label(frame["budget"]))
                body.append(label("Choose a profile or adjust the shared budget below. "
                                  "App limits can reduce an individual release’s share.", "meta"))
            rows = frame["rows"]
            actions = frame.get("action_count", len(rows))
            for i, text in enumerate(rows[:actions]):
                item = button(text, self.command("choose", id=i), "row")
                body.append(item)
                self.targets[i] = item
            if actions < len(rows):
                facts = box("observations", spacing=10)
                body.append(facts)
                for text in rows[actions:]:
                    line = label(text)
                    line.set_focusable(True)
                    facts.append(line)

    def command(self, action, **fields):
        if self.active:
            return self.desktop.command(action, **fields)
        if self.frame["navigating"] and action in ("activate", "choose"):
            action = "home-" + action
        elif action not in ("network", "switch-page", "close-page"):
            action, fields = "nav", {}
        desk = self.desktop
        send = desk.command(action, **fields)

        def act():
            if desk.companion and desk.companion.scroll.get_mapped():
                send()
        return act

    def reflow(self):
        width = self.scroll.get_hadjustment().get_page_size()
        if self.columns:
            # Move grid cells in place. Removing the editor loses its focus,
            # current selection and input method during a resize.
            grid, items, rest = self.columns
            size = self.frame["theme"]["size"] + self.desktop.zoom
            wide = width >= max(680, 40 * size)
            layout = grid.get_layout_manager()
            layout.get_layout_child(items).set_column_span(1 if wide else 3)
            layout.get_layout_child(rest).set_properties(column=int(wide), row=int(not wide),
                                                         column_span=2 if wide else 3)
            if self.list_scroll:
                # Make room for several rows when stacked. Leave the editor
                # reachable even when there are dozens of choices.
                self.list_scroll.set_min_content_height(-1)
                self.list_scroll.set_max_content_height(size * (24 if wide else 12))
                self.list_scroll.set_min_content_height(size * (10 if wide else 12))

    def form(self, body, focus):
        controls = self.frame["controls"]
        first = controls[0].get("Group") if controls else None
        stop = 1 + first["count"] if first else 0
        if not (first and first["kind"] == "List"
                and all("Button" in c for c in controls[1:stop])
                and any("Multiline" in c or "TextField" in c for c in controls[stop:])):
            self.group(body, 0, len(controls), focus)
            return
        grid = Gtk.Grid(column_homogeneous=True)
        grid.set_direction(self.scroll.get_direction())
        body.append(grid)
        self.groups.append(body)
        items = box("choices", valign=Gtk.Align.START)
        rest = box()
        grid.attach(items, 0, 0, 3, 1)
        grid.attach(rest, 0, 1, 3, 1)
        self.columns = grid, items, rest
        self.group(items, 0, stop, focus)
        self.group(rest, stop, len(controls), focus)

    def spacing(self):
        pad = self.frame["theme"]["spacing"]
        for group in self.groups:
            group.set_spacing(max(7, pad // 3) if group.has_css_class("panel") else max(9, pad // 2))
        if self.columns:
            grid, _, _ = self.columns
            grid.set_column_spacing(max(10, pad * 2 // 3))
            grid.set_row_spacing(max(9, pad // 2))

    def group(self, body, start, end, focus, role=None):
        controls = self.frame["controls"]
        rows = controls[start:end]
        buttons = sum("Button" in c for c in rows)
        self.groups.append(body)
        actions = body
        if role == "Section" and buttons == len(rows) == 2:
            actions = box(row=True, homogeneous=True, spacing=8)
            body.append(actions)
        elif role == "List" and buttons == len(rows):
            actions = box()
            if self.columns and start == 1 and buttons > 3:
                self.list_scroll = Gtk.ScrolledWindow(
                    child=actions, hscrollbar_policy=Gtk.PolicyType.NEVER,
                    propagate_natural_height=True, overlay_scrolling=False)
                body.append(self.list_scroll)
            else:
                body.append(actions)
        i = start
        while i < end:
            kind, field = next(iter(controls[i].items()))
            if kind == "Group":
                stop = i + 1 + field["count"]
                child = box("panel")
                heading = label(field["label"], "heading", "group-title")
                if field["kind"] == "Details":
                    details = Gtk.Expander(label_widget=heading, child=child)
                    details.set_expanded(i < focus < stop)
                    body.append(details)
                else:
                    if field["label"]:
                        header = box(row=True, spacing=8)
                        header.append(heading)
                        if field["kind"] == "List" and all("Button" in c for c in controls[i+1:stop]):
                            count = label(str(field["count"]), "count")
                            count.set_hexpand(False)
                            header.append(count)
                        child.append(header)
                    body.append(child)
                self.group(child, i + 1, stop, focus, field["kind"])
                i = stop
                continue
            if kind == "Button":
                ident, text = field
                style = "action"
                if role == "List":
                    style = "list-row"
                elif buttons == 1:
                    style = "primary"
                item = button(text, self.command("activate", id=ident), style)
                if style == "list-row" and "\n" in text:
                    list_caption(item.get_child(), text)
                elif style == "primary" or role == "Section":
                    item.get_child().set_xalign(.5)
                if ident == self.frame.get("public_action"):
                    item.add_css_class("public-action")
                actions.append(item)
                self.targets[i] = item
            elif kind in ("Multiline", "TextField"):
                self.editor(body, i, field, kind == "Multiline")
            elif kind == "Address":
                panel = box("panel")
                panel.set_spacing(10)
                panel.append(label(field["label"], "caption"))
                address = label(field["value"], "copy")
                address.set_selectable(not self.desktop.lab_name)
                panel.append(address)
                caption = "Copy address to lab" if self.desktop.lab_name else "Copy address"
                copy = button(caption, self.command("copy", id=field["id"]))
                panel.append(copy)
                self.targets[i] = copy
                body.append(panel)
            else:
                self.passive[i] = label(field, {"Heading":"heading", "Label":"text", "Status":"status"}[kind])
                body.append(self.passive[i])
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
        if self.frame.get("public_draft") == field["id"]:
            editor.update_property([Gtk.AccessibleProperty.DESCRIPTION],
                                   [self.frame["public_description"]])
        replace(editor, field["value"])
        self.targets[i] = editor
        if not self.active:
            editor.set_editable(False)
            editor.set_focusable(False)
            return
        desk = self.desktop
        generation = desk.generation

        def paste_lab_link():
            if desk.ticket is None or generation != desk.generation:
                return
            if value(editor):
                desk.message("Clear this field before pasting a lab link.")
                return
            link = desk.submit({"lab": "paste"})
            if not link:
                desk.message("Choose Copy address to lab in a lab window first.")
                return
            if len(link.encode()) > desk.frame["max_edit_bytes"]:
                desk.message("This link is too long for the field.")
                return
            desk.send("change", id=field["id"], value=link)

        if desk.lab_name or desk.has_copy:
            if desk.lab_name:
                paste = button("Paste lab link", paste_lab_link)
            else:
                paste = button("Paste copied address", self.command("paste-address", id=field["id"]))
            paste.update_property([Gtk.AccessibleProperty.DESCRIPTION], [field["label"]])
            body.append(paste)

        def changed(_):
            if desk.ticket is None or generation != desk.generation:
                return
            text = value(editor)
            limit = desk.frame["max_edit_bytes"]
            if len(text.encode()) > limit:
                desk.ticket, original = None, desk.ticket
                old = next(iter(desk.frame["controls"][i].values()))
                replace(editor, old["value"])
                desk.ticket = original
                desk.message(f"That edit exceeds {limit:,} bytes. The previous text is still here.")
                return
            desk.send("change", id=field["id"], value=text)

        (editor.get_buffer() if multiline else editor).connect("changed", changed)


class TableRow(GObject.Object):
    """Row identity travels with the row through sorting and filtering."""

    __gtype_name__ = "TrustNetworkTableRow"

    def __init__(self, row):
        super().__init__()
        self.key, self.cells = row["key"], row["cells"]
        self.order = [self.order_key(cell) for cell in self.cells]
        self.bind(row)

    def bind(self, row):
        self.action = row["id"]
        self.search = " ".join([*self.cells, row.get("search") or ""]).casefold()

    @staticmethod
    def order_key(cell):
        # Sort e.g. page 2 before page 10, and 3.2 ms before 12 ms.
        if size := re.fullmatch(r"([0-9.]+) (B|KiB|MiB|GiB)(?: \(partial\))?", cell):
            scale = ("B", "KiB", "MiB", "GiB").index(size[2])
            return ("", float(size[1]) * 1024 ** scale, "")
        return tuple(float(part) if i % 2 else part
                     for i, part in enumerate(re.split(r"(\d+(?:\.\d+)?)", cell.casefold())))


class Table:
    """A virtualized native table. Only activation sends a choice to the host."""

    def __init__(self, columns, choose):
        self.stacked = False
        self.columns = columns
        self.view = Gtk.ColumnView(single_click_activate=True, show_row_separators=True)
        self.view.update_property([Gtk.AccessibleProperty.LABEL, Gtk.AccessibleProperty.DESCRIPTION],
                                  ["Activity", "Select a row and press Enter for details. "
                                   "Ctrl+F filters the table. F6 switches between table and details."])
        self.scroll = Gtk.ScrolledWindow(child=self.view, vexpand=True, hexpand=True,
                                         min_content_height=96)
        self.store = Gio.ListStore.new(TableRow)
        self.sorted = Gtk.SortListModel.new(self.store, self.view.get_sorter())
        self.selection = Gtk.SingleSelection(autoselect=False, can_unselect=True)
        self.selection.set_model(self.sorted)
        self.view.set_model(self.selection)
        self.view.connect("activate", self.activate, choose)
        self.rows = []
        self.selected = None
        self.query = ""
        self.anchor = None
        self.pending = False
        self.scroll.get_vadjustment().connect("changed", self.queue_position)
        for i, caption in enumerate(columns):
            factory = Gtk.SignalListItemFactory()
            factory.connect("setup", self.setup)
            factory.connect("bind", self.bind, i)
            column = Gtk.ColumnViewColumn.new(caption, factory)
            column.set_resizable(True)
            column.set_expand(True)
            column.set_fixed_width(max(96, min(200, len(caption) * 10 + 56)))
            column.set_sorter(Gtk.CustomSorter.new(self.compare, i))
            self.view.append_column(column)

    def snapshot(self):
        # Only retain presentation state. Old cells and action IDs may expire.
        columns = list(self.view.get_columns())
        state = {"widths": [col.get_fixed_width() for col in columns]}
        sorter = self.view.get_sorter()
        if hasattr(sorter, "get_primary_sort_column") and (column := sorter.get_primary_sort_column()):
            state["sort"] = (columns.index(column), sorter.get_primary_sort_order())
        first = self.scroll.get_vadjustment()
        count = self.sorted.get_n_items()
        if self.anchor:
            state["anchor"] = self.anchor
        elif count and first.get_upper():
            # Single-line cells give every row the same height. Save the
            # first visible key and fractional offset, never an action index.
            offset = count * first.get_value() / first.get_upper()
            n = min(int(offset), count - 1)
            state["anchor"] = (self.sorted.get_item(n).key, offset - n,
                               self.scroll.get_hadjustment().get_value())
        cursor = self.selection.get_selected_item()
        state["cursor"] = cursor.key if cursor else None
        return state

    def configure(self, state):
        columns = list(self.view.get_columns())
        if not columns or len(state.get("widths", [])) != len(columns):
            return
        for column, width in zip(columns, state["widths"]):
            column.set_fixed_width(width)
        if "sort" in state:
            column, order = state["sort"]
            self.view.sort_by_column(columns[column], order)

    def position(self, key):
        return next((i for i, row in enumerate(self.sorted) if row.key == key),
                    Gtk.INVALID_LIST_POSITION)

    def queue_position(self, adj):
        # GtkListBase can change both the range and the position during
        # allocation. Restore the saved key after GTK finishes that layout.
        if self.anchor and not self.pending:
            self.pending = True
            GLib.idle_add(self.restore_position, adj)

    def restore_position(self, adj):
        self.pending = False
        if not self.anchor or not adj.get_page_size() or not adj.get_upper():
            return GLib.SOURCE_REMOVE
        (key, fraction, x), self.anchor = self.anchor, None
        n = self.position(key)
        if n != Gtk.INVALID_LIST_POSITION:
            adj.set_value((n + fraction) * adj.get_upper() / self.sorted.get_n_items())
            self.scroll.get_hadjustment().set_value(x)
        return GLib.SOURCE_REMOVE

    def focus(self, key):
        pos = self.position(key)
        if pos == Gtk.INVALID_LIST_POSITION:
            return False
        self.selection.set_selected(pos)
        if hasattr(self.view, "scroll_to"):
            self.view.scroll_to(pos, None, Gtk.ListScrollFlags.FOCUS, None)
        else:
            self.view.grab_focus()
        return True

    @staticmethod
    def setup(_, item):
        item.set_child(Gtk.Label(xalign=0, ellipsize=Pango.EllipsizeMode.END))

    def activate(self, _, pos, choose):
        row = self.sorted.get_item(pos)
        if row:
            choose(row.action)

    def bind(self, _, item, i):
        cells = item.get_item().cells
        cell = cells[i].replace("\0", "�")
        if self.stacked and i == 0 and self.columns[0] == "Setting":
            cell += f"\n{cells[1]}  ·  {cells[2]}"
        elif self.stacked and i == 0 and "Policy" in self.columns:
            cell += f"\nWorkers {cells[1]}  ·  CPU {cells[2]}/100 ms"
            cell += f"\nBackground {cells[3]}  ·  {cells[4]}"
        elif self.stacked and i == 0 and len(cells) == 5:
            cell += f"\n{cells[1]}  ·  RSS {cells[3]}"
            if cells[2]:
                cell += f"\nCPU {cells[2]}%  ·  Disk {cells[4]}"
        item.get_child().set_text(cell)
        item.get_child().set_tooltip_text(cell)

    @staticmethod
    def compare(a, b, i):
        return (a.order[i] > b.order[i]) - (a.order[i] < b.order[i])

    def load(self, rows, selected, text, state):
        # Keep the same GTK objects for unchanged events, especially when
        # the newest action is inserted above the visible part of a list.
        existing = {item.key: item for item in self.rows}
        self.rows = []
        parent = None
        for row in rows:
            item = existing.get(row["key"])
            child = row["key"].startswith("Page ") and parent is not None
            # A CPU update may move a release while its pages keep the same
            # RSS. Replace those items too so GTK re-sorts the whole group.
            if item and item.cells == row["cells"] and (not child or item.order == parent):
                item.bind(row)
            else:
                item = TableRow(row)
            # A release and its child pages travel together when a header
            # is sorted. A stable sort keeps the children below the total.
            if row["key"].startswith("Release "):
                parent = item.order
            elif child:
                item.order = parent
            self.rows.append(item)
        self.selected = selected
        previous_count = len(self.store)
        self.filter(text, state.get("cursor") or selected, reveal="anchor" not in state)
        self.anchor = state.get("anchor")
        if len(self.store) == previous_count:
            self.queue_position(self.scroll.get_vadjustment())

    def filter(self, text, cursor=None, reveal=True):
        self.anchor = None
        self.query = text.casefold().strip()
        visible = [row for row in self.rows if self.query in row.search]
        old = list(self.store)
        start, end = 0, 0
        limit = min(len(old), len(visible))
        while start < limit and old[start] is visible[start]:
            start += 1
        while start + end < limit and old[-1 - end] is visible[-1 - end]:
            end += 1
        if start + end < max(len(old), len(visible)):
            self.store.splice(start, len(old) - start - end, visible[start:len(visible) - end])
        position = self.position(cursor or self.selected)
        self.selection.set_selected(position)
        if reveal and position != Gtk.INVALID_LIST_POSITION and hasattr(self.view, "scroll_to"):
            self.view.scroll_to(position, None, Gtk.ListScrollFlags(0), None)


def action_strip(options, choose, active=None):
    """Use horizontal scrolling for long captions, including at high zoom."""
    tabs = active is not None
    strip = box(row=True, spacing=3, accessible_role=Gtk.AccessibleRole.TAB_LIST
                if tabs else Gtk.AccessibleRole.TOOLBAR)
    widgets = {}
    for option in options:
        name = option["label"]
        item = button(name, lambda key=option["id"]: choose(key),
                      accessible_role=Gtk.AccessibleRole.TAB if tabs else Gtk.AccessibleRole.BUTTON)
        item.get_child().set_wrap(False)
        if tabs:
            item.add_css_class("tab")
            item.update_state([Gtk.AccessibleState.SELECTED], [name == active])
            if name == active:
                item.add_css_class("current")
        strip.append(item)
        widgets[name] = item
    scroll = Gtk.ScrolledWindow(child=strip, vscrollbar_policy=Gtk.PolicyType.NEVER)
    return scroll, widgets


def detail_tree(lines):
    """Indented fields are branches. Keep plain text, even for markup-like values."""
    tree = box("fields", spacing=5)
    stack = [(-1, tree)]
    for i, text in enumerate(lines):
        depth = len(text) - len(text.lstrip(" "))
        while depth <= stack[-1][0]:
            stack.pop()
        line = label(text[depth:])
        if i + 1 < len(lines) and lines[i + 1].startswith(" " * (depth + 1)):
            child = box(spacing=5, margin_start=16)
            stack[-1][1].append(Gtk.Expander(label_widget=line, child=child, expanded=True))
            stack.append((depth, child))
        else:
            line.set_focusable(True)
            stack[-1][1].append(line)
    return tree


class Inspector:
    """Private side panel. The application and the host have separate actions."""

    def __init__(self, desk):
        self.desk = desk
        self.widget = box("inspector", spacing=5, hexpand=True)
        self.title = label("", "heading", "brand")
        self.status = label("", "meta", "status")
        self.widget.append(self.title)
        self.widget.append(self.status)
        self.filter = Gtk.SearchEntry(placeholder_text="Filter displayed rows")
        self.filter.update_property([Gtk.AccessibleProperty.LABEL], ["Filter displayed rows"])
        self.filter.set_tooltip_text("Ctrl+F · Filter displayed rows. Enter moves to the results.")
        self.filter.connect("search-changed", self.search)
        self.filter.connect("activate", lambda _: self.focus_row())
        self.widget.append(self.filter)
        self.panes = Gtk.Paned(orientation=Gtk.Orientation.VERTICAL, wide_handle=True, vexpand=True,
                               shrink_start_child=False, shrink_end_child=False)
        self.widget.append(self.panes)
        self.details = Gtk.Expander(label="Details", expanded=True)
        self.detail_scroll = Gtk.ScrolledWindow(child=self.details, min_content_height=72,
                                               hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.panes.set_end_child(self.detail_scroll)
        self.data = self.table = None
        self.sections = self.destinations = self.tabs = self.tools = {}
        self.link = Gtk.Entry(placeholder_text="Application or catalog link · Enter to review")
        self.link.set_max_length(4000)
        self.link.connect("activate", self.review_link)
        self.widget.insert_child_after(self.link, self.status)
        self.history = {}
        self.by_tab = {}
        self.compact = False
        self.switch = button("Show table", self.toggle)
        self.widget.insert_child_after(self.switch, self.filter)
        self.show_details = False
        self.layout = None
        keys = Gtk.EventControllerKey()
        keys.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.key)
        self.widget.add_controller(keys)
        self.title.set_tooltip_text("Ctrl+Page Up and Ctrl+Page Down switch tabs. "
                                   "Ctrl+F filters rows. F6 moves between table and details.")
        self.detail_offset = 0
        self.detail_scroll.get_vadjustment().connect("changed", self.restore_detail)

    def review_link(self, field):
        if self.desk.inspector is self and self.data.get("link"):
            self.desk.send("application-link", value=field.get_text())

    def key(self, _, key, code, state):
        focused = self.desk.window.get_focus()
        if self.desk.inspector is not self or self.desk.protected:
            return False
        ctrl = state & Gdk.ModifierType.CONTROL_MASK
        if ctrl and key in (Gdk.KEY_f, Gdk.KEY_F):
            self.show_details = False
            self.reflow()
            self.filter.grab_focus()
        elif ctrl and key in (Gdk.KEY_Page_Up, Gdk.KEY_Page_Down):
            items = self.tabs or self.destinations
            tabs = list(items)
            if self.data["active"] not in tabs:
                return False
            i = tabs.index(self.data["active"]) + (1 if key == Gdk.KEY_Page_Down else -1)
            items[tabs[i % len(tabs)]].emit("clicked")
        elif focused in self.tabs.values() and key in (Gdk.KEY_Left, Gdk.KEY_Right, Gdk.KEY_Home, Gdk.KEY_End):
            tabs = list(self.tabs.values())
            i = tabs.index(focused) + (1 if key == Gdk.KEY_Right else -1)
            tabs[{Gdk.KEY_Home: 0, Gdk.KEY_End: -1}.get(key, i % len(tabs))].grab_focus()
        elif key == Gdk.KEY_F6:
            here = focused and focused.is_ancestor(self.detail_scroll)
            self.show_details = bool(self.data["details"]) and not here
            self.reflow()
            if self.show_details:
                self.details.grab_focus()
            else:
                self.focus_row()
        else:
            return False
        return True

    def focus_row(self):
        item = self.table.selection.get_selected_item() or self.table.sorted.get_item(0)
        if not item or not self.table.focus(item.key):
            self.filter.grab_focus()

    def restore_detail(self, adj):
        if self.detail_offset and adj.get_page_size() and adj.get_upper() > adj.get_page_size():
            adj.set_value(self.detail_offset)
            self.detail_offset = 0

    def search(self, entry):
        if self.table and self.table.query != entry.get_text().casefold().strip():
            self.table.filter(entry.get_text())

    def toggle(self):
        self.show_details = not self.show_details
        self.reflow()
        if self.show_details:
            self.details.grab_focus()
        else:
            self.focus_row()

    def reflow(self):
        if not self.table:
            return
        full = self.data.get("workspace")
        wide = full and not self.compact
        orientation = Gtk.Orientation.HORIZONTAL if wide else Gtk.Orientation.VERTICAL
        if self.panes.get_orientation() != orientation:
            self.panes.set_orientation(orientation)
            self.panes.set_position(-1)
        # On a phone the same resource values fit in one multiline cell.
        stacked = self.compact and (self.data["active"] in ("Running", "Installed") or
                                    (self.data["active"] == "App limits" and len(self.data["columns"]) >= 3))
        if stacked != getattr(self.table, "stacked", False):
            self.table.stacked = stacked
            for i, col in enumerate(self.table.view.get_columns()):
                col.set_visible(not stacked or i == 0)
            self.table.store.items_changed(0, len(self.table.store), len(self.table.store))
        both = bool(self.data["details"] and self.data["columns"])
        self.switch.set_visible(self.compact and both)
        self.switch.get_child().set_text("Show table" if self.show_details else "Show details")
        table = bool(self.data["columns"]) and not (self.compact and both and self.show_details)
        self.filter.set_visible(table)
        self.table.scroll.set_visible(table)
        self.detail_scroll.set_visible(bool(self.data["details"]) and (not self.compact or not table))

    def remember(self, focused):
        data = self.data
        if data is None:
            return
        state = self.table.snapshot()
        state.update(text=self.filter.get_text(), selected=data["selected"],
                     details=self.show_details, expanded=self.details.get_expanded(),
                     offset=self.detail_scroll.get_vadjustment().get_value())
        if focused:
            for key, widget in [("table", self.table.view), ("search", self.filter),
                                ("detail", self.detail_scroll)]:
                if focused == widget or focused.is_ancestor(widget):
                    state["focus"] = key
                    break
        if not data.get("workspace") or data.get("tabs"):
            self.by_tab[data["active"]] = state
        ident = data["selection_id"]
        self.history.pop(ident, None)
        self.history[ident] = state
        if len(self.history) > 33:
            self.history.pop(next(iter(self.history)))

    def display(self, data):
        previous = self.data
        if previous == data:
            return
        focused = self.desk.window.get_focus()
        self.remember(focused)
        self.data = data
        self.title.set_text(data["title"])
        self.link.set_visible(bool(data.get("link")))
        if not data.get("link"):
            self.link.set_text("")
        self.status.set_text(data["status"])
        current = data["active"]
        restoring = data["selection_id"] in self.history
        opening = not restoring and data.get("parent_id") is None
        if opening:
            self.history.clear()
            self.by_tab.clear()
        state = self.history.get(data["selection_id"], self.by_tab.get(current, {})).copy()
        if previous and not restoring and previous["title"] != data["title"] and previous["active"] == current:
            state.pop("text", None)
            self.filter.set_text("")
        change = opening or not previous or previous["active"] != current or previous["columns"] != data["columns"]
        if change and not restoring and data.get("workspace") and not data.get("tabs"):
            state = {}
        fresh = state.get("selected") != data["selected"]
        if fresh:
            # A newly opened event inherits the current query and sort. Its
            # own cursor, details and scroll position start at the selection.
            from_table = not change and state.get("focus") == "table"
            state = {k: state[k] for k in ("text", "sort", "widths") if k in state}
            if from_table:
                state.update(focus="table", cursor=data["selected"])
        if change or restoring:
            query = state.get("text", "")
            if query != self.filter.get_text():
                self.filter.set_text(query)
        # Retired controls must never send an old ID using a newer ticket.
        def choose(key):
            if self.desk.inspector is self and self.data is data and not self.desk.protected:
                self.desk.send("inspect-choose", id=key)

        target = None
        marker = self.status
        for group, active in [("sections", data.get("section")), ("destinations", current),
                              ("tabs", current), ("tools", None)]:
            old = getattr(self, group)
            if previous:
                self.widget.remove(getattr(self, group + "_scroll"))
                if focused in old.values():
                    target = (group, focused.get_child().get_text())
            strip, widgets = action_strip(data.get(group, []), choose, active)
            if group == "sections":
                # The application and its resize listener are hidden in the
                # full workspace. This strip spans the remaining allocation.
                strip.get_hadjustment().connect("notify::page-size", self.desk.resize)
            setattr(self, group, widgets)
            setattr(self, group + "_scroll", strip)
            self.widget.insert_child_after(strip, marker)
            strip.set_visible(bool(widgets))
            marker = strip
        if change or (restoring and previous["selection_id"] != data["selection_id"]):
            table = Table(data["columns"], lambda key: self.table is table and self.choose(key))
            table.configure(state)
            self.table = table
            self.panes.set_start_child(table.scroll)
            change = True
        self.choose = choose
        if change or previous["rows"] != data["rows"] or fresh:
            follow = data["follow"] and not data["selected"] and not change
            if follow:
                state.pop("anchor", None)
            self.table.load(data["rows"], data["selected"], self.filter.get_text(), state)
            if follow:
                self.table.scroll.get_vadjustment().set_value(0)
        if change or previous["details"] != data["details"] or fresh:
            self.details.set_child(detail_tree(data["details"]))
            self.details.set_expanded(state.get("expanded", True))
            self.detail_offset = state.get("offset", 0)
            if not self.detail_offset:
                self.detail_scroll.get_vadjustment().set_value(0)
            self.show_details = state.get("details", bool(data["selected"]))
        self.reflow()
        if state.get("focus") == "table":
            if not self.table.scroll.get_visible():
                self.details.grab_focus()
            elif not self.table.focus(state.get("cursor")):
                # An expired event cannot pass focus to the next row.
                self.filter.grab_focus()
        elif state.get("focus") == "search" and self.filter.get_visible():
            if not focused or not focused.is_ancestor(self.filter):
                self.filter.grab_focus()
        elif state.get("focus") == "detail" and self.detail_scroll.get_visible():
            self.details.grab_focus()
        elif target:
            group, name = target
            (getattr(self, group).get(name) or self.tabs.get(current)
             or self.destinations.get(current) or self.title).grab_focus()


class Desktop:
    def __init__(self, submit, lab_name=None):
        self.submit = submit
        self.lab_name = lab_name
        title = f"{lab_name} · Trust Network lab" if lab_name else "Trust Network"
        self.window = Gtk.Window(title=title, default_width=890, default_height=740)
        self.window.connect("close-request", self.close)
        self.provider = Gtk.CssProvider()
        Gtk.StyleContext.add_provider_for_display(self.window.get_display(), self.provider,
                                                  Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)
        self.frame = self.ticket = self.pending = None
        self.render_ns = None
        self.preview_timeout = None
        self.generation = self.zoom = 0
        self.has_copy = False
        self.root = box()
        self.window.set_child(self.root)
        self.sidebar_hidden = False
        self.toolbar()
        self.companion = None
        self.resize_pending = False
        self.inspector = None
        self.manager_layout = None
        self.split = Gtk.Paned(wide_handle=True, vexpand=True, shrink_start_child=False,
                               shrink_end_child=False)
        self.root.append(self.split)
        self.workspace = box(row=True, vexpand=True)
        self.split.set_start_child(self.workspace)
        self.sidebar = Gtk.ScrolledWindow(visible=False, hexpand=False,
                                          hscrollbar_policy=Gtk.PolicyType.NEVER)
        self.sidebar.set_css_classes(["tn-navigation", "tn-sidebar"])
        self.sidebar.get_hadjustment().connect("notify::page-size", self.resize)
        self.workspace.append(self.sidebar)
        self.content = box(hexpand=True)
        self.workspace.append(self.content)
        self.notice = label("", "notice")
        self.root.append(self.notice)
        keys = Gtk.EventControllerKey()
        keys.set_propagation_phase(Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.key)
        self.window.add_controller(keys)

    def close(self, *_):
        if not self.lab_name:
            self.send("quit")
        return False

    def toolbar(self):
        if self.lab_name:
            lab = box("toolbar", row=True, spacing=8)
            lab.append(label(f"{self.lab_name}  ·  Disposable lab", "brand"))
            lab.append(button("Restart", lambda: self.submit({"lab": "restart"})))
            lab.append(button("Quit lab", lambda: self.submit({"lab": "quit"})))
            self.root.append(lab)
        bar = box("bar", row=True)
        self.bar = bar
        brand_row = box(row=True, spacing=10)
        bar.append(brand_row)
        try:
            gi.require_foreign("cairo")
        except ImportError:
            pass
        else:
            icon = Gtk.DrawingArea(content_width=30, content_height=30)
            icon.set_draw_func(mark)
            brand_row.append(icon)
        brand = label("Trust Network", "brand")
        brand.set_hexpand(False)
        brand_row.append(brand)
        self.identity = label("", "meta")
        brand_row.append(self.identity)
        options = box(row=True, spacing=8)
        bar.append(options)
        self.language = button("", lambda: self.send("language"))
        self.language.set_tooltip_text("Language / Idioma · F8")
        options.append(self.language)
        self.theme = button("", lambda: self.send("theme"))
        options.append(self.theme)
        self.root.append(bar)
        self.tools = box("toolbar", row=True)
        self.tools.set_spacing(6)
        self.sidebar_toggle = button("Show sidebar", self.toggle_sidebar, "nav")
        self.sidebar_toggle.set_visible(False)
        self.sidebar_toggle.set_focus_on_click(False)
        self.tools.append(self.sidebar_toggle)
        for text, action in (("Back", "back"), ("Home · F2", "nav"), ("Host · F10", "host")):
            item = button(text, lambda a=action: self.send(a), "nav")
            self.tools.append(item)
            if action == "nav":
                self.nav = item
            elif action == "host":
                self.host = item
            else:
                self.back = item
        self.inspect = button("Inspect · F12", lambda: self.inspect.get_visible()
                              and self.send("inspect"), "nav")
        self.inspect.set_tooltip_text("Inspect application · F12")
        self.inspect.update_property([Gtk.AccessibleProperty.LABEL], ["Inspect application · F12"])
        self.inspect.set_focus_on_click(False)
        self.tools.append(self.inspect)
        self.root.append(self.tools)
        self.release = label("", "meta", "release")
        self.root.append(self.release)
        self.preview = box("toolbar", row=True)
        self.preview.set_spacing(6)
        self.preview.append(label("Appearance preview", "meta"))
        for text, action in (("Save", "theme-save"), ("Discard", "theme-cancel"),
                             ("Reset", "theme-reset")):
            self.preview.append(button(text, lambda a=action: self.send(a)))
        self.root.append(self.preview)
        for row in (options, self.preview):
            item = row.get_first_child()
            while item:
                item.set_focus_on_click(False)
                item = item.get_next_sibling()

    def style(self):
        self.provider.load_from_data(css(self.frame["theme"], self.zoom).encode())
        if hasattr(self, "scroll"):
            self.reflow()

    def key(self, _, key, code, state):
        if self.ticket is None:
            return True
        if key == Gdk.KEY_Escape:
            self.send("deny" if self.protected else "back")
        elif key == Gdk.KEY_F12 and self.inspect.get_visible():
            self.send("inspect")
        elif key == Gdk.KEY_F8 and self.language.get_visible():
            self.send("language")
        elif state & Gdk.ModifierType.CONTROL_MASK and key in (Gdk.KEY_plus, Gdk.KEY_equal,
                                                               Gdk.KEY_minus, Gdk.KEY_0):
            self.zoom = 0 if key == Gdk.KEY_0 else max(-2, min(10, self.zoom + (-1 if key == Gdk.KEY_minus else 1)))
            self.style()
            if self.protected and self.allow is not None:
                self.build(0)
        elif self.protected and key == Gdk.KEY_F6 and self.terms:
            self.focus_term(0)
        elif self.protected and key in (Gdk.KEY_Tab, Gdk.KEY_ISO_Left_Tab) and self.window.get_focus() in self.terms:
            back = key == Gdk.KEY_ISO_Left_Tab or state & Gdk.ModifierType.SHIFT_MASK
            self.focus_term(self.terms.index(self.window.get_focus()) + (-1 if back else 1))
        elif (self.frame.get("playground") and self.companion and key == Gdk.KEY_Tab
              and state & Gdk.ModifierType.CONTROL_MASK):
            # Most recently used first. The OS owns Alt+Tab.
            for i, page in enumerate(self.frame.get("running", [])):
                if page["movable"] and not page["active"]:
                    self.send("switch-page", id=i)
                    break
        elif key == Gdk.KEY_F2 and self.frame.get("playground"):
            if self.companion and not self.sidebar_hidden:
                focused = self.window.get_focus()
                if focused and focused.is_ancestor(self.sidebar):
                    (self.return_focus or self.sidebar_toggle).grab_focus()
                else:
                    self.return_focus = focused
                    self.sidebar.child_focus(Gtk.DirectionType.TAB_FORWARD)
        elif not self.protected and self.host.get_visible() and key in (Gdk.KEY_F2, Gdk.KEY_F10):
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

    def with_render_time(self, response):
        # No additional round trip. An edit reusing the existing widgets,
        # a host review and Home have no foreground app build to report.
        if self.render_ns is not None and response.get("ticket") == self.frame["ticket"]:
            return dict(response, render_ns=self.render_ns)
        return response

    def toggle_sidebar(self):
        if self.ticket is None or not self.frame.get("playground"):
            return
        focused = self.window.get_focus()
        if focused and focused.is_ancestor(self.sidebar):
            (self.return_focus or self.sidebar_toggle).grab_focus()
        self.sidebar_hidden = not self.sidebar_hidden
        self.reflow()

    def command(self, action, **fields):
        # A callback from a removed button cannot consume a newer ticket.
        generation = self.generation

        def act():
            if generation == self.generation:
                self.send(action, **fields)
        return act

    def language_focus(self, prev, frame):
        # GTK may put the focus on the GtkText inside a GtkEntry.
        focused = self.window.get_focus()
        if (not focused or frame["kind"] not in ("form", "list")
                or any(prev.get(key) != frame.get(key) for key in
                       ("kind", "instance", "mode", "context", "navigating", "release_digest"))):
            return frame["focus"], None
        for i, widget in self.targets.items():
            if widget != focused and not focused.is_ancestor(widget):
                continue
            if frame["kind"] == "list":
                # Tab moves locally. Row indices have meaning only in the same list.
                if prev["title"] == frame["title"] and prev["rows"] == frame["rows"]:
                    return i, None
                return frame["focus"], None
            kind, old = next(iter(prev["controls"][i].items()))
            for index, control in enumerate(frame["controls"]):
                new = control.get(kind)
                if not new:
                    continue
                if kind == "Button":
                    if new[0] == old[0]:
                        return index, None
                elif new["id"] == old["id"]:
                    if kind != "Address" and new["value"] == value(widget):
                        return index, selection(widget)
                    return index, None
        return frame["focus"], None

    def clear_private_preview(self):
        self.preview_timeout = None
        if self.inspector:
            panel = self.inspector.data
            if "preview_ms" in panel:
                panel["details"] = []
                self.inspector.details.set_child(None)
                self.inspector.status.set_text("Private preview expired")
                # Refresh from the host when idle. A pending input already
                # has a response on the way and owns the only live ticket.
                if self.ticket is not None:
                    self.send("refresh")
        return GLib.SOURCE_REMOVE

    def display(self, frame):
        self.render_ns = None
        if self.preview_timeout is not None:
            GLib.source_remove(self.preview_timeout)
            self.preview_timeout = None
            if self.inspector:
                self.inspector.data["details"] = []
                self.inspector.details.set_child(None)
        prev = self.frame
        busy = frame["kind"] == "progress"
        if busy:
            frame.update({key: prev[key] for key in ("context", "theme", "mode", "instance")})
            frame.update(title=frame["notice"], focus=0, preview=False, navigating=False, can_inspect=True)
            ticket = frame["ticket"]

            def refresh():
                if self.ticket == ticket:
                    self.send("refresh")
                return GLib.SOURCE_REMOVE
            GLib.timeout_add(100, refresh)
        self.bar.set_sensitive(not busy)
        self.frame = frame
        self.ticket = None
        kind = frame["kind"]
        self.protected = kind in ("review", "file")
        themed = self.pending and self.pending.startswith("theme")
        # Rebuild every review after reflow. This retires callbacks, resets
        # scroll progress and starts a fresh delay with cancellation focused.
        same = (prev and not self.protected
                and (busy or themed or self.pending in ("change", "copy", "paste-address",
                                                "inspect", "inspect-choose", "sample"))
                and structure(prev) == structure(frame))
        if not prev or prev["theme"] != frame["theme"]:
            self.style()
        self.host_language = frame.get("host_language", "en")
        self.actual_language = frame.get("language", "en")
        local = frame.get("local_form", False)
        playground = frame.get("playground", False)
        self.inspect.set_visible(bool(frame.get("can_inspect")) and not (self.protected or local))
        panel = frame.get("inspector") if self.inspect.get_visible() else None
        # The host workspace has no worker page. Keep only presentation state
        # while it is in Running, never its widgets, rows or action bindings.
        same_context = prev and prev["context"] == frame["context"]
        manager = any(row.get("page") is None for row in frame.get("running", []))
        if not same_context or (not manager and not busy):
            self.manager_layout = None
        elif not panel and self.inspector and self.inspector.data.get("workspace"):
            self.inspector.remember(self.window.get_focus())
            self.manager_layout = (self.inspector.history, self.inspector.by_tab)
        returning = panel and panel.get("workspace") and self.manager_layout
        if not panel or not same_context or returning:
            if self.inspector:
                self.split.set_end_child(None)
                self.inspector = None
        if panel:
            if not self.inspector:
                self.inspector = Inspector(self)
                if returning:
                    if panel["selection_id"] in self.manager_layout[0]:
                        self.inspector.history, self.inspector.by_tab = self.manager_layout
                    self.manager_layout = None
                self.split.set_end_child(self.inspector.widget)
            self.inspector.display(panel)
            if panel.get("live") and not busy:
                ticket = frame["ticket"]

                def sample():
                    if self.ticket == ticket and self.window.get_mapped():
                        self.send("sample")
                    return GLib.SOURCE_REMOVE
                GLib.timeout_add(1100, sample)
            if "preview_ms" in panel:
                self.preview_timeout = GLib.timeout_add(panel["preview_ms"], self.clear_private_preview)
        self.language.set_visible(kind != "file" and not local)
        self.nav.set_visible(not local and not playground)
        self.host.set_visible(not local and not (playground and self.protected))
        self.back.set_visible(not (playground and self.protected))
        self.sidebar_toggle.set_visible(playground)
        self.back.get_child().set_text("Cancel edits" if local else "Back")
        self.language.get_child().set_text(frame.get("requested_language", self.host_language).upper() + " · F8")
        identity = [frame["mode"], frame["context"]]
        if not self.protected:
            identity.append(self.actual_language)
            if self.host_language != self.actual_language:
                identity.append("Host " + self.host_language)
            identity.append(frame.get("translation_source"))
        self.identity.set_text("  ·  ".join(part for part in identity if part))
        digest = frame.get("release_digest") if kind == "form" else None
        self.release.set_text("Release  ·  " + digest if digest else "")
        self.release.set_visible(bool(digest))
        self.nav.get_child().set_text("Return · F2" if frame["navigating"] else "Home · F2")
        self.tools.set_visible(playground or not self.protected)
        self.theme.set_visible(kind != "file")
        self.theme.get_child().set_text("Try Journal" if frame["theme"]["compact"] else "Try Compact")
        self.preview.set_visible(frame["preview"] and kind != "file")
        self.message(frame["notice"])
        if self.pending == "copy" and frame.get("copied"):
            if self.lab_name:
                self.message("Link copied. Choose Paste lab link in any lab window.")
            else:
                self.window.get_clipboard().set(frame["copied"])
                self.has_copy = True
        if same:
            self.active.frame = frame
            if themed and kind == "form":
                self.active.spacing()
            if self.companion:
                self.companion.frame = frame["companion"]
                if themed:
                    self.companion.spacing()
            for i, control in enumerate(frame["controls"]):
                if local and i in self.passive:
                    self.passive[i].set_text(next(iter(control.values())).replace("\0", "�"))
                field = control.get("Multiline") or control.get("TextField")
                if field and value(self.targets[i]) != field["value"]:
                    replace(self.targets[i], field["value"])
        else:
            focus = frame["focus"]
            positions = None
            if prev and self.pending == "language":
                focus, positions = self.language_focus(prev, frame)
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
            if positions is not None:
                restore_selection(self.targets[focus], positions)
        # A newly inserted status widget can be missed by a reader watching
        # the editor. Announce changed text once without moving focus.
        if (kind == "form" and prev and prev["kind"] == "form"
                and frame["instance"] == prev["instance"] and frame["context"] == prev["context"]
                and hasattr(self.window, "announce")):
            old = {c["Status"] for c in prev["controls"] if "Status" in c}
            changed = dict.fromkeys(c["Status"] for c in frame["controls"]
                                    if c.get("Status") and c["Status"] not in old)
            if changed:
                self.window.announce("\n".join(changed).replace("\0", "�"),
                                     Gtk.AccessibleAnnouncementPriority.LOW)
        self.ticket = frame["ticket"]
        self.pending = None
        if panel or (prev and "inspector" in prev):
            self.reflow()
        if panel and panel.get("workspace") and (not prev or not prev.get("inspector", {}).get("workspace")):
            (self.inspector.tabs.get(panel["active"]) or self.inspector.destinations.get(panel["active"])
             or self.inspector.filter).grab_focus()

    def message(self, text):
        self.notice.set_text(text)
        self.notice.set_visible(bool(text))

    def build(self, focus):
        self.generation += 1
        self.file_choices = {}
        self.notes_choices = {}
        self.file_entry = None
        self.terms = []
        self.cancel = self.allow = self.decisions = None
        self.return_focus = None
        self.running_buttons = []
        while child := self.content.get_first_child():
            self.content.remove(child)
        frame = self.frame
        self.companion = None
        start = time.perf_counter_ns()
        self.active = Pane(self, frame, focus, True)
        if frame["kind"] == "form" and not frame["navigating"] and frame.get("release_digest"):
            self.render_ns = time.perf_counter_ns() - start
        self.scroll = self.active.scroll
        self.targets, self.passive = self.active.targets, self.active.passive
        self.columns, self.list_scroll = self.active.columns, self.active.list_scroll
        other = frame.get("companion")
        playground = frame.get("playground")
        if other:
            self.companion = Pane(self, other, other["focus"], False)
        elif playground:
            sidebar_content(self)
        if self.protected:
            self.content.append(label("Host review  ·  " + frame["context"] + "  ·  "
                                      + self.actual_language, "alert"))
            self.content.append(self.scroll)
            self.review(self.active.body)
            self.reflow()
            return
        if other and not playground:
            home, page = (self.active, self.companion) if frame["navigating"] else (self.companion, self.active)
            row = box(row=True)
            row.append(home.scroll)
            row.append(page.scroll)
            self.content.append(row)
        else:
            self.content.append(self.scroll)
        self.reflow()
        if self.targets:
            target = self.targets.get(focus, next(iter(self.targets.values())))
            if isinstance(target, Gtk.Entry):
                target.grab_focus_without_selecting()
                target.set_position(-1)
            else:
                target.grab_focus()

    def resize(self, *_):
        # The adjustment changes during allocation. Wait for both panes to
        # finish before hiding a sibling and requesting the new width.
        if not self.resize_pending:
            self.resize_pending = True
            GLib.idle_add(self.reflow)

    def wide(self):
        # The host supplies the same thresholds in text columns as the
        # terminal. Estimate a column at 10 px for the default 16 px UI.
        # On return from System Manager the hidden application can still
        # report zero width. It now owns the entire window again.
        width = self.content.get_width() if self.inspector else self.root.get_width()
        return width >= self.active.frame["split_columns"] * 10 * (16 + self.zoom) / 16

    def reflow(self):
        self.resize_pending = False
        # Use the whole allocation, independent of either pane's current
        # width. Resizing never sends a key, rebuilds a form or spends a ticket.
        width = self.workspace.get_width()
        total = self.root.get_width()
        compact_bar = total < 36 * (16 + self.zoom)
        self.inspect.get_child().set_text("F12" if compact_bar else "Inspect · F12")
        full = bool(self.inspector and self.inspector.data.get("workspace"))
        tray_open = self.frame.get("playground") and not self.sidebar_hidden
        self.content.set_visible(not full)
        self.workspace.set_visible(not full or bool(tray_open))
        if self.inspector:
            stacked = total < 46 * (16 + self.zoom)
            orientation = Gtk.Orientation.VERTICAL if stacked and not full else Gtk.Orientation.HORIZONTAL
            layout = (orientation, full, bool(tray_open))
            if self.inspector.layout != layout and total > 0:
                self.inspector.layout = layout
                self.split.set_orientation(orientation)
                self.split.set_position(self.split.get_height() * 2 // 5 if stacked else total // 2)
            if full and tray_open:
                width = total
                self.split.set_position(min(240, total * 35 // 100))
            self.inspector.compact = stacked
            self.inspector.reflow()
        self.bar.set_orientation(Gtk.Orientation.VERTICAL if compact_bar else Gtk.Orientation.HORIZONTAL)
        self.bar.set_spacing(6 if compact_bar else 12)
        frame = self.active.frame
        playground = frame.get("playground", False)
        self.sidebar.set_visible(playground and not self.sidebar_hidden)
        if playground:
            # Only the user changes visibility. Leave most of even a narrow
            # window for the application, and let long labels wrap.
            tray = min(round(250 * (16 + self.zoom) / 16), width * 35 // 100)
            self.sidebar.set_size_request(tray, -1)
            self.sidebar_toggle.get_child().set_text("Show sidebar" if self.sidebar_hidden else "Hide sidebar")
            if self.decisions:
                available = width if self.sidebar_hidden else width - tray
                self.decisions.set_orientation(Gtk.Orientation.VERTICAL if available < 24 * (16 + self.zoom)
                                               else Gtk.Orientation.HORIZONTAL)
        elif self.companion:
            column = 10 * (16 + self.zoom) / 16
            split = self.wide()
            home = self.active if frame["navigating"] else self.companion
            page = self.companion if frame["navigating"] else self.active
            if not split and self.companion.scroll.get_visible():
                focused = self.window.get_focus()
                if focused and focused.is_ancestor(self.companion.scroll):
                    target = self.targets.get(frame["focus"], self.nav)
                    target.grab_focus()
            self.companion.scroll.set_visible(split)
            page.scroll.set_hexpand(True)
            home.scroll.set_hexpand(not split)
            columns = frame["home_columns"]
            home.scroll.set_size_request(round(columns * column) if split else -1, -1)
            if split:
                home.scroll.add_css_class("tn-sidebar")
            else:
                home.scroll.remove_css_class("tn-sidebar")
        if self.companion:
            self.companion.reflow()
        self.active.reflow()

    def focus_term(self, index):
        if 0 <= index < len(self.terms):
            term = self.terms[index]
            term.grab_focus()
            adj = self.scroll.get_vadjustment()
            adj.set_value(0 if index == 0 else term.get_allocation().y + term.get_parent().get_allocation().y)
        else:
            self.cancel.grab_focus()

    def file_fields(self, body, question):
        # Choice values come from the host. A literal path or description can
        # have exactly the same spelling as a command in the line adapter.
        if question["entry"]:
            editor = Gtk.Entry()
            editor.update_property([Gtk.AccessibleProperty.LABEL], [question["label"]])
            body.append(editor)
            self.targets[0] = editor
            generation = self.generation

            def answer():
                if generation == self.generation:
                    text = editor.get_text()
                    limit = question["max_bytes"]
                    if len(text.encode()) > limit or any(ord(c) < 32 or 127 <= ord(c) < 160 for c in text):
                        self.message(f"Enter one line of up to {limit:,} bytes.")
                        return
                    self.send("answer", answer={"text": text})

            self.file_entry = button(question["entry"], answer, "allow")
            body.append(self.file_entry)
            editor.connect("activate", lambda _: answer())
            editor.grab_focus()
        for choice, caption in question["choices"]:
            item = button(caption, self.command("answer", answer=choice))
            item.update_property([Gtk.AccessibleProperty.DESCRIPTION], [question["label"]])
            self.file_choices[choice] = item
            body.append(item)
        if not question["entry"]:
            self.cancel.grab_focus()

    def review(self, body):
        frame = self.frame
        file = frame["kind"] == "file"
        terms = box("terms")
        terms.set_spacing(9)
        for row in frame["rows"]:
            # Focus a plain container. A selectable label can publish a
            # primary selection just by receiving keyboard focus.
            line = box("review-term", accessible_role=Gtk.AccessibleRole.LABEL)
            line.set_focusable(True)
            line.update_property([Gtk.AccessibleProperty.LABEL], [row])
            line.append(label(row))
            terms.append(line)
            self.terms.append(line)
        if frame["rows"]:
            body.append(terms)
        self.decisions = decisions = box("decisions", row=True)
        decisions.set_spacing(10)
        self.content.append(decisions)
        cancel = button(frame.get("deny_label") or "Cancel", self.command("deny"))
        decisions.append(cancel)
        self.cancel = cancel
        hint = label("", "meta")
        decisions.append(hint)
        if file:
            question = frame["question"]
            body.append(label(question["label"]))
            if not question["review"]:
                self.file_fields(body, question)
                return
            captions = dict(question["choices"])
            cancel = button(captions["decline"], self.command("answer", answer="decline"))
            decisions.append(cancel)
            self.file_choices["decline"] = cancel
        caption = captions["accept"] if file else frame.get("allow_label")
        if not caption:
            cancel.grab_focus()
            return
        positive = self.command("answer", answer="accept") if file else self.command("allow")
        allow = button(caption, lambda: allow.get_sensitive() and positive(), "allow")
        gated = [allow]
        if not file and frame.get("notes_choices"):
            # Keep the decision row narrow even at large text sizes. Only
            # host-provided actions for this review appear in the menu.
            menu = Gtk.MenuButton(label="Notes access")
            options = box()
            options.set_spacing(6)
            for action, title in frame["notes_choices"]:
                submit = self.command(action)
                item = button(title, lambda send=submit: menu.get_sensitive() and send())
                item.get_child().set_max_width_chars(28)
                options.append(item)
                self.notes_choices[action] = item
            menu.set_popover(Gtk.Popover(child=options))
            decisions.append(menu)
            gated.extend([menu, *self.notes_choices.values()])
        decisions.append(allow)
        if file:
            self.file_choices["accept"] = allow
        topic = question["label"] if file else next(iter(frame["rows"]), frame["title"])
        description = "Host review. " + frame["context"] + ". " + self.actual_language + ". " + topic
        if self.terms:
            description += " Press F6 for the terms. Tab moves to the next line."
        for decision in (cancel, *gated):
            decision.update_property([Gtk.AccessibleProperty.DESCRIPTION], [description])
        cancel.grab_focus()
        self.allow = allow
        for decision in gated:
            decision.set_sensitive(False)
        generation = self.generation
        adj = self.scroll.get_vadjustment()
        ready = False

        def gate(*_):
            visible = adj.get_page_size()
            bottom = visible > 0 and adj.get_value() + visible >= adj.get_upper() - 1
            hint.set_text("" if bottom else "Scroll to the end")
            for decision in gated:
                decision.set_sensitive(ready and bottom and generation == self.generation)

        def arm():
            nonlocal ready
            ready = True
            gate()
            return GLib.SOURCE_REMOVE

        adj.connect("changed", gate)
        adj.connect("value-changed", gate)
        # Do not carry a double click through to the next approval.
        GLib.timeout_add(500, arm)


def main(lab_name=None):
    if not Gdk.Display.get_default():
        raise SystemExit("A local display is required for --gui")
    loop = GLib.MainLoop()

    def receive(*_):
        line = sys.stdin.buffer.readline()
        if not line:
            loop.quit()
            return GLib.SOURCE_REMOVE
        first = desktop.frame is None
        desktop.display(json.loads(line))
        if first:
            # Measure and map the actual toolbar and form together.
            desktop.window.present()
        return GLib.SOURCE_CONTINUE

    def submit(response):
        response = desktop.with_render_time(response)
        if not lab_name and response.get("action") != "answer" and desktop.frame["kind"] != "file":
            response["watch"] = True
        print(json.dumps(response, ensure_ascii=False), flush=True)
        if response.get("lab") == "paste":
            # Another participant can copy a link while this field is open.
            # Fetch it before spending the live ticket on an ordinary edit.
            line = sys.stdin.buffer.readline()
            if line:
                return json.loads(line)["lab_link"]
            loop.quit()
        elif "lab" in response or response["action"] == "quit":
            loop.quit()
        elif response["action"] == "change":
            # No service call can follow a change. Consume the accepted draft
            # before processing another keystroke in the same native widget.
            receive()

    desktop = Desktop(submit, lab_name)
    desktop.window.connect("close-request", lambda _: loop.quit())
    GLib.io_add_watch(sys.stdin, GLib.PRIORITY_DEFAULT, GLib.IO_IN | GLib.IO_HUP, receive)
    loop.run()
    desktop.window.destroy()


if __name__ == "__main__":
    main()
