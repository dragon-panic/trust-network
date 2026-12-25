"""Generate Orca speech for focused GTK widgets on a private IPC test display.

Run via tn-ipc-test experiment. Requires Xvfb, GTK 4, AT-SPI, dbus-broker
and the Orca 51 Python modules. No speech server or audio device is used.
"""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
TESTS = ROOT / "tests/application-runtime"
sys.path.insert(0, str(ROOT / "tests/fixtures"))
from participants import require_offline


def tree(node):
    yield node
    for i in range(node.get_child_count()):
        yield from tree(node.get_child_at_index(i))


def inspect(expected):
    # Keep Orca and the renderer in separate processes. Look up real focus
    # over AT-SPI, without importing GTK or receiving a widget reference.
    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi
    Atspi.init()
    widgets = list(tree(Atspi.get_desktop(0)))
    focused = [w for w in widgets if w.get_state_set().contains(Atspi.StateType.FOCUSED)]
    assert len(focused) == 1, [(w.get_role_name(), w.get_name()) for w in widgets]
    obj = focused[0]
    from orca import speech_presenter
    from orca.scripts.toolkits.gtk.script import Script
    generator = Script(obj.get_application()).get_speech_generator()
    ctx = speech_presenter.get_presenter()._build_generator_context()
    if expected[0] == "--notes":
        expected = expected[1:]
        headings = [w.get_name() for w in widgets if w.get_role() == Atspi.Role.HEADING]
        assert [name for name in headings if name in ("Editor", "New note", "Save", "Navigation")] == [
            "Editor", "New note", "Save", "Navigation"], headings
        # Ask Orca about the status object independently of keyboard focus.
        statuses = [w for w in widgets if w.get_role() == Atspi.Role.STATUS_BAR
                    and w.get_name() == "Unsaved changes"]
        assert len(statuses) == 1, [(w.get_role_name(), w.get_name()) for w in widgets]
        status, = statuses
        status_parts = generator.generate_speech(status, ctx)
        words = " ".join(part for part in status_parts if isinstance(part, str))
        assert "Unsaved changes" in words, words
        print("Orca status", repr(words), flush=True)
    parts = generator.generate_speech(obj, ctx)
    words = " ".join(part for part in parts if isinstance(part, str))
    print("Orca", repr(words), flush=True)
    assert all(text in words for text in expected), (
        expected, words, obj.get_role_name(), obj.get_name(), obj.get_description())


def exercise():
    sys.path.insert(0, str(TESTS))
    from window import UI, JOURNAL, COMPACT, pump
    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi
    Atspi.init()
    announcements = []
    listener = Atspi.EventListener.new(lambda event, *_: announcements.append(event.any_data))
    assert listener.register("object:announcement")
    sent = []
    desk = UI["Desktop"](sent.append)
    window = desk.window
    fixture = json.loads((TESTS / "publisher-composer.json").read_bytes())
    controls = fixture["controls"]
    spanish = fixture["spanish"]
    base = dict(kind="form", title="Publisher", context="Mira", mode="Simulation",
                instance=1, navigating=False, notice="", preview=False,
                controls=controls, rows=[], focus=2, public_action=20, public_draft=116, max_edit_bytes=4000,
                public_description="Personal feed. Anyone can read and keep these posts.")
    terms = ["Set up Personal feed for public posts?",
             "Anyone can read and keep a copy.", "Cancel to stop."]

    def check(*phrases):
        pump(80)
        with subprocess.Popen([sys.executable, __file__, *phrases]) as reader:
            start = time.monotonic()
            while reader.poll() is None:
                if time.monotonic() - start > 12:
                    reader.kill()
                    raise TimeoutError("Orca speech generation")
                pump(20)
            assert reader.returncode == 0, phrases

    try:
        for style, theme in enumerate((JOURNAL, COMPACT)):
            ticket = 10 * style + 1
            desk.display(dict(base, ticket=ticket, theme=theme))
            if style == 0:
                window.present()
            pump(400)
            check("Post", "Personal feed", "Anyone can read and keep these posts.")
            desk.targets[3].grab_focus()
            check("Post publicly to Personal feed", "button")
            # Hold the public action fixed to isolate GTK's binding from the
            # host's separate validation. Record speech after moving the field.
            moved = [dict(Status="Ready"), *controls]
            desk.display(dict(base, ticket=ticket+1, theme=theme, controls=moved, focus=3))
            check("Post", "Personal feed", "Anyone can read and keep these posts.")
            desk.display(dict(base, ticket=ticket+2, theme=theme, kind="review",
                              controls=[], title="Host approval", rows=terms,
                              allow_label="Allow", deny_label="Cancel"))
            pump(600)
            check("Cancel", "Host review", "Mira", terms[0], "F6")
            for index, text in enumerate(terms):
                key = UI["Gdk"].KEY_Tab if index else UI["Gdk"].KEY_F6
                assert desk.key(None, key, 0, 0)
                assert window.get_focus() == desk.terms[index]
                check(text)
            desk.allow.grab_focus()
            check("Allow", "Host review", "Mira", terms[0], "F6")
            question = dict(label="Replace or reorder members", entry=None, review=True,
                            choices=[["decline", "No"], ["accept", "Yes"]], max_bytes=4096)
            file = dict(base, kind="file", title="Files", controls=[], theme=theme,
                        focus=0, public_action=None)
            desk.display(dict(file, ticket=ticket+3, question=question))
            check("No", "Mira", question["label"])
            publish = dict(question, label="Publish this description and ordered membership")
            desk.display(dict(file, ticket=ticket+4, question=publish))
            check("No", "Mira", publish["label"])
            description = spanish[0]["Group"]["label"] + ". " + spanish[1]["Label"]
            desk.display(dict(base, ticket=ticket+5, theme=theme, language="es", host_language="es",
                              controls=spanish, public_description=description))
            check("Publicación", "Canal personal", "Cualquier persona puede leer")
            desk.targets[3].grab_focus()
            check(spanish[3]["Button"][1], "button")
            question_es = "¿Mostrar el enlace permanente de tu canal en Publisher?"
            desk.display(dict(base, ticket=ticket+6, theme=theme, language="es", host_language="es",
                              kind="review", controls=[], rows=[question_es],
                              title="Aprobación del host", deny_label="Denegar", allow_label="Permitir"))
            pump(600)
            check("Denegar", "Mira", "es", question_es)
            desk.allow.grab_focus()
            check("Permitir", "Mira", "es", question_es)
            notes = json.loads((ROOT / "guest-kit/compat/a2ui/notes/native.json").read_bytes())
            editor = dict(base, theme=theme, title="Notes", instance=2, public_action=None,
                          public_draft=None, release_digest=notes["release_digest"])
            desk.display(dict(editor, ticket=ticket+7, controls=notes["initial"]))
            pump(200)
            announcements.clear()
            desk.display(dict(editor, ticket=ticket+8, controls=notes["edited"]))
            pump(250)
            desk.display(dict(editor, ticket=ticket+9, controls=notes["edited"]))
            pump(250)
            assert announcements == ["Unsaved changes"], announcements
            print("AT-SPI announced the new status once across edit and redraw", flush=True)
            check("--notes", "Text")
            desk.targets[4].grab_focus()
            check("Save note", "button")
            assert not sent
    finally:
        listener.deregister("object:announcement")
        window.destroy()


def accessibility_bus(start, stack, directory):
    # There is no account database or machine ID in this sandbox. Give an
    # isolated broker a single private listener with a session bus policy.
    from gi.repository import Gio, GLib
    endpoint = str(directory / "a11y.socket")
    control, child = socket.socketpair()
    with child:
        start(["dbus-broker", "--controller", str(child.fileno()), "--machine-id", "1"*32],
              pass_fds=(child.fileno(),))
    peer = Gio.Socket.new_from_fd(control.detach()).connection_factory_create_connection()
    bus = Gio.DBusConnection.new_sync(peer, None, Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT)
    stack.callback(bus.close_sync, None)
    route = [(True, 1, "", "", "", "", 0, 0, 0, 2**64 - 1)]
    rules = (True, 1, [(True, 1, True, "")], route, route)
    batch = "(bta(btbs)a(btssssuutt)a(btssssuutt))"
    policy = GLib.Variant(f"(a(u{batch})a(buu{batch})a(ss)bs)",
                          ([(2**32 - 1, rules)], [], [], False, ""))
    with socket.socket(socket.AF_UNIX) as listener:
        listener.bind(endpoint)
        listener.setblocking(False)
        listener.listen(32)
        fds = Gio.UnixFDList.new()
        fd = fds.append(listener.fileno())
        bus.call_with_unix_fd_list_sync(
            None, "/org/bus1/DBus/Broker", "org.bus1.DBus.Broker", "AddListener",
            GLib.Variant("(ohv)", ("/org/bus1/DBus/Listener/0", fd, policy)),
            None, Gio.DBusCallFlags.NONE, 3000, fds)
    address = "unix:path=" + endpoint
    os.environ.update(DBUS_SESSION_BUS_ADDRESS=address, AT_SPI_BUS_ADDRESS=address)
    start(["/usr/lib/at-spi2-registryd"])


def main():
    with tempfile.TemporaryDirectory() as work, ExitStack() as stack:
        directory = Path(work)
        fonts = directory / "fonts.conf"
        fonts.write_text(f"<fontconfig><dir>/usr/share/fonts</dir><cachedir>{work}</cachedir></fontconfig>")
        os.environ.update(XDG_RUNTIME_DIR=work, GDK_BACKEND="x11", DISPLAY=":6", GSK_RENDERER="cairo",
                          FONTCONFIG_FILE=str(fonts), GSETTINGS_BACKEND="memory")
        # A local test tree can supply the three optional dependencies
        # without changing system packages. The IPC guest mounts it read-only.
        vendor = HERE / "node_modules/.screenread/usr"
        if vendor.is_dir():
            version = f"python{sys.version_info.major}.{sys.version_info.minor}"
            os.environ.update(GSETTINGS_SCHEMA_DIR=str(vendor / "share/glib-2.0/schemas"),
                              PYTHONPATH=str(vendor / "lib" / version / "site-packages"),
                              PATH=str(vendor / "bin") + ":" + os.environ["PATH"])

        def start(args, **kwargs):
            process = stack.enter_context(subprocess.Popen(args, **kwargs))
            stack.callback(process.kill)
            return process

        display = Path("/tmp/.X11-unix/X6")
        display.parent.mkdir(exist_ok=True)
        server = start(["Xvfb", ":6", "-nolisten", "tcp", "-screen", "0", "1024x768x24"])
        for _ in range(200):
            assert server.poll() is None, "Xvfb stopped"
            if display.is_socket():
                break
            time.sleep(.01)
        assert display.is_socket()
        accessibility_bus(start, stack, directory)
        exercise()
        print("Orca generated speech for sixteen focus stops and the Notes status in Journal and Compact.")


if __name__ == "__main__":
    require_offline()
    assert ROOT == Path("/work"), "Use tn-ipc-test experiment"
    if len(sys.argv) > 1:
        inspect(sys.argv[1:])
    else:
        main()
