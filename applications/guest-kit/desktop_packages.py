"""Bind each reviewable declaration to exactly one developer fixture."""
import hashlib
import json
import struct
import sys
from sign import package, FIXTURES

RELEASES = {
    "Crop": (["images", "recipes"], [], []),
    "Square": (["images", "recipes"], [], []),
    "Panels": ([], ["prices", "orders"], []),
    "Player": (["recordings", "presentation"], [], []),
    "Screenings": (["recordings", "presentation"], [], []),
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


def permissions(*optional, required=()):
    return dict(profile="application-runtime/1", required=list(required), optional=list(optional))


READ_ONLY = permissions(["read-text", "selected"])
EDITOR = permissions(["read-text", "selected"], ["create-text", "collection"],
                     ["revise-text", "selected"], ["return-reference", "result"])
REQUESTS = {
    "notes": EDITOR,
    "quill": EDITOR,
    "caller": READ_ONLY,
    "publisher": READ_ONLY,
    "resources": permissions(required=[["list-items", "collection"]]),
    "notes-readonly": READ_ONLY,
    "resources-nolist": permissions(),
    "observe": permissions(required=[["read-snapshot", "snapshot"]]),
}


def sign(name, filename, version, required, optional, offers, *, component=None):
    limits = {"permissions": REQUESTS[filename]} if filename in REQUESTS else {}
    inventory = FIXTURES.parent / "catalogs" / (filename + ".json")
    if inventory.exists():
        limits["inventory"] = json.loads(inventory.read_bytes())
    data = package((FIXTURES / ((component or filename) + ".wasm")).read_bytes(), name,
                   interface="tn:host-trial@0.12.0", world="sandbox", state="private-1",
                   release=version, features=required, optional=optional, offers=offers, **limits)
    raw = data[68:68 + struct.unpack_from("<I", data, 64)[0]]
    for suffix, body in [(".tnapp", data), (".json", raw + b"\n")]:
        dest = FIXTURES / (filename + suffix)
        if sys.argv[1:] == ["--update"] and (not dest.exists() or dest.read_bytes() != body):
            dest.write_bytes(body)
        if dest.read_bytes() != body:
            raise SystemExit(f"mismatch in {dest}")
    print(filename, hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    versions = {"Crop": "1.4", "Square": "1.0", "Panels": "1.0"}
    for name, features in RELEASES.items():
        sign(name, name.lower(), versions.get(name, "1.0.0"), *features)
    sign("Crop", "crop-previous", "1.3", ["images"], [], [])
    sign("Notes", "notes-readonly", "1.0.0", *RELEASES["Notes"], component="notes")
    sign("Resources", "resources-nolist", "1.0.0", *RELEASES["Resources"], component="resources")
    sign("Observe", "observe", "1.0.0", ["text"], [], [], component="notes")
