"""Bind each reviewable declaration to exactly one developer fixture."""
import hashlib
import struct
import sys
from sign import package, FIXTURES

RELEASES = {
    "Crop": (["images", "recipes"], [], []),
    "Square": (["images", "recipes"], [], []),
    "Panels": ([], ["prices", "orders"], []),
    "Player": (["recordings", "presentation"], [], []),
    "Screenings": (["recordings", "presentation"], ["screening"], []),
    "Sessions": (["intents"], ["presentation", "jobs"], []),
    "Sidebar": (["navigation"], [], []),
    "Shortcuts": (["navigation"], [], []),
    "Publisher": (["intents"], ["text", "editions"], []),
    "Reader": (["reading"], [], []),
    "Gazette": (["reading"], [], []),
    "Caller": (["intents"], ["text"], []),
    "Resources": (["library", "intents"], ["files"], [["view", "tn/place", None]]),
    "Files": (["files", "organize", "intents"], [], [["pick", None, "tn/sealed-file"]]),
    "Viewer": (["files"], [], [["view", "tn/sealed-file", None]]),
    "Wave": (["files"], [], [["view", "tn/sealed-file", None]]),
    "Quill": ([], ["text"], [
        ["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]]),
    "Notes": ([], ["text"], [
        ["create", None, "text/plain"], ["edit", "text/plain", "text/plain"]]),
}

def sign(name, filename, version, required, optional, offers):
    data = package((FIXTURES / (filename + ".wasm")).read_bytes(), name,
                   interface="tn:host-trial@0.7.0", world="sandbox", state="private-1",
                   release=version, features=required, optional=optional, offers=offers)
    raw = data[68:68 + struct.unpack_from("<I", data, 64)[0]]
    for suffix, body in [(".tnapp", data), (".json", raw + b"\n")]:
        dest = FIXTURES / (filename + suffix)
        if sys.argv[1:] == ["--update"]:
            dest.write_bytes(body)
        if dest.read_bytes() != body:
            raise SystemExit(f"mismatch in {dest}")
    print(name, hashlib.sha256(data).hexdigest())

for name, features in RELEASES.items():
    sign(name, name.lower(), "1.4" if name == "Crop" else "1.0" if name in ("Square", "Panels") else "1.0.0", *features)
sign("Crop", "crop-previous", "1.3", ["images"], [], [])
