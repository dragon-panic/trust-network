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
    parts = generator.generate_speech(obj, ctx)
    words = " ".join(part for part in parts if isinstance(part, str))
    print("Orca", repr(words), flush=True)
    assert all(text in words for text in expected), (
        expected, words, obj.get_role_name(), obj.get_name(), obj.get_description())


def exercise():
    sys.path.insert(0, str(TESTS))
    from window import UI, JOURNAL, COMPACT, pump
    sent = []
    desk = UI["Desktop"](sent.append)
    window = desk.window
    controls = json.loads((TESTS / "publisher-composer.json").read_bytes())["controls"]
    base = dict(kind="form", title="Publisher", context="Mira", mode="Simulation",
                instance=1, navigating=False, notice="", preview=False,
                controls=controls, rows=[], focus=2, public_action=20)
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
        for ticket, theme in enumerate((JOURNAL, COMPACT), 1):
            desk.display(dict(base, ticket=2*ticket, theme=theme))
            if ticket == 1:
                window.present()
            pump(400)
            check("Post", "Personal feed", "Anyone can read and keep these posts.")
            desk.targets[3].grab_focus()
            check("Post publicly to Personal feed", "button")
            desk.display(dict(base, ticket=2*ticket+1, theme=theme, kind="review",
                              controls=[], title="Host approval", rows=terms))
            pump(600)
            check("Cancel", "Host review", "Mira", terms[0], "F6")
            for index, text in enumerate(terms):
                key = UI["Gdk"].KEY_Tab if index else UI["Gdk"].KEY_F6
                assert desk.key(None, key, 0, 0)
                assert window.get_focus() == desk.terms[index]
                check(text)
            desk.allow.grab_focus()
            check("Allow", "Host review", "Mira", terms[0], "F6")
            assert not sent
    finally:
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
        print("Orca generated speech for all seven focus stops in Journal and Compact.")


if __name__ == "__main__":
    require_offline()
    assert ROOT == Path("/work"), "Use tn-ipc-test experiment"
    if len(sys.argv) > 1:
        inspect(sys.argv[1:])
    else:
        main()
