"""Local GTK display for reviewed synthetic packages only."""
from collections import deque
import json
from pathlib import Path
import subprocess
import sys
import time


class PaintLog:
    """Pair each changed input frame with at most one GTK after-paint signal."""
    def __init__(self, pixels):
        self.pixels = pixels
        self.pending = None
        self.rows = deque(maxlen=256)
        self.count = 0

    def update(self, action, start, pixels, size, **details):
        changed = bool(pixels) and self.pixels != pixels
        if changed:
            self.pixels = pixels
            self.finish("replaced")
        if action in ("blur", "save"):
            self.finish("hidden")
        if action in ("pointer", "choose", "pan", "pause"):
            self.count += 1
            row = dict(input=self.count, action=action, viewport=size, **details,
                       outcome="unchanged" if pixels else "no frame")
            self.rows.append(row)
            if changed:
                self.pending = row, start
        return changed

    def finish(self, outcome, now=None):
        if self.pending:
            row, start = self.pending
            row["outcome"] = outcome
            if now is not None:
                row["gtk_after_paint_ms"] = (now - start) / 1e6
            self.pending = None


class Link:
    def __init__(self, program, package):
        self.child = subprocess.Popen([program, package], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.nodes = json.loads(self.child.stdout.readline())["createSurface"]["components"]
        self.area = self.nodes[2]
        self.width = self.area["logicalWidth"]
        self.height = self.area["logicalHeight"]
        self.receive()

    def receive(self):
        self.status = json.loads(self.child.stdout.readline())
        size = self.status["length"]
        assert size in (0, self.width * self.height * 4)
        self.pixels = self.child.stdout.read(size)
        assert len(self.pixels) == size

    def send(self, action, a=0, b=0, w=0, h=0, *, ticket=None):
        data = [self.status["ticket"] if ticket is None else ticket, action, a, b, w, h]
        self.child.stdin.write((json.dumps(data) + "\n").encode())
        self.child.stdin.flush()
        self.receive()

    def close(self):
        self.child.stdin.close()
        assert self.child.wait(timeout=3) == 0


def show(link, test=False):
    import gi
    gi.require_version("Gtk", "4.0")
    gi.require_version("Gdk", "4.0")
    from gi.repository import Gdk, GLib, Gtk
    loop = GLib.MainLoop()
    win = Gtk.Window(title="Local drawing trial")
    win.set_default_size(900, 640)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    win.set_child(box)
    header = Gtk.Box(spacing=8)
    box.append(header)
    surface = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
    box.append(surface)
    name = link.area["@accessibility"]
    surface.append(Gtk.Label(label=name["label"] + "  ·  " + name["description"], wrap=True))
    picture = Gtk.Picture(can_shrink=True, focusable=True, vexpand=True)
    picture.set_content_fit(Gtk.ContentFit.CONTAIN)
    picture.set_alternative_text(name["label"])
    picture.update_property([Gtk.AccessibleProperty.DESCRIPTION], [name["description"]])
    surface.append(picture)
    scroll = Gtk.ScrolledWindow(vscrollbar_policy=Gtk.PolicyType.NEVER)
    actions = Gtk.Box(spacing=6)
    scroll.set_child(actions)
    surface.append(scroll)
    review = Gtk.Box(spacing=6)
    question = "Host review · Keep this snapshot in memory until exit?"
    review.append(Gtk.Label(label=question, wrap=True))
    box.append(review)
    timer = None
    last = 0
    log = PaintLog(link.pixels)
    focus = deque(maxlen=256)
    reviews = deque(maxlen=256)
    review_count = 0
    entry_focus = None
    companions = link.area["companionActions"]

    def painted(clock):
        log.finish("after-paint", time.monotonic_ns())

    def tick():
        nonlocal timer, last
        timer = None
        now = time.monotonic_ns()
        elapsed = (now - last) // 1_000_000
        last += elapsed * 1_000_000
        event("tick", elapsed)
        return False

    def refresh(changed=True):
        nonlocal timer, last
        status = link.status
        surface.set_visible(not status["review"])
        header.set_visible(not status["review"])
        review.set_visible(status["review"])
        pause.set_label("Resume" if status["paused"] else "Pause")
        save.set_label("Replace snapshot" if status["saved"] else "Save")
        if changed:
            texture = Gdk.MemoryTexture.new(link.width, link.height, Gdk.MemoryFormat.R8G8B8A8,
                                            GLib.Bytes.new(link.pixels), link.width * 4)
            picture.set_paintable(texture)
        if status["ticks"] and timer is None and not test:
            if not last:
                last = time.monotonic_ns()
            timer = GLib.timeout_add(16, tick)
        if not status["ticks"]:
            if timer is not None:
                GLib.source_remove(timer)
            last, timer = 0, None

    def event(action, *args):
        nonlocal entry_focus, review_count
        start = time.monotonic_ns()
        reviewing = link.status["review"]
        link.send(action, *args)
        details = {}
        if action == "choose":
            details["companion"] = companions[args[0]]
        elif action == "pointer":
            details["point"] = args[:2]
        elif action == "pan":
            details["delta"] = args[0]
        refresh(log.update(action, start, link.pixels, [picture.get_width(), picture.get_height()],
                           paused=link.status["paused"], **details))
        if not reviewing and link.status["review"]:
            deny.grab_focus()
            entry_focus = names.get(win.get_focus())
        if reviewing and not link.status["review"] and action in ("allow", "deny"):
            save.grab_focus()
            review_count += 1
            reviews.append(dict(after_input=log.count, decision="keep" if action == "allow" else "cancel",
                                entered=entry_focus, returned=names.get(win.get_focus())))

    def button(parent, caption, action, *args):
        widget = Gtk.Button(label=caption)
        widget.connect("clicked", lambda _: event(action, *args))
        parent.append(widget)
        return widget

    header.append(Gtk.Label(label="Host · temporary trial"))
    save = button(header, "Save", "save")
    pause = button(header, "Pause", "pause")
    pause.set_visible(link.status["ticks"])
    deny = button(review, "Cancel", "deny")
    allow = button(review, "Keep", "allow")
    for control in (deny, allow):
        control.update_property([Gtk.AccessibleProperty.DESCRIPTION], [question])
    names = {save: "save", pause: "pause", picture: "picture", deny: "cancel", allow: "keep"}
    for i, node in enumerate(link.nodes[5::2]):
        names[button(actions, node["text"], "choose", i)] = companions[i]

    def focused(window, _):
        # Record only controls in this trial, never key values or other windows.
        widget = window.get_focus()
        if widget in names:
            focus.append(dict(after_input=log.count, control=names[widget]))

    win.connect("notify::focus-widget", focused)

    def click(_, count, x, y):
        picture.grab_focus()
        event("pointer", int(x), int(y), picture.get_width(), picture.get_height())

    def press(_, key, *unused):
        if key == Gdk.KEY_Escape:
            save.grab_focus()
        elif key in (Gdk.KEY_Left, Gdk.KEY_Right):
            event("pan", -16 if key == Gdk.KEY_Left else 16)
        else:
            return False
        return True

    pointer = Gtk.GestureClick()
    pointer.connect("pressed", click)
    pointer.connect("released", lambda *_: event("pointer-up"))
    picture.add_controller(pointer)
    keys = Gtk.EventControllerKey()
    keys.connect("key-pressed", press)
    keys.connect("key-released", lambda *_: event("release"))
    picture.add_controller(keys)
    win.connect("notify::is-active", lambda *_: event("focus" if win.is_active() else "blur"))
    win.connect("close-request", lambda *_: loop.quit())
    refresh()
    win.present()
    win.get_frame_clock().connect("after-paint", painted)
    if test:
        def pump():
            end = time.monotonic() + .15
            while time.monotonic() < end:
                GLib.MainContext.default().iteration(False)
                time.sleep(.002)
        pump()
        assert win.get_mapped()
        if link.status["background"]:
            event("focus")
        assert picture.get_alternative_text() == name["label"]
        assert Gtk.test_accessible_has_property(picture, Gtk.AccessibleProperty.DESCRIPTION)
        assert picture.grab_focus()
        for index, node in enumerate(link.nodes[5::2]):
            assert surface.child_focus(Gtk.DirectionType.TAB_FORWARD)
            assert win.get_focus().get_label() == node["text"], index
            assert focus[-1]["control"] == companions[index]
        initial = picture.get_paintable()
        actions.get_first_child().emit("clicked")
        assert link.pixels and picture.get_paintable() != initial
        assert log.rows[-1]["companion"] == companions[0]
        pump()
        for decision in (deny, allow):
            selected = link.pixels
            save.emit("clicked")
            assert review.get_visible() and not picture.is_visible()
            assert win.get_focus() == deny
            assert focus[-1] == dict(after_input=log.count, control="cancel")
            assert Gtk.test_accessible_has_property(decision, Gtk.AccessibleProperty.DESCRIPTION)
            decision.emit("clicked")
            assert link.status["saved"] == (decision == allow)
            assert surface.get_visible() and win.get_focus() == save
            assert link.pixels == selected
            pump()
            assert focus[-1] == dict(after_input=log.count, control="save")
            assert reviews[-1] == dict(after_input=log.count, decision=names[decision],
                                       entered="cancel", returned="save")
        win.destroy()
    else:
        loop.run()
    log.finish("closed")
    print(json.dumps(dict(label=name["label"], inputs=log.count, recent=list(log.rows),
                          focus=list(focus), review_count=review_count, reviews=list(reviews))))


if __name__ == "__main__":
    connection = Link(Path("target/graphics/release/live"), Path(sys.argv[1]))
    try:
        show(connection)
    finally:
        connection.close()
