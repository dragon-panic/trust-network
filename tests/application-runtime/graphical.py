"""Optional GTK tests inside tn-ipc-test, with a private Unix-only display."""
import os
from pathlib import Path
import subprocess
import tempfile
import time

from desktop_lab import require_offline
import files
import presentation


def check():
    from window import UI, Gtk, pump, click

    class Graphical(presentation.Window):
        def __enter__(self):
            self.actions = []
            self.desk = UI["Desktop"](self.actions.append)
            self.desk.window.present()
            return super().__enter__()

        def __exit__(self, *args):
            try:
                return super().__exit__(*args)
            finally:
                self.desk.window.destroy()
                pump(20)

        def read(self):
            super().read()
            self.desk.display(self.view)
            pump(60)
            assert self.desk.window.get_mapped()

        def target(self, ident):
            for i, row in enumerate(self.view["controls"]):
                field = next(iter(row.values()))
                if (isinstance(field, list) and field[0] == ident or
                        isinstance(field, dict) and field.get("id") == ident):
                    widget = self.desk.targets[i]
                    parent = widget.get_parent()
                    while parent:
                        if isinstance(parent, Gtk.Expander):
                            parent.set_expanded(True)
                        parent = parent.get_parent()
                    widget.grab_focus()
                    pump(60)
                    return widget
            raise AssertionError((ident, self.view))

        def send(self, action, ticket=None, **fields):
            # Only the stale-ticket probe intentionally bypasses the widget.
            if ticket is not None:
                return super().send(action, ticket, **fields)
            desk = self.desk
            if action in ("activate", "copy"):
                self.target(fields["id"]).emit("clicked")
            elif action == "change":
                UI["replace"](self.target(fields["id"]), fields["value"])
            elif action == "theme":
                desk.theme.emit("clicked")
            elif action == "theme-save":
                click(desk.preview, "Save")
            elif action == "deny":
                click(desk.content, "Cancel")
            elif action == "back":
                click(desk.tools, "Back")
            elif action == "allow" or (action == "answer" and self.view["confirm"]):
                pump(520)
                adj = desk.scroll.get_vadjustment()
                for _ in range(25):
                    adj.set_value(adj.get_upper())
                    pump(50)
                    if desk.allow.get_sensitive():
                        break
                assert desk.allow.get_sensitive(), (adj.get_page_size(), adj.get_value(),
                                                     adj.get_upper(), self.view["rows"][:2])
                desk.allow.emit("clicked")
            elif action == "answer":
                click(desk.content, "Continue")
            elif action == "quit":
                desk.close()
            else:
                raise AssertionError(action)
            pump(45)
            expected = dict(ticket=self.view["ticket"], action=action, **fields)
            assert self.actions == [expected], (self.actions, expected)
            super().send(**self.actions.pop())

    with tempfile.TemporaryDirectory() as folder:
        presentation.trial(Path(folder), Graphical)
    with tempfile.TemporaryDirectory() as folder:
        files.trial(Path(folder), Graphical)
    print("Mapped GTK widgets drove signed Publisher, Reader and Files through local services.")


def main():
    require_offline()
    with tempfile.TemporaryDirectory() as work:
        directory = Path(work)
        fonts = directory / "fonts.conf"
        fonts.write_text(f"<fontconfig><dir>/usr/share/fonts</dir><cachedir>{work}</cachedir></fontconfig>")
        os.environ.update(XDG_RUNTIME_DIR=work, GDK_BACKEND="broadway", BROADWAY_DISPLAY=":4",
                          GTK_A11Y="none", FONTCONFIG_FILE=str(fonts))
        daemon = subprocess.Popen(["gtk4-broadwayd", "--unixsocket", directory / "display", ":4"])
        try:
            for _ in range(200):
                assert daemon.poll() is None, "Broadway stopped"
                if (directory / "display").is_socket():
                    break
                time.sleep(.01)
            assert (directory / "display").is_socket()
            check()
        finally:
            daemon.terminate()
            daemon.wait(timeout=5)


if __name__ == "__main__":
    main()
