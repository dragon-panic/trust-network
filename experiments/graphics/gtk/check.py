"""Replay the kit's reviewed JSON diagnostics in GTK 4 on a private display."""
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, str(Path("tests/fixtures").resolve()))
from participants import require_offline


def raster(frame):
    width, height = frame["width"], frame["height"]
    images = {asset["id"]: asset for asset in frame["images"]}
    clips = [(0, 0, width, height)]
    clear, background = frame["commands"][0]
    assert clear == "clear" and background[3] == 255
    pixels = bytearray(background) * (width * height)

    def blend(x, y, color):
        offset = (y * width + x) * 4
        a = color[3]
        for i in range(3):
            pixels[offset+i] = (color[i] * a + pixels[offset+i] * (255-a) + 127) // 255

    for op, *args in frame["commands"][1:]:
        left, top, right, bottom = clips[-1]
        if op == "pop":
            assert len(clips) > 1
            clips.pop()
            continue
        if op == "line":
            x, y, u, v, color = args
            dx, dy = abs(u-x), abs(v-y)
            error = dx - dy
            while True:
                if left <= x < right and top <= y < bottom:
                    blend(x, y, color)
                if (x, y) == (u, v):
                    break
                twice = 2 * error
                if twice >= -dy:
                    error -= dy
                    x += 1 if u > x else -1
                if twice <= dx:
                    error += dx
                    y += 1 if v > y else -1
            continue

        if op == "sprite":
            ident, x, y, w, h, flip = args
            image = images[ident]
            iw, ih = image["width"], image["height"]
        elif op == "rect":
            x, y, w, h, color = args
        elif op == "clip":
            x, y, w, h = args
        else:
            raise ValueError(op)
        left, top = max(x, left), max(y, top)
        right, bottom = min(x+w, right), min(y+h, bottom)
        if op == "clip":
            clips.append((left, top, right, bottom))
        elif op == "rect" and color[3] == 255:
            row = bytes(color) * (right-left)
            for j in range(top, bottom):
                start = (j * width + left) * 4
                pixels[start:start+len(row)] = row
        else:
            for j in range(top, bottom):
                for i in range(left, right):
                    if op == "sprite":
                        sx = (2 * (i-x) + 1) * iw // (2*w)
                        sy = (2 * (j-y) + 1) * ih // (2*h)
                        index = 4 * (sy * iw + (iw-1-sx if flip else sx))
                        color = image["rgba"][index:index+4]
                    blend(i, j, color)
    assert len(clips) == 1
    return bytes(pixels)


def check_raster():
    black = [0, 0, 0, 255]
    rgba = raster(dict(width=3, height=1, images=[], commands=[
        ["clear", black], ["clip", 1, 0, 2, 1], ["clip", 0, 0, 2, 1],
        ["rect", 0, 0, 3, 1, [255, 0, 0, 128]], ["pop"],
        ["line", 2, 0, -1, 0, [0, 255, 0, 128]], ["pop"]]))
    assert rgba == bytes(black + [64, 128, 0, 255] + [0, 128, 0, 255])


SPANISH = {
    "ridge": "Molino de viento en la cresta", "ford": "Molino de agua junto al vado",
    "mon": "Lunes, 9 cajas", "tue": "Martes, 14 cajas", "wed": "Miércoles, 12 cajas",
    "thu": "Jueves, 21 cajas", "fri": "Viernes, 17 cajas", "sat": "Sábado, 25 cajas",
    "sun": "Domingo, 15 cajas",
}


def check_view(frame, rgba):
    import gi
    gi.require_version("Gtk", "4.0")
    from gi.repository import Gtk, Gdk, GLib

    def settle():
        loop = GLib.MainLoop()
        GLib.timeout_add(120, loop.quit)
        loop.run()

    surface = frame["view"]["createSurface"]
    nodes = {node["id"]: node for node in surface["components"]}
    title, area, listing = (nodes[key] for key in nodes["root"]["children"])
    width, height = frame["width"], frame["height"]
    assert area["scaling"] == "contain"
    assert (area["logicalWidth"], area["logicalHeight"]) == (width, height)
    assert listing["children"] == area["companionActions"]
    texture = Gdk.MemoryTexture.new(width, height, Gdk.MemoryFormat.R8G8B8A8,
                                    GLib.Bytes.new(rgba), 4 * width)
    picture = Gtk.Picture(paintable=texture, focusable=True, content_fit=Gtk.ContentFit.CONTAIN)
    alt = area["@accessibility"]
    picture.set_alternative_text(alt["label"])
    picture.update_property([Gtk.AccessibleProperty.DESCRIPTION], [alt["description"]])

    window = Gtk.Window(default_width=880, default_height=650)
    root = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
    window.set_child(root)
    host = Gtk.Box()
    root.append(host)
    zoom = Gtk.ToggleButton(label="Zoom")
    contrast = Gtk.ToggleButton(label="High contrast")
    for control in (zoom, contrast):
        host.append(control)
    scroll = Gtk.ScrolledWindow(vexpand=True)
    root.append(scroll)
    content = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=6)
    scroll.set_child(content)
    content.append(Gtk.Label(label=title["text"]))
    content.append(picture)
    actions, buttons = [], {}
    for key in listing["children"]:
        button = Gtk.Button(label=nodes[nodes[key]["child"]]["text"])
        button.connect("clicked", lambda _, ident: actions.append(ident), key)
        content.append(button)
        buttons[key] = button

    css = Gtk.CssProvider()
    css.load_from_data(b".contrast, .contrast button {background: black; color: white;}"
                       b".large label {font-size: 200%;}")
    styles = Gtk.StyleContext
    styles.add_provider_for_display(window.get_display(), css, Gtk.STYLE_PROVIDER_PRIORITY_APPLICATION)

    def resize(control):
        factor = 2 if control.get_active() else 1
        picture.set_size_request(width * factor, height * factor)
        if factor == 2:
            content.add_css_class("large")
        else:
            content.remove_css_class("large")

    resize(zoom)
    zoom.connect("toggled", resize)
    contrast.connect("toggled", lambda toggle: content.add_css_class("contrast")
                     if toggle.get_active() else content.remove_css_class("contrast"))
    try:
        window.present()
        settle()
        assert picture.get_mapped() and picture.get_content_fit() == Gtk.ContentFit.CONTAIN
        assert picture.get_accessible_role() == Gtk.AccessibleRole.IMG
        assert picture.get_alternative_text() == alt["label"]
        assert Gtk.test_accessible_has_property(picture, Gtk.AccessibleProperty.DESCRIPTION)
        assert picture.grab_focus()
        before = picture.get_height()
        zoom.set_active(True)
        contrast.set_active(True)
        settle()
        # Broadway without a browser may not deliver another frame tick.
        # Allocate the scrolled child at GTK's measured minimum in that case.
        if picture.get_height() == before:
            w = content.measure(Gtk.Orientation.HORIZONTAL, -1).minimum
            h = content.measure(Gtk.Orientation.VERTICAL, w).minimum
            content.allocate(w, h, -1, None)
        assert window.get_focus() == picture, window.get_focus()
        assert picture.get_height() > before, (before, picture.get_height())
        assert host.get_mapped() and not host.is_ancestor(scroll)
        assert not actions
        for key, button in buttons.items():
            assert content.child_focus(Gtk.DirectionType.TAB_FORWARD)
            assert window.get_focus() == button
            button.set_label(SPANISH[key])
            settle()
            assert window.get_focus() == button and button.get_label() == SPANISH[key]
            color = button.get_color()
            assert min(color.red, color.green, color.blue) > .99
            button.emit("clicked")
        assert actions == listing["children"]
        assert picture.get_paintable() == texture
        print(surface["surfaceId"], "mapped, focused, zoomed, high contrast, Spanish captions", actions)
    finally:
        styles.remove_provider_for_display(window.get_display(), css)
        window.destroy()


def main():
    require_offline()
    check_raster()
    with tempfile.TemporaryDirectory() as work:
        directory = Path(work)
        fonts = directory / "fonts.conf"
        fonts.write_text(f"<fontconfig><dir>/usr/share/fonts</dir><cachedir>{work}</cachedir></fontconfig>")
        os.environ.update(XDG_RUNTIME_DIR=work, GDK_BACKEND="broadway", BROADWAY_DISPLAY=":4",
                          GTK_A11Y="test", FONTCONFIG_FILE=str(fonts))
        display = directory / "display"
        daemon = subprocess.Popen(["gtk4-broadwayd", "--unixsocket", display, ":4"])
        try:
            for _ in range(200):
                assert daemon.poll() is None, "Broadway stopped"
                if display.is_socket():
                    break
                time.sleep(.01)
            assert display.is_socket()
            fixtures = Path(__file__).resolve().parents[1] / "fixtures"
            for name in ("valley", "chart"):
                path = fixtures / f"{name}.json"
                frame = json.loads(path.read_bytes())
                rgba = raster(frame)
                digest = sha256(rgba).hexdigest()
                assert digest == path.with_suffix(".sha256").read_text().strip(), (name, digest)
                print(name, digest)
                check_view(frame, rgba)
        finally:
            daemon.terminate()
            daemon.wait(timeout=5)


if __name__ == "__main__":
    main()
