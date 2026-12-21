"""The same keyboard loop must remain reachable after Home fails."""
import os
import sys
from terminal import Terminal

host = b"\x1b[21~"
nav = b"\x1bOQ"
down = b"\x1b[B"
up = b"\x1b[A"

for home in ("none", "failed"):
    with Terminal(sys.argv[1], "--desktop", "--home", home) as t:
        t.frame(None, "F10 for settings")
        t.frame(host, "Host settings", "> Persona")
        t.frame(up, "> Exit")
        t.exit(b"\r")

with Terminal(sys.argv[1], "--desktop") as t:
    t.frame(None, "Sidebar", "> Personal", "Workshop")
    t.frame(down, "> Networks")
    t.frame(b"\t", "> Jazz Club")
    t.frame(b"\r", "Jazz Club / Dragon", "> Resources", "Membership")
    t.frame(b"\r", "> Friday note")
    t.frame(down, "> Trio recording")
    assert "Sidebar" not in t.frame(b"\ry", "Host approval", "Read Trio recording once?")
    t.resize(10, 42)
    t.through(b"Resize to 60x7")
    os.write(t.master, b"y")
    t.resize(16, 80)
    t.frame(None, "Host approval")
    t.frame(b"n", "Denied", "> Trio recording")
    t.frame(b"\r", "Host approval")
    t.frame(b"y", "Read-only preview")
    t.frame(b"\x1b", "> Trio recording")
    t.resize(9, 40)
    assert "Sidebar" not in t.frame(None, "> Trio recording")
    assert "Trio recording" not in t.frame(nav, "Sidebar", "> Resources")
    t.frame(nav, "> Trio recording")
    t.frame(host, "Host settings")
    t.frame(b"\r", "Choose persona")
    t.frame(down, "> Nightingale")
    assert "Trio recording" not in t.frame(b"\r", "Nightingale")
    t.exit(b"\x04")
