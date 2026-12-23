"""Check an optional Linux frontend with synthetic input. No guest or service."""
import gi

gi.require_version("Gtk", "4.0")
from gi.repository import GLib, Gtk  # noqa: E402

if not Gtk.init_check():
    raise SystemExit("A local display is required for the GTK window check")

window = Gtk.Window(title="Trust Network · Publisher display check")
window.set_default_size(420, 220)
box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
window.set_child(box)
box.append(Gtk.Label(label="My feed · Offline test"))
edit = Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD_CHAR, vexpand=True)
draft = "Come see the roses.\nFriday 🌹"
edit.get_buffer().set_text(draft)
box.append(edit)
publish = Gtk.Button(label="Post to my feed")
box.append(publish)
loop = GLib.MainLoop()
result = []


def activate(_button):
    buf = edit.get_buffer()
    result.append((window.get_mapped(), buf.get_text(*buf.get_bounds(), True)))
    loop.quit()


def check():
    publish.emit("clicked")
    return GLib.SOURCE_REMOVE


publish.connect("clicked", activate)
GLib.timeout_add(500, check)
window.present()
loop.run()
window.destroy()
assert result == [(True, draft)], result
print("GTK 4 window mapped, multiline text preserved on activation")
