"""Publish selected preferences, disconnect and reconcile a disposable encrypted edit."""
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tests/fixtures"))
from participants import Installation, require_offline


def trial(root, bins):
    app = Installation(root, bins)
    for verb in ["create", "get", "put", "sync", "publish", "import"]:
        assert b"Usage:" in app.run("private", verb, "--help")
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    marker = secrets.token_hex(16)
    (root / "entry").write_text(marker)
    with app.agent(24):
        with app.operator(2):
            app.tn("persona", "create", "personal")
            app.tn("network", "enroll", "personal", "--network", "home")
            app.tn("persona", "use", "personal", "--network", "home")
            app.tn("service", "add", "desk", app.tn("status")["storage"], "--profile", "ids/2")
            app.tn("service", "default", "desk", "--profile", "ids/2")
            app.tn("private", "create", "orchard", "--cache")
            published = app.tn("private", "publish", "orchard", "--include", "services")
            app.tn("service", "remove", "desk")
            restore = ["private", "import", "orchard", published["item"]]
            review = app.tn(*restore)
            assert not review["applied"]
            assert app.tn(*restore, "--apply", review["review"])["applied"]
            assert app.tn("context", "show")["preferences"]["service_defaults"]["ids/2"] == "desk"
            put = ["private", "put", "orchard", "entry", "--schema", "personal/note/1"]
            entry = app.tn(*put)
            get = ["private", "get", "orchard", entry["item"], "--schema", "personal/note/1"]
            assert app.tn(*get)["value"] == marker
        assert app.tn(*get, "--offline")["cached"]
        (root / "entry").write_text("next harvest")
        assert app.tn(*put, "--item", entry["item"], "--expected", "1", "--offline")["pending"]
        with app.operator():
            assert not app.tn("private", "sync", "orchard")["pending"]
            assert app.tn(*get)["value"] == "next harvest"
    for path in app.home.rglob("*"):
        if path.is_file():
            raw = path.read_bytes()
            assert marker.encode() not in raw
            assert ",".join(map(str, marker.encode())).encode() not in raw
    print("Verified selected preferences, private storage, offline read and committed revision 2.")
    phone_dir = root / "phone"
    phone_dir.mkdir(mode=0o700)
    phone = Installation(phone_dir, bins)
    subprocess.run(["tn-agent", "init", "--console-stdin"], env=phone.env,
                   input=phone.password * 2, check=True)
    invitation = app.tn("network", "invite", "home")
    with app.operator(), phone.agent(6):
        phone.tn("network", "join", "--name", "home", "--link", invitation["link"],
                 "--fingerprint", invitation["fingerprint"])
        assert phone.tn("persona", "list") == []
        request = phone.tn("persona", "receive", phone.home / "request")
        selection = b"personal\ninitial\nhome\nservices\norchard/1\nyes\nyes\n"
        with app.console(["tn-agent", "serve"], app.password + selection, ["agent", "lock"]):
            parcel = app.tn("persona", "send", phone.home / "request", phone.home / "package",
                            "--fingerprint", request["fingerprint"])
        phone.tn("persona", "accept", phone.home / "package", "--fingerprint", parcel["fingerprint"])
        assert phone.tn("persona", "list") == ["personal"]
        phone.tn("persona", "use", "personal", "--network", "home")
        review = phone.tn("persona", "review")
        phone.tn("persona", "review", "--apply", review["review"])
        assert phone.tn("context", "show")["preferences"]["service_defaults"]["ids/2"] == "desk"
        assert phone.tn(*get)["value"] == "next harvest"
    print("Verified one selected persona, service preference and collection key on another installation.")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as home:
        trial(Path(home), Path("target/debug").resolve())
