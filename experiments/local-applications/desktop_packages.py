"""Bind each reviewable declaration to exactly one developer fixture."""
import hashlib
import struct
import sys
from sign import package, FIXTURES

RELEASES = {
    "Sessions": (["intents"], ["presentation", "jobs"], []),
    "Sidebar": (["navigation"], [], []),
    "Shortcuts": (["navigation"], [], []),
    "Publisher": (["intents"], ["text", "publication"], []),
    "Caller": (["intents"], ["text"], []),
    "Resources": (["library", "intents"], [], [["view", "tn/place", None]]),
    "Quill": ([], ["text"], [
        ["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]]),
    "Notes": ([], ["text"], [
        ["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]]),
}

for name, (required, optional, offers) in RELEASES.items():
    stem = FIXTURES / name.lower()
    data = package(stem.with_suffix(".wasm").read_bytes(), name,
                   interface="tn:host-trial@0.2.0", world="sandbox", state="private-1",
                   release="1.0.0", features=required, optional=optional, offers=offers)
    raw = data[68:68 + struct.unpack_from("<I", data, 64)[0]]
    for suffix, body in [(".tnapp", data), (".json", raw + b"\n")]:
        dest = stem.with_suffix(suffix)
        if sys.argv[1:] == ["--update"]:
            dest.write_bytes(body)
        if dest.read_bytes() != body:
            raise SystemExit(f"mismatch in {dest}")
    print(name, hashlib.sha256(data).hexdigest())
