"""A fresh reader and a copied reader on disposable Linux installations."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline
from participants import install, join

NOTE = "personal/note/1"
CHOICES = "test/choices/1"
TEXT = "Harvest at six"
LOCAL = "Leave this draft here"


def denied(site, reason, *args):
    result = subprocess.run(["tn", "-o", "json", *args], cwd=site.root, env=site.env,
                            capture_output=True, timeout=20)
    assert result.returncode == 1 and not result.stdout and reason.encode() in result.stderr, args


def enroll(site, person):
    site.tn("persona", "create", person)
    reader = site.tn("network", "enroll", person, "--network", "home")["subject"]
    site.tn("persona", "use", person, "--network", "home")
    assert site.tn("whoami")["identity"] == reader
    return reader


def install_desktop(site):
    # Begin without any admitted releases. Verify against the operator's list,
    # independently of the participant's old installation and saved profile.
    desk = site.root / "bin"
    (desk / "packages").mkdir(parents=True)
    for name in ("tn-app", "tn-worker"):
        shutil.copy(Path(os.environ["TN_TEXT_BIN"]) / name, desk / name)
    inventory = desk / "admissions.json"
    inventory.write_text("[]")
    inventory.chmod(0o444)

    def release(*args, ok=True):
        result = subprocess.run([desk / "tn-app", "releases", *args], cwd=site.root,
                                env=site.env, capture_output=True, timeout=15)
        assert (result.returncode == 0) == ok, (args, result.stderr)
        return result.stdout

    assert not release("list")
    reviewed = json.loads((ROOT / "runtime/tn-app/linux/reviewed.json").read_bytes())
    for name in ("Sidebar", "Notes"):
        record, = [r for r in reviewed if r["app"] == name]
        source = PACKAGES / (name.lower() + ".tnapp")
        assert json.loads(release("inspect", source))["sha256"] == record["sha256"]
        release("install", source, ok=False)
        release("approve", source, record["sha256"], record["kind"])
        release("install", source)
        assert (desk / "packages" / source.name).read_bytes() == source.read_bytes()
    assert sorted(json.loads(line)["app"] for line in release("list").splitlines()) == ["Notes", "Sidebar"]
    print("Fresh host admitted Sidebar and Notes. Notes SHA-256",
          sha256((desk / "packages/notes.tnapp").read_bytes()).hexdigest(), flush=True)
    return desk / "tn-app"


def desktop(site, host, *events, theme=None):
    args = [host, "--line", "--profile", site.root / "profile", "--shortcut", "Notes"]
    if theme:
        args.extend(["--theme", theme])
    result = subprocess.run(args, input="\n".join(["enter", *events, "quit", ""]),
                            env=site.env, cwd=site.root, capture_output=True,
                            check=True, timeout=15, text=True)
    assert "Text:" in result.stdout and "Worker lost" not in result.stdout
    return result.stdout


def setup(owner):
    owner.tn("program", "--network", "home", "bind", "tn-app", "mira")
    assert owner.tn("program", "--network", "home", "show", "tn-app")["personas"] == ["mira"]
    assert LOCAL in desktop(owner, BIN / "tn-app", "theme", "theme-save", "change 7 " + LOCAL)
    theme = json.loads((owner.root / "profile/theme-v1.json").read_bytes())
    assert theme["compact"]

    def create(name):
        c = owner.tn("private", "create", name)
        return c["subject"] + "/" + c["collection"]

    def put(name, schema, value):
        path = owner.root / "entry"
        path.write_text(value)
        return owner.tn("private", "put", name, path, "--schema", schema)["item"]

    source, withheld = create("orchard"), create("payroll")
    note = put("orchard", NOTE, TEXT)
    choices = put("orchard", CHOICES, json.dumps({"theme": theme, "item": note}))
    put("payroll", NOTE, "Private payroll")
    return source, withheld, choices, note


def restore(owner, phone, host, grant, choices, note):
    request, parcel = phone.root / "request", phone.root / "parcel"
    fingerprint = phone.tn("persona", "receive", request)["fingerprint"]
    package = owner.tn("private", "share", "orchard", request, parcel, "--version", "1",
                       "--grant", grant, "--fingerprint", fingerprint)
    phone.tn("private", "accept", "fruit", parcel, "--cache", "--fingerprint", package["fingerprint"])
    choices = json.loads(phone.tn("private", "get", "fruit", choices, "--schema", CHOICES)["value"])
    assert set(choices) == {"theme", "item"} and choices["item"] == note
    selected = phone.tn("private", "get", "fruit", choices["item"], "--schema", NOTE)
    assert selected["value"] == TEXT and not selected["cached"]
    denied(phone, "reader cannot write", "private", "remove", "fruit", note, "--expected", "1")

    theme = phone.root / "appearance.json"
    theme.write_text(json.dumps(choices["theme"]))
    audit = phone.home / "audit.jsonl"
    before = audit.read_bytes()
    assert LOCAL not in desktop(phone, host, "theme-save", theme=theme)
    assert (owner.root / "profile/theme-v1.json").read_bytes() == (phone.root / "profile/theme-v1.json").read_bytes()
    assert LOCAL not in desktop(phone, host)
    assert audit.read_bytes() == before
    assert phone.tn("persona", "list") == ["phone"]
    assert all(app["program"] != str(host) and app["name"] != "tn-app"
               for app in phone.tn("program", "list"))
    print("Compact restored. The selected reference opened through the reader CLI."
          " Notes resumed without the old draft or a signer binding.", flush=True)


def trial(root):
    owner, laptop, phone = [install(root, BIN, name) for name in ("home", "laptop", "phone")]
    with owner.operator(100), owner.agent(160, "--desktop"):
        mira = enroll(owner, "mira")
        source, withheld, choices, note = setup(owner)
        join(owner, laptop, "home")
        join(owner, phone, "home")
        with laptop.agent(40):
            original = enroll(laptop, "laptop")
        # Counterexample only. Duplicate a stopped, single-reader test vault in
        # a fourth disposable home. No part of this copy goes to the phone.
        copy = Installation(root / "copy", BIN)
        copy.password = laptop.password
        (copy.home / "networks").mkdir(parents=True)
        copy.home.chmod(0o700)
        for path in ("vault.json", "networks/home"):
            shutil.copy(laptop.home / path, copy.home / path)

        def grant(reader):
            result = owner.tn("private", "grant", "orchard", reader, "--access", "both",
                              "--through", "2100000000")
            assert result["reader"] == reader and result["keys"] == 0
            return result["grant"]

        def withdraw(reference):
            receipt = owner.tn("private", "withdraw", "orchard", reference)
            assert receipt["withdrawn"] == reference and receipt["receipt"]["signature"]

        watch = ("watch", source, "--once")

        def snapshot(site):
            batch = site.tn(*watch)
            assert {r["key"] for r in batch["records"]} == {choices, note}
            assert TEXT not in str(batch)

        with phone.agent(100), laptop.agent(60), copy.agent(60):
            replacement = enroll(phone, "phone")
            assert len({mira, original, replacement}) == 3
            host = install_desktop(phone)
            assert LOCAL not in desktop(phone, host)
            copy.tn("persona", "use", "laptop", "--network", "home")
            for site in (laptop, copy):
                assert site.tn("whoami")["identity"] == original
            denied(phone, "private assignment", *watch)
            shared = grant(original)
            personal = grant(replacement)
            assert shared != personal
            for site in (laptop, copy, phone):
                snapshot(site)
            denied(phone, "private assignment", "watch", withheld, "--once")
            assert not phone.tn("private", "list")
            restore(owner, phone, host, personal, choices, note)
            withdraw(personal)
            denied(phone, "resource permission denied", *watch)
            denied(phone, "resource permission denied", "private", "get", "fruit", note, "--schema", NOTE)
            old = phone.tn("private", "get", "fruit", note, "--schema", NOTE, "--offline")
            assert old["cached"] and old["value"] == TEXT
            assert phone.tn("whoami")["identity"] == replacement
            for site in (laptop, copy):
                snapshot(site)
            print("Withdrew the phone grant. Both other readers continued. The earlier cache survived.", flush=True)
            withdraw(shared)
            for site in (laptop, copy):
                denied(site, "resource permission denied", *watch)
                assert site.tn("whoami")["identity"] == original
            snapshot(owner)
            print("Withdrew the laptop grant. Both copies lost the next poll. Owner still reads.", flush=True)


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder))
