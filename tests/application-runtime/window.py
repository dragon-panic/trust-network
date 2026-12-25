"""Map the GTK renderer with scripted frames. No services or clipboard writes."""
import copy
import json
import os
from pathlib import Path
import runpy
import time
from unittest.mock import Mock, patch

HERE = Path(__file__).resolve().parent
UI = runpy.run_path(HERE.parents[1] / "runtime/tn-app/src/desktop/console/window.py")
Gtk, Gdk, GLib = (UI[key] for key in ("Gtk", "Gdk", "GLib"))
if not Gdk.Display.get_default():
    raise SystemExit("A local GTK display is required")

JOURNAL = dict(compact=False, ink="#21362e", muted="#52655b", accent="#145640",
               paper="#faf9f3", panel="#fffefa", soft="#e6eee2", font="serif",
               size=18, spacing=24, radius=14)
COMPACT = dict(compact=True, ink="#e7eef0", muted="#abc2cd", accent="#a0e4ca",
               paper="#17222c", panel="#1d2c38", soft="#284038", font="sans-serif",
               size=15, spacing=12, radius=4)


def pump(ms=100):
    until = time.monotonic() + ms / 1000
    while time.monotonic() < until:
        if not GLib.MainContext.default().iteration(False):
            time.sleep(.002)


def capture(window, name):
    """Optionally save just the synthetic window, without reading the screen."""
    directory = os.getenv("TN_WINDOW_SHOTS")
    if directory:
        view = Gtk.WidgetPaintable.new(window)
        snapshot = Gtk.Snapshot.new()
        view.snapshot(snapshot, window.get_width(), window.get_height())
        texture = window.get_native().get_renderer().render_texture(snapshot.to_node())
        assert texture.save_to_png(str(Path(directory) / (name + ".png")))


def children(widget):
    yield widget
    child = widget.get_first_child()
    while child:
        yield from children(child)
        child = child.get_next_sibling()


def click(widget, text):
    next(w for w in children(widget) if isinstance(w, Gtk.Button)
         and w.get_child().get_text() == text).emit("clicked")


def check():
    composer = json.loads((HERE / "publisher-composer.json").read_bytes())
    draft = composer["events"][0]["Change"][1]
    address = json.loads((HERE.parents[1] / "interop/publications.json").read_bytes())["home"]
    sent = []

    def submit(response):
        sent.append(response)
        if response["action"] == "change":
            frame = copy.deepcopy(desk.frame)
            frame["ticket"] += 1
            for row in frame["controls"]:
                field = row.get("Multiline") or row.get("TextField")
                if field and field["id"] == response["id"]:
                    field["value"] = response["value"]
            if response["value"] == "Move":
                frame["controls"].insert(0, dict(Status="Moved the editor"))
            if response["value"] == "Close":
                frame.update(kind="list", controls=[], focus=0, rows=["Home"])
            desk.display(frame)

    desk = UI["Desktop"](submit)
    window = desk.window

    def allocate():
        if os.environ.get("GDK_BACKEND") == "broadway":
            # Without a remote browser Broadway can leave the frame clock
            # idle. Allocate test widgets explicitly and check their minimum.
            width, height = desk.root.get_size_request()
            assert desk.root.measure(Gtk.Orientation.HORIZONTAL, -1).minimum <= width
            desk.root.allocate(width, height, -1, None)

    def reach_end():
        # The size of the scrolled child can still change as GTK lays out
        # wrapped labels. Use the real shortcut again if the end has moved.
        pump(550)
        for _ in range(10):
            desk.key(None, Gdk.KEY_End, 0, 0)
            pump(60)
            if desk.allow.get_sensitive():
                return
        adj = desk.scroll.get_vadjustment()
        raise AssertionError((adj.get_page_size(), adj.get_value(), adj.get_upper()))

    # Do not take keyboard input from a person using the same display.
    # The test invokes its own widget actions and key handler directly.
    window.set_focusable(False)
    # A tiling window manager can ignore set_default_size. Allocate the
    # actual widgets in a bounded viewport inside the mapped window.
    window.set_child(None)
    viewport = Gtk.Fixed()
    window.set_child(viewport)
    viewport.put(desk.root, 0, 0)
    desk.root.set_size_request(820, 710)
    try:
        frame = dict(ticket=1, kind="form", title="Publisher", context="Mira",
                     mode="Simulation", instance=1, navigating=False, notice="",
                     release_digest="ab" * 32,
                     preview=False, theme=JOURNAL, public_action=20, public_draft=116, max_edit_bytes=4000,
                     public_description="Personal feed. Anyone can read and keep these posts.",
                     controls=composer["controls"], rows=[], focus=2)
        desk.display(frame)
        window.present()
        for _ in range(80):
            pump(50)
            if window.get_mapped() and desk.root.get_width():
                break
        assert window.get_mapped() and not sent
        assert desk.release.get_parent() == desk.root and desk.release.get_visible()
        assert frame["release_digest"] in desk.release.get_text()
        editor = desk.targets[2]
        buf = editor.get_buffer()
        buf.set_text(draft)
        assert sent == [dict(ticket=1, action="change", id=116, value=draft)]
        pump()
        capture(desk.root, "journal")
        buf.select_range(buf.get_start_iter(), buf.get_iter_at_offset(4))
        desk.theme.emit("clicked")
        assert sent[-1] == dict(ticket=2, action="theme")
        desk.display(dict(desk.frame, ticket=3, preview=True, theme=COMPACT))
        desk.key(None, Gdk.KEY_plus, 0, Gdk.ModifierType.CONTROL_MASK)
        desk.root.set_size_request(375, 580)
        pump(300)
        allocate()
        assert desk.root.get_width() == 375, (desk.root.get_width(), desk.root.get_height())
        assert window.get_focus() == editor and desk.targets[2] == editor
        assert buf.get_text(*buf.get_selection_bounds(), True) == draft[:4]
        assert UI["value"](editor) == draft
        capture(desk.root, "compact")
        click(desk.preview, "Save")
        assert sent[-1] == dict(ticket=3, action="theme-save")
        desk.display(dict(desk.frame, ticket=4, preview=False))
        first = desk.targets[3]
        assert first.has_css_class("public-action")
        first.emit("clicked")
        first.emit("clicked")
        assert sent[3:] == [dict(ticket=4, action="activate", id=20)]
        review = dict(frame, ticket=5, kind="review", controls=[], title="Save this post?",
                      allow_label="Allow", deny_label="Cancel",
                      rows=["The service can read this text.", draft] + ["Review line"] * 50)
        desk.display(review)
        assert not desk.release.get_visible() and not desk.release.get_text()
        allocate()
        pump(600)
        allow = desk.allow
        first.emit("clicked")
        allow.emit("clicked")
        assert len(sent) == 4 and not allow.get_sensitive()
        desk.key(None, Gdk.KEY_F6, 0, 0)
        assert window.get_focus() == desk.terms[0]
        assert desk.key(None, Gdk.KEY_Tab, 0, 0)
        assert window.get_focus() == desk.terms[1]
        assert desk.key(None, Gdk.KEY_ISO_Left_Tab, 0, Gdk.ModifierType.SHIFT_MASK)
        assert window.get_focus() == desk.terms[0]
        assert desk.key(None, Gdk.KEY_Tab, 0, Gdk.ModifierType.SHIFT_MASK)
        assert window.get_focus() == desk.cancel
        assert not allow.get_sensitive()
        reach_end()
        desk.theme.emit("clicked")
        desk.display(dict(review, ticket=6, preview=True, theme=COMPACT))
        allocate()
        pump()
        assert desk.allow != allow and not desk.allow.get_sensitive()
        allow.emit("clicked")
        assert len(sent) == 5
        reach_end()
        allow = desk.allow
        allow.emit("clicked")
        assert sent[-1] == dict(ticket=6, action="allow")
        desk.display(dict(review, ticket=7, title="Publish this post?",
                          rows=["Publisher  ·  Mira’s personal feed", draft, "Everyone can read and keep a copy.",
                                "Cancel to leave the saved post private."]))
        allow.emit("clicked")
        desk.allow.emit("clicked")
        assert len(sent) == 6
        pump(550)
        capture(desk.root, "review")
        assert desk.key(None, Gdk.KEY_F6, 0, 0)
        for term in desk.terms:
            assert window.get_focus() == term
            assert desk.key(None, Gdk.KEY_Tab, 0, 0)
        assert window.get_focus() == desk.cancel and len(sent) == 6
        desk.key(None, Gdk.KEY_Escape, 0, 0)
        assert sent[-1] == dict(ticket=7, action="deny")
        link = dict(Address=dict(id=24, label="Feed link", value=address))
        desk.display(dict(frame, ticket=8, controls=[link], focus=0))
        assert not desk.terms and desk.allow is None and desk.cancel is None
        desk.targets[0].emit("clicked")
        assert sent[-1] == dict(ticket=8, action="copy", id=24)
        clipboard = Mock()
        with patch.object(window, "get_clipboard", return_value=clipboard):
            desk.display(dict(desk.frame, ticket=9, copied=address))
        clipboard.set.assert_called_once_with(address)
        desk.key(None, Gdk.KEY_F2, 0, 0)
        assert sent[-1] == dict(ticket=9, action="nav")
        desk.display(dict(frame, ticket=10, kind="list", controls=[], rows=["Files", "Reader"], focus=1))
        desk.targets[1].emit("clicked")
        assert sent[-1] == dict(ticket=10, action="choose", id=1)
        reader = [dict(TextField=dict(id=100, label="Address", value="")),
                  dict(Button=[2, "Read public edition or work"]),
                  dict(Group=dict(label="More", kind="Details", count=2)),
                  dict(Heading="Reading"), dict(Status="<b>Plain text</b>")]
        desk.display(dict(frame, ticket=11, instance=2, public_action=None, title="Reader", controls=reader, focus=0))
        click(desk.content, "Paste copied address")
        assert sent[-1] == dict(ticket=11, action="paste-address", id=100)
        reader = copy.deepcopy(reader)
        reader[0]["TextField"]["value"] = address
        desk.display(dict(desk.frame, ticket=12, controls=reader))
        assert UI["value"](desk.targets[0]) == address
        desk.key(None, Gdk.KEY_F10, 0, 0)
        assert sent[-1] == dict(ticket=12, action="host")
        prompt = dict(frame, kind="file", title="Files", controls=[], ticket=13,
                      question=dict(label="Choose file", entry="Continue", choices=[],
                                    review=False, max_bytes=4096), rows=["Choose a local file."])
        desk.display(prompt)
        desk.targets[0].set_text("photo.png")
        desk.targets[0].emit("activate")
        assert sent[-1] == dict(ticket=13, action="answer", answer={"text":"photo.png"})
        desk.display(dict(prompt, ticket=14, question=dict(
            label="Share photo.png?", entry=None, choices=[["decline", "No"], ["accept", "Yes"]],
            review=True, max_bytes=4096)))
        allocate()
        pump(600)
        desk.allow.emit("clicked")
        assert sent[-1] == dict(ticket=14, action="answer", answer="accept")
        desk.display(dict(frame, ticket=15, controls=[reader[0]], focus=0))
        old = desk.targets[0]
        old.set_text("Move")
        pump()
        assert UI["value"](desk.targets[1]) == "Move"
        count = len(sent)
        old.set_text("Stale")
        assert len(sent) == count
        new = desk.targets[1]
        new.set_text("")
        assert sent[-1]["value"] == ""
        new.set_text("Close")
        pump()
        count = len(sent)
        new.set_text("Stale")
        assert desk.frame["kind"] == "list" and len(sent) == count
        # Translation can move the field and replace its widget. Keep both
        # selection ends with its live ID, even if the frame suggests a button.
        english = copy.deepcopy(frame)
        english["controls"][2]["Multiline"]["value"] = draft
        desk.display(dict(english, ticket=20))
        editor = desk.targets[2]
        buf = editor.get_buffer()
        buf.select_range(buf.get_iter_at_offset(3), buf.get_iter_at_offset(8))
        assert desk.key(None, Gdk.KEY_F8, 0, 0)
        assert sent[count:] == [dict(ticket=20, action="language")]
        spanish = copy.deepcopy(english)
        spanish["controls"][2]["Multiline"]["label"] = "Mensaje"
        spanish["controls"].insert(0, dict(Status="Editando"))
        desk.display(dict(spanish, ticket=21, language="es", host_language="es",
                          translation_source="Prueba", focus=4))
        pump()
        assert window.get_focus() == desk.targets[3]
        assert UI["selection"](desk.targets[3]) == (3, 8)
        assert UI["value"](desk.targets[3]) == draft
        assert "Prueba" in desk.identity.get_text()
        assert desk.release.get_visible() and frame["release_digest"] in desk.release.get_text()
        assert len(sent) == count + 1
        editor.get_buffer().set_text("Stale")
        assert len(sent) == count + 1
        desk.display(dict(frame, ticket=22, controls=[reader[0]], focus=0))
        desk.targets[0].select_region(1, 6)
        desk.language.emit("clicked")
        assert sent[-1] == dict(ticket=22, action="language")
        desk.display(dict(desk.frame, ticket=23, language="es", host_language="es"))
        assert UI["selection"](desk.targets[0]) == (6, 1)
        desk.display(dict(review, ticket=24))
        allocate()
        reach_end()
        prior = desk.allow
        desk.key(None, Gdk.KEY_F8, 0, 0)
        assert sent[-1] == dict(ticket=24, action="language")
        desk.display(dict(review, ticket=25, language="es", host_language="es",
                          allow_label="Permitir", deny_label="Cancelar", rows=["Condiciones"] * 90))
        allocate()
        pump(550)
        assert window.get_focus() == desk.cancel
        assert desk.scroll.get_vadjustment().get_value() == 0
        assert desk.cancel.get_child().get_text() == "Cancelar"
        assert desk.allow.get_child().get_text() == "Permitir" and not desk.allow.get_sensitive()
        prior.emit("clicked")
        desk.allow.emit("clicked")
        assert len(sent) == count + 3
        desk.display(dict(review, ticket=26, host_language="es", language="en", allow_label=None))
        assert desk.allow is None and desk.actual_language == "en"
        desk.key(None, Gdk.KEY_Escape, 0, 0)
        assert sent[-1] == dict(ticket=26, action="deny")
        # Tab can move away from the host's initial row without sending a
        # choice. Keep that row across F8 only while the list is unchanged.
        menu = dict(frame, kind="list", title="Host settings", controls=[], focus=0,
                    release_digest=None, rows=["Persona", "Default applications", "Permissions"])
        desk.display(dict(menu, ticket=27))
        assert not desk.release.get_visible()
        old = desk.targets[2]
        old.grab_focus()
        count = len(sent)
        desk.key(None, Gdk.KEY_F8, 0, 0)
        desk.display(dict(menu, ticket=28, requested_language="es"))
        assert window.get_focus() == desk.targets[2]
        old.emit("clicked")
        assert sent[count:] == [dict(ticket=27, action="language")]
        desk.targets[2].emit("clicked")
        assert sent[-1] == dict(ticket=28, action="choose", id=2)
        desk.display(dict(menu, ticket=29))
        desk.targets[2].grab_focus()
        desk.key(None, Gdk.KEY_F8, 0, 0)
        desk.display(dict(menu, ticket=30, rows=list(reversed(menu["rows"]))))
        assert window.get_focus() == desk.targets[0]
        desk.display(dict(review, ticket=31, title="List notes?", notes_choices=[
            ["notes-read", "Always list and read all notes"],
            ["notes-both", "Always list, read, create and revise notes"],
            ["notes-block", "Block all notes access at every provider"],
        ]))
        both = desk.notes_choices["notes-both"]
        count = len(sent)
        both.emit("clicked")
        assert not both.get_sensitive() and len(sent) == count
        allocate()
        reach_end()
        both.emit("clicked")
        assert sent[count:] == [dict(ticket=31, action="notes-both")]
        desk.display(dict(review, ticket=32))
        both.emit("clicked")
        assert not desk.notes_choices and len(sent) == count + 1
        desk.has_copy = False
        desk.zoom = 0
        check_choices(desk, allocate, sent)
        check_companion(desk, allocate, sent)
        print("GTK window mapped. Draft, selection, language, theme, reviews, copy and Files passed.")
    finally:
        window.destroy()


def check_choices(desk, allocate, sent):
    sample = json.loads((HERE.parents[1] / "guest-kit/compat/a2ui/notes/native.json").read_bytes())
    titles = ["Orchard gate\ntext 9 r2", "Mill pond\ntext 5 r1", "Saturday at the market\ntext 7 r3",
              "On keeping a garden\ntext 2 r1", "The ravens are back\ntext 4 r2"]
    controls = [dict(Group=dict(kind="List", label="My notes", count=len(titles)))]
    controls.extend(dict(Button=[100 + i, title]) for i, title in enumerate(titles))
    controls.extend(sample["initial"])
    controls[-2]["Button"][1] = "Refresh notes"
    frame = dict(ticket=33, kind="form", title="Notes", context="Home  ·  Mira", mode="Network",
                 instance=2, navigating=False, notice="", release_digest=sample["release_digest"],
                 preview=False, theme=JOURNAL, max_edit_bytes=4000, controls=controls, rows=[], focus=1)

    def resize(width, height):
        desk.root.set_size_request(width, height)
        # The viewport width is available after the first allocation.
        for _ in range(3):
            pump(60)
            allocate()

    count = len(sent)
    desk.display(frame)
    resize(890, 740)
    _, choices, rest = desk.columns
    assert choices.get_allocation().x < rest.get_allocation().x
    assert choices.get_allocation().y == rest.get_allocation().y
    for i, title in enumerate(titles, 1):
        item = desk.targets[i]
        assert item.has_css_class("list-row") and not item.has_css_class("primary")
        assert item.get_child().get_text() == title
    assert desk.targets[10].has_css_class("primary")
    capture(desk.root, "notes-journal")
    draft = copy.deepcopy(frame)
    draft["controls"][8]["Multiline"]["value"] = "Bring café"
    desk.display(dict(draft, ticket=34, focus=8))
    _, choices, rest = desk.columns
    editor = desk.targets[8]
    buf = editor.get_buffer()
    buf.select_range(buf.get_iter_at_offset(6), buf.get_end_iter())
    resize(375, 812)
    assert rest.get_allocation().y > choices.get_allocation().y
    assert desk.list_scroll.get_height() >= 2 * desk.targets[1].get_height()
    assert desk.window.get_focus() == editor
    assert UI["selection"](editor) == (6, 10)
    assert desk.bar.get_orientation() == Gtk.Orientation.VERTICAL
    capture(desk.root, "notes-small")
    resize(890, 740)
    assert desk.targets[8] == editor and desk.window.get_focus() == editor
    assert UI["selection"](editor) == (6, 10)
    desk.display(dict(frame, ticket=35, theme=COMPACT))
    resize(890, 740)
    capture(desk.root, "notes-compact")
    desk.display(dict(frame, ticket=36, theme=COMPACT, direction="rtl"))
    resize(890, 740)
    _, choices, rest = desk.columns
    assert choices.get_allocation().x > rest.get_allocation().x
    assert len(sent) == count
    desk.targets[2].emit("clicked")
    assert sent[count:] == [dict(ticket=36, action="activate", id=101)]


def check_companion(desk, allocate, sent):
    # The Home shortcut and Save deliberately have the same local button ID.
    draft = "Bring café"
    base = dict(kind="form", context="Home / Mira", mode="Network", notice="", preview=False,
                theme=JOURNAL, max_edit_bytes=4000, rows=[], focus=0)
    app = dict(base, title="Notes", instance=2, navigating=False, release_digest="ab" * 32,
               controls=[dict(Multiline=dict(id=7, label="Text", value=draft)), dict(Button=[9, "Save"])])
    home = dict(base, title="Home", instance=1, navigating=True, release_digest="cd" * 32,
                controls=[dict(Button=[9, "Reader"]), dict(Button=[17, "Notes"])])

    def show(primary, companion, ticket):
        desk.display(dict(primary, ticket=ticket, companion=companion, split_columns=72, home_columns=22))

    def resize(width, wide):
        desk.root.set_size_request(width, 740)
        for _ in range(3):
            pump(60)
            allocate()
        assert desk.root.get_width() == width and desk.scroll.get_mapped()
        if wide:
            assert desk.companion.scroll.get_mapped()
            main, other = desk.scroll.get_width(), desk.companion.scroll.get_width()
            sidebar, page = (main, other) if desk.frame["navigating"] else (other, main)
            assert 0 < sidebar < page, (sidebar, page)
        else:
            assert not desk.companion.scroll.get_mapped()
            assert desk.scroll.get_width() >= width * .9, (width, desk.scroll.get_width(), desk.frame["title"])

    count = len(sent)
    show(app, home, 37)
    editor = desk.targets[0]
    UI["restore_selection"](editor, (6, 10))
    for width, wide in [(890, True), (450, False), (890, True)]:
        resize(width, wide)
        assert desk.targets[0] == desk.window.get_focus() == editor
        assert UI["selection"](editor) == (6, 10) and UI["value"](editor) == draft
        if not wide:
            desk.companion.targets[0].emit("clicked")
        assert len(sent) == count
    shortcut = desk.companion.targets[0]
    shortcut.emit("clicked")
    assert sent[count:] == [dict(ticket=37, action="home-activate", id=9)]

    show(app, home, 38)
    resize(890, True)
    shortcut.emit("clicked")
    assert desk.key(None, Gdk.KEY_F2, 0, 0)
    assert sent[count + 1:] == [dict(ticket=38, action="nav")]
    show(home, app, 39)
    focused = desk.targets[0]
    for width, wide in [(890, True), (450, False), (890, True)]:
        resize(width, wide)
        assert desk.targets[0] == desk.window.get_focus() == focused
        assert len(sent) == count + 2
    assert desk.key(None, Gdk.KEY_F2, 0, 0)
    assert sent[-1] == dict(ticket=39, action="nav")

    show(app, home, 40)
    resize(890, True)
    shortcut = desk.companion.targets[0]
    desk.targets[1].emit("clicked")
    assert sent[-1] == dict(ticket=40, action="activate", id=9)
    desk.display(dict(app, ticket=41, kind="review", title="Save this note?", controls=[],
                      allow_label="Allow", deny_label="Cancel", rows=[draft]))
    allocate()
    pump()
    assert desk.companion is None and not shortcut.get_mapped()
    shortcut.emit("clicked")
    assert len(sent) == count + 4 and desk.window.get_focus() == desk.cancel

    # In ./desktop the tray stays beside the app, even at narrow widths.
    options = dict(playground=True, networks=[dict(label="Home", current=True)],
                   split_columns=72, home_columns=22)
    desk.display(dict(app, ticket=42, companion=home, **options))
    editor = desk.targets[0]
    UI["restore_selection"](editor, (6, 10))
    tray = desk.sidebar
    for width in (890, 450):
        resize(width, True)
        assert desk.sidebar_toggle.get_mapped() and tray == desk.companion.scroll
        assert desk.key(None, Gdk.KEY_F2, 0, 0)
        assert desk.window.get_focus().is_ancestor(tray)
        assert desk.key(None, Gdk.KEY_F2, 0, 0)
        assert desk.window.get_focus() == editor
        assert UI["selection"](editor) == (6, 10)
    assert desk.key(None, Gdk.KEY_plus, 0, Gdk.ModifierType.CONTROL_MASK)
    resize(450, True)
    place = desk.companion.network_buttons[0]
    assert place.get_mapped() and place.has_css_class("current")
    desk.sidebar_toggle.emit("clicked")
    resize(450, False)
    place.emit("clicked")
    assert desk.ticket == 42
    desk.display(dict(app, ticket=43, companion=home, **options))
    resize(890, False)
    desk.sidebar_toggle.emit("clicked")
    resize(890, True)
    place.emit("clicked")
    assert desk.ticket == 43
    desk.display(dict(app, ticket=44, kind="review", title="Switch network?", system=["Applications"],
                      controls=[], allow_label="Allow", deny_label="Cancel", rows=["Close pages?"], **options))
    desk.root.set_size_request(450, 740)
    for _ in range(3):
        pump(60)
        allocate()
    assert desk.companion is None and desk.sidebar_toggle.get_mapped()
    assert tray.get_mapped() and 0 < tray.get_width() < desk.scroll.get_width()
    buttons = [w for w in children(tray) if isinstance(w, Gtk.Button)]
    assert len(buttons) == 2 and not any(w.is_sensitive() for w in buttons)
    for item in buttons:
        item.emit("clicked")
    desk.sidebar_toggle.emit("clicked")
    assert not tray.get_mapped() and desk.window.get_focus() == desk.cancel
    desk.sidebar_toggle.emit("clicked")
    assert tray.get_mapped() and desk.ticket == 44 and len(sent) == count + 4
    desk.cancel.emit("clicked")
    assert sent[-1] == dict(ticket=44, action="deny")

    running = [dict(name="Notes", page=2, active=True, suspended=False, movable=True),
               dict(name="Reader", page=3, active=False, suspended=False, movable=True)]
    desk.display(dict(app, ticket=45, companion=home, running=running, **options))
    resize(450, True)
    desk.sidebar_toggle.emit("clicked")
    desk.running_buttons[1][1].emit("clicked")
    assert desk.ticket == 45
    assert desk.key(None, Gdk.KEY_Tab, 0, Gdk.ModifierType.CONTROL_MASK)
    assert sent[-1] == dict(ticket=45, action="switch-page", id=1) and desk.sidebar_hidden


if __name__ == "__main__":
    check()
