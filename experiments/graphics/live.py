"""Local GTK display for reviewed synthetic packages only."""
import json
from pathlib import Path
import statistics
import subprocess
import sys
import time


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
    picture.update_property([Gtk.AccessibleProperty.LABEL], [name["label"]])
    surface.append(picture)
    actions = Gtk.Box(spacing=6)
    surface.append(actions)
    review = Gtk.Box(spacing=6)
    review.append(Gtk.Label(label="Host review · Keep this snapshot in memory until exit?"))
    box.append(review)
    timer = None
    last = 0
    waiting = []
    samples = []

    def painted(clock):
        while waiting:
            samples.append((time.monotonic_ns() - waiting.pop()) / 1e6)

    def tick():
        nonlocal timer, last
        timer = None
        now = time.monotonic_ns()
        elapsed = (now - last) // 1_000_000
        last += elapsed * 1_000_000
        event("tick", elapsed)
        return False

    def refresh():
        nonlocal timer, last
        status = link.status
        surface.set_visible(not status["review"])
        header.set_visible(not status["review"])
        review.set_visible(status["review"])
        pause.set_label("Resume" if status["paused"] else "Pause")
        save.set_label("Replace snapshot" if status["saved"] else "Save")
        if link.pixels:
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
        start = time.monotonic_ns()
        link.send(action, *args)
        if action in ("pointer", "choose", "pan", "pause") and link.pixels:
            waiting[:] = [start]
        refresh()
        if action == "save":
            deny.grab_focus()
        if action in ("allow", "deny"):
            save.grab_focus()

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
    button(review, "Keep", "allow")
    for i, node in enumerate(link.nodes[5::2]):
        button(actions, node["text"], "choose", i)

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
        initial = picture.get_paintable()
        actions.get_first_child().emit("clicked")
        assert link.pixels and picture.get_paintable() != initial
        pump()
        save.emit("clicked")
        assert review.get_visible() and not picture.is_visible()
        deny.emit("clicked")
        assert not link.status["saved"] and surface.get_visible()
        pump()
        if not samples:
            print("No GTK after-paint signal on the private display")
        win.destroy()
    else:
        loop.run()
    if samples:
        print("Input to GTK after-paint ms", len(samples), "samples, median", statistics.median(samples),
              "p95", sorted(samples)[(len(samples)*95-1)//100])


if __name__ == "__main__":
    connection = Link(Path("target/graphics/release/live"), Path(sys.argv[1]))
    try:
        show(connection)
    finally:
        connection.close()
