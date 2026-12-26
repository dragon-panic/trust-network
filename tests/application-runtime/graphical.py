"""Optional GTK tests inside tn-ipc-test, with a private Unix-only display."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from desktop_lab import require_offline
import files
import presentation


def measure():
    """Measure the widget side separately. No worker, response pipe or service."""
    from hashlib import sha256
    import json
    import statistics
    from desktop_lab import PACKAGES

    def rss():
        return int(Path("/proc/self/status").read_text().split("VmRSS:")[1].split()[0])

    initial = rss()
    start = time.perf_counter()
    from window import UI, JOURNAL, COMPACT, pump

    sent = []
    desk = UI["Desktop"](sent.append)
    fixture = json.loads(Path(__file__).with_name("publisher-composer.json").read_bytes())
    frame = dict(kind="form", mode="Simulation", context="Mira", instance=1, navigating=False,
                 release_digest=sha256((PACKAGES / "publisher.tnapp").read_bytes()).hexdigest(),
                 notice="", preview=False, focus=2, public_draft=116, public_action=20,
                 max_edit_bytes=4000, title="Publisher", rows=[], theme=JOURNAL, ticket=1)
    desk.display(dict(frame, controls=fixture["controls"],
                      public_description="Personal feed. Anyone can read and keep these posts."))
    desk.window.present()
    mapped = time.perf_counter()
    pump(300)
    assert desk.window.get_mapped()
    print("GTK import through present and display ms", round((mapped-start)*1000, 2),
          "idle RSS delta KiB", rss()-initial)
    for theme in (JOURNAL, COMPACT):
        for language, controls in (("en", fixture["controls"][:4]), ("es", fixture["spanish"])):
            frame.update(language=language, host_language=language, theme=theme, controls=controls,
                         public_description=controls[0]["Group"]["label"] + ". " + controls[1]["Label"])
            # Time full widget reconstruction, excluding the event loop and paint.
            samples = []
            for _ in range(30):
                frame["ticket"] += 1
                start = time.perf_counter()
                desk.display(dict(frame))
                samples.append(time.perf_counter() - start)
                pump(5)
            print("Compact" if theme["compact"] else "Journal", language,
                  "UTF-8 JSON bytes", len(json.dumps(frame, ensure_ascii=False, separators=(",", ":")).encode()),
                  "median widget build ms", round(statistics.median(samples)*1000, 3))
    assert not sent
    desk.window.destroy()


def check():
    from window import UI, Gtk, Gdk, pump, click, children, check as check_widgets

    if not sys.argv[1:]:
        check_widgets()

    class Graphical(presentation.Window):
        def __enter__(self):
            self.actions = []

            def submit(reply):
                self.actions.append(reply)
                if reply["action"] == "change":
                    # Like the installed GTK loop, acknowledge deletion before
                    # insertion when replacing the contents of a native field.
                    presentation.Window.send(self, **self.desk.with_render_time(reply))
            self.desk = UI["Desktop"](submit)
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
            if not self.desk.window.get_visible():
                self.desk.window.present()
            pump(60)
            assert self.desk.window.get_mapped()
            if self.view.get("playground"):
                assert not self.view["navigating"]
                assert self.desk.scroll.get_mapped() != bool(self.view.get("inspector", {}).get("workspace"))
                assert self.desk.sidebar_toggle.get_mapped()
                assert self.desk.sidebar.get_mapped() == (not self.desk.sidebar_hidden)
                shortcuts = [w for w in children(self.desk.sidebar) if isinstance(w, Gtk.Button)]
                assert shortcuts and all(w.is_sensitive() == ("companion" in self.view) for w in shortcuts)
            if self.view["kind"] in ("review", "file"):
                assert "companion" not in self.view and self.desk.companion is None
                assert self.desk.inspector is None and not self.desk.inspect.get_visible()
            if panel := self.view.get("inspector"):
                side = self.desk.inspector
                assert side.widget.get_mapped()
                assert (side.tabs or side.destinations)[panel["active"]].has_css_class("current")
                fields = [w.get_text() for w in children(side.details)
                          if isinstance(w, Gtk.Label)]
                assert all(line.lstrip() in fields for line in panel["details"])
            for i, label in self.desk.passive.items():
                kind, text = next(iter(self.view["controls"][i].items()))
                if kind == "Heading":
                    assert label.get_accessible_role() == Gtk.AccessibleRole.HEADING, label.get_accessible_role()
                elif kind == "Status":
                    assert label.get_accessible_role() == Gtk.AccessibleRole.STATUS, label.get_accessible_role()
                if self.view.get("local_form"):
                    assert label.get_text() == text
            if self.view.get("local_form"):
                assert not self.desk.nav.get_visible() and not self.desk.host.get_visible()
                headings = [widget.get_text() for widget in children(self.desk.content)
                            if isinstance(widget, Gtk.Label)
                            and widget.get_accessible_role() == Gtk.AccessibleRole.HEADING]
                for control in self.view["controls"]:
                    if (group := control.get("Group")) and group["label"]:
                        assert group["label"] in headings, headings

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

        def previous(self):
            assert self.desk.key(None, Gdk.KEY_Tab, 0, Gdk.ModifierType.CONTROL_MASK)
            assert self.actions == [dict(ticket=self.view["ticket"], action="switch-page", id=1)]
            super().send(**self.desk.with_render_time(self.actions.pop()))

        def send(self, action, ticket=None, **fields):
            # Only the stale-ticket probe intentionally bypasses the widget.
            if ticket is not None:
                return super().send(action, ticket, **fields)
            desk = self.desk
            if action in ("activate", "copy"):
                self.target(fields["id"]).emit("clicked")
            elif action == "host":
                desk.host.emit("clicked")
            elif action == "inspect":
                assert desk.inspect.get_mapped()
                desk.inspect.emit("clicked")
            elif action == "inspect-choose":
                panel = self.view["inspector"]
                side = desk.inspector
                buttons = [(getattr(side, group)[entry["label"]]) for group in
                           ("tabs", "tools", "sections", "destinations")
                           for entry in panel[group] if entry["id"] == fields["id"]]
                if buttons:
                    button, = buttons
                    button.emit("clicked")
                else:
                    pos, = [i for i, row in enumerate(side.table.sorted) if row.action == fields["id"]]
                    side.table.view.emit("activate", pos)
            elif action == "choose":
                desk.targets[fields["id"]].emit("clicked")
            elif action in ("switch-page", "close-page"):
                control = desk.running_buttons[fields["id"]][int(action == "close-page")]
                assert control.get_mapped() and control.is_sensitive()
                control.emit("clicked")
            elif action == "network":
                home = desk.active if self.view["navigating"] else desk.companion
                home.network_buttons[fields["id"]].emit("clicked")
            elif action == "home-activate":
                home = desk.companion
                assert home.scroll.get_mapped(), (desk.root.get_width(), desk.content.get_width(), desk.wide())
                index, = [i for i, control in enumerate(home.frame["controls"])
                          if "Button" in control and control["Button"][0] == fields["id"]]
                home.targets[index].emit("clicked")
            elif action == "nav":
                desk.key(None, Gdk.KEY_F2, 0, 0)
            elif action == "change":
                editor = self.target(fields["id"])
                if isinstance(editor, Gtk.TextView) and UI["value"](editor) and fields["value"]:
                    # Deleting a saved note's text inserts an Unsaved changes
                    # status. Type into the live editor after that redraw.
                    UI["replace"](editor, "")
                    editor = self.target(fields["id"])
                UI["replace"](editor, fields["value"])
                if self.view.get("local_form"):
                    assert editor in self.desk.targets.values(), "Bound text replaced the editor"
                    index, = [i for i, widget in desk.targets.items() if widget == editor]
                    field = next(iter(self.view["controls"][index].values()))
                    assert field["label"] in [label.get_text() for label in editor.list_mnemonic_labels()]
                    if isinstance(editor, Gtk.TextView):
                        selection = UI["selection"](editor)
                        for key, zoom in ((Gdk.KEY_plus, 1), (Gdk.KEY_0, 0)):
                            assert desk.key(None, key, 0, Gdk.ModifierType.CONTROL_MASK)
                            pump(45)
                            assert desk.zoom == zoom and desk.window.get_focus() == editor
                            assert UI["selection"](editor) == selection
                            assert UI["value"](editor) == fields["value"]
            elif action == "theme":
                desk.theme.emit("clicked")
            elif action == "language":
                desk.key(None, Gdk.KEY_F8, 0, 0)
            elif action == "theme-save":
                click(desk.preview, "Save")
            elif action == "deny":
                desk.cancel.emit("clicked")
            elif action == "back":
                click(desk.tools, "Cancel edits" if self.view.get("local_form") else "Back")
            elif action == "allow" or (action == "answer" and fields["answer"] == "accept"):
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
                answer = fields["answer"]
                if isinstance(answer, dict):
                    desk.targets[0].set_text(answer["text"])
                    desk.file_entry.emit("clicked")
                else:
                    desk.file_choices[answer].emit("clicked")
            elif action == "quit":
                desk.close()
            else:
                raise AssertionError(action)
            pump(45)
            expected = dict(ticket=self.view["ticket"], action=action, **fields)
            if action == "change":
                assert self.actions and self.actions[-1] | {"ticket": self.view["ticket"]} == expected, self.actions
                assert all(reply["action"] == "change" and reply["id"] == fields["id"]
                           for reply in self.actions)
                self.actions.clear()
                return
            assert self.actions == [expected], (self.actions, expected)
            super().send(**desk.with_render_time(self.actions.pop()))

    if sys.argv[1:] == ["--frozen"]:
        import frozen
        with tempfile.TemporaryDirectory() as folder:
            frozen.run(Path(folder), Graphical)
        return
    import desktop_launch
    import managers
    with tempfile.TemporaryDirectory(prefix="tn-desk-") as folder:
        desktop_launch.check(Path(folder), Graphical)
    with tempfile.TemporaryDirectory() as folder:
        app = managers.Installation(Path(folder), managers.BIN)
        app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
        with app.operator(100):
            with app.agent(100):
                address = managers.note(app, "mira", "home", "A private letter")
                app.tn("persona", "use", "mira", "--network", "home")
                storage = app.tn("status")["storage"]
            with app.agent(100, "--desktop"):
                with Graphical(app, "mira", "Notes") as p:
                    p.send("activate", id=11)
                    p.decide()
                    managers.inspect_edit(p, storage)
                    p.send("inspect")
                    managers.inspect_choose(p, "Performance")
                    details = p.view["inspector"]["details"]
                    assert any(line.startswith("Window frame · ") for line in details), details
                    assert any(line.startswith("Reported widget build · ") for line in details), details
                    row, = p.view["inspector"]["rows"]
                    assert row["cells"][1] == str(p.view["instance"]) and row["cells"][-1].endswith(" ms")
                    managers.inspect_choose(p, "Close")
                lines = subprocess.run(
                    ["tn-app", "--line", "--network", "home", "--profile", app.root / "performance",
                     "--shortcut", "Notes", "--packages", presentation.PACKAGES],
                    cwd=app.root, env=app.env, check=True, timeout=20, capture_output=True,
                    input="enter\ninspect\n" + "next\n" * 4 + "enter\nquit\n", text=True).stdout
                assert "Line frame · " in lines and "Reported widget build" not in lines, lines[-2600:]
            with app.agent(100):
                assert app.tn("get", address)["value"] == "Revised private letter"
        print("Inspected a live Notes edit, its permission and the IDS profile with GTK.")
    import a2ui_import
    import localization
    a2ui_import.window(Graphical)
    with tempfile.TemporaryDirectory() as folder:
        presentation.trial(Path(folder), Graphical, scenario=localization.graphical)

    def desktop(app, home, reading, window):
        # Use the signed Home to replace Reader. Back must resume the exact
        # same instance and draft, whether Home has focus or sits beside it.
        with window(app, "jo", "Reader", "--shortcut", "Publisher", profile="sidebar") as p:
            original = p.view["instance"]
            p.change(100, "Draft before switching")
            p.send("host")
            p.send("choose", id=p.view["rows"].index("Desktop budget"))
            p.contains("Resident")
            p.contains("CPU limit delay")
            assert not p.view["controls"] and "companion" not in p.view
            assert "Automatic" in p.view["budget"]
            assert len(p.desk.targets) == p.view["action_count"] < len(p.view["rows"])
            p.send("back")
            p.send("choose", id=p.view["rows"].index("App limits"))
            managers.inspect_row(p, "Reader ")
            managers.inspect_row(p, "CPU per 100 ms")
            managers.inspect_row(p, "30 ms")
            assert p.view["inspector"]["rows"][1]["cells"] == [
                "CPU per 100 ms", "30 ms", "Up to 30 ms"]
            managers.inspect_choose(p, "Running")
            managers.inspect_row(p, "Reader")
            p.contains("up to 30 ms CPU")
            managers.inspect_choose(p, "Favor this release for one minute")
            p.contains("Weight 2")
            managers.inspect_choose(p, "Close")
            assert p.view["instance"] == original
            p.send("nav")
            assert p.view["navigating"] and p.view["companion"]["instance"] == original
            p.send("nav")
            assert p.view["instance"] == original
            controls = p.view["companion"]["controls"]
            publisher, = [c["Button"][0] for c in controls if "Button" in c and c["Button"][1] == "Publisher"]
            stale = p.view["ticket"]
            p.send("home-activate", id=publisher)
            assert p.view["title"] == "Publisher" and not p.view["navigating"]
            p.send("back")
            p.send("home-activate", ticket=stale, id=publisher)
            assert p.view["title"] == "Reader" and p.view["instance"] == original
            assert UI["value"](p.target(100)) == "Draft before switching"
        with window(app, "jo", "Reader", profile="managers") as p:
            p.change(100, "Keep this private")
            original = p.view["instance"]
            p.send("nav")
            p.button("System Manager")
            managers.inspect_choose(p, "Service usage")
            assert "Keep this private" not in str(p.view)
            managers.inspect_choose(p, "Running")
            managers.inspect_row(p, "Reader")
            managers.inspect_choose(p, "Suspend page and stop its playback")
            assert "Keep this private" not in str(p.view)
            managers.inspect_choose(p, "Resume this page")
            assert p.view["instance"] == original
            assert UI["value"](p.target(100)) == "Keep this private"
            p.send("host")
            managers.row(p, "Network connection")
            p.contains("Pinned IRS")
            managers.inspect_choose(p, "Compute")
            p.contains("Remote CPU")
            managers.inspect_choose(p, "Switch network")
            managers.row(p, "Personal")
            p.decide(False)
            p.contains("Kept the current network")
        presentation.exercise(app, home, reading, window)

    with tempfile.TemporaryDirectory() as folder:
        presentation.trial(Path(folder), Graphical, scenario=desktop)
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
            if sys.argv[1:] == ["--measure"]:
                measure()
            else:
                check()
        finally:
            daemon.terminate()
            daemon.wait(timeout=5)


if __name__ == "__main__":
    main()
