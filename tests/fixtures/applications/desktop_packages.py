"""Sign each reference application's own declaration using the public fixture key."""
import argparse
import hashlib
import json
import struct
import tomllib
from sign import FIXTURES, package

APPLICATIONS = FIXTURES.parent


def declaration(name):
    return json.loads((APPLICATIONS / name / "declaration.json").read_bytes())


EDITOR = declaration("quill")["permissions"]


def permissions(*optional, required=()):
    return dict(profile="application-runtime/1", required=list(required), optional=list(optional))


def sign(filename, fields, update, *, component=None):
    inventory = APPLICATIONS / "catalogs" / (filename + ".json")
    if inventory.exists():
        fields = dict(fields, inventory=json.loads(inventory.read_bytes()))
    if fields.keys() & {"publisher", "length", "sha256"}:
        raise ValueError("the signer supplies the key and component identity")
    name = fields.pop("app")
    data = package((FIXTURES / ((component or filename) + ".wasm")).read_bytes(), name, **fields)
    raw = data[68:68 + struct.unpack_from("<I", data, 64)[0]]
    for suffix, body in [(".tnapp", data), (".json", raw + b"\n")]:
        dest = FIXTURES / (filename + suffix)
        if update and (not dest.exists() or dest.read_bytes() != body):
            dest.write_bytes(body)
        if dest.read_bytes() != body:
            raise SystemExit(f"mismatch in {dest}")
    print(filename, hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true")
    update = parser.parse_args().update
    # Independent publishers assign their own sequence when signing.
    notes = dict(declaration("notes"), sequence=3)
    releases = {"notes": notes, "applications": dict(declaration("applications"), sequence=2)}
    for name in tomllib.loads((APPLICATIONS / "Cargo.toml").read_text())["workspace"]["members"]:
        sign(name, releases[name].copy() if name in releases else declaration(name), update)
    # Compare releases and permissions independently of the installed set.
    sign("crop-previous", dict(declaration("crop"), release="1.3", sequence=1, features=["images"]), update)
    # Neither reduced declaration may request a collection listing at launch.
    del notes["list_on_open"]
    sign("notes-readonly", dict(notes, permissions=permissions(["read-text", "selected"])),
         update, component="notes")
    sign("resources-nolist", dict(declaration("resources"), permissions=permissions()),
         update, component="resources")
    sign("observe", dict(notes, app="Observe", release="1.0.1", sequence=2, features=["text"], optional=[],
                         offers=[], permissions=permissions(required=[["read-snapshot", "snapshot"]])),
         update, component="notes")
