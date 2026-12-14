"""Verify the installed pair using both private event frames and real terminal input."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys

HERE = Path(__file__).resolve().parent
FIXTURES = HERE / "fixtures"
BIN = Path(sys.argv[1]).resolve()
HOST = BIN / "tn-app"
WORKER = BIN / "tn-worker"


def trace():
    fixture = json.loads((FIXTURES / "trace.json").read_bytes())
    rows, heading = fixture["rows"], fixture["heading"]
    previous = None
    start = ({"Open": [rows, heading]}, rows[0]["id"], None)
    for event, selected, item in [start, *fixture["steps"]]:
        request = json.dumps([previous, event]).encode()
        expected = None
        if selected is not None:
            previous = dict(rows=rows, heading=heading, selected=selected, button=fixture["button"])
            expected = dict(view=previous, present=item)
        yield struct.pack("<I", len(request)) + request, expected


def replay(steps):
    encoded = b"".join(frame for frame, _ in steps)
    reply = subprocess.run([WORKER], input=encoded, capture_output=True, check=True, timeout=10).stdout
    assert reply.startswith(b"TNA1")
    reply = reply[4:]
    for frame, expected in steps:
        size, = struct.unpack_from("<I", reply)
        assert 0 < size <= 256 * 1024
        actual = json.loads(reply[4:4 + size])
        assert expected == actual, (frame, expected, actual)
        reply = reply[4 + size:]
    assert not reply


for entry in (FIXTURES / "list.sha256").read_text().splitlines():
    digest, path = entry.split()
    assert hashlib.sha256((HERE / path).read_bytes()).hexdigest() == digest
frames = list(trace())
replay(frames)
replay(frames)
for pair in frames:
    replay([pair])
print(f"{len(frames)} events agree across sessions and process restarts")

for malformed in (b"\x00", struct.pack("<I", 262145), b"\x02\0\0\0{}", b"\x02\0\0\0["):
    failed = subprocess.run([WORKER], input=malformed, capture_output=True, timeout=5)
    assert failed.returncode != 0 and failed.stdout == b"TNA1"

commands = b"select 2\nredraw\nplay\nno\navailability\nplay\navailability\nplay\nyes\ntick 12\npause\ntick 5\nresume\nstop\nrefresh\nswitch\nselect 3\nplay\nyes\ntick 15\nquit\n"
native = subprocess.check_output([HOST, "--line"], input=commands, timeout=5)
guest = subprocess.check_output([HOST, "--component", "--line"], input=commands, timeout=5)
assert b"Wasm fixture" in guest and b"Ended    Starts 2" in guest
assert guest.replace(b"Wasm fixture", b"Local fixture") == native
subprocess.run([sys.executable, HERE.parents[1] / "applications/tn-app/tests/terminal.py",
                HOST, "--component"], check=True, timeout=30)
print("Native and component transcripts agree. Keyboard trial passed.")
