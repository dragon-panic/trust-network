"""Join by invitation and verify independent reader permissions over local IPC."""
from hashlib import sha256
from pathlib import Path
import subprocess
import tempfile

from local import Installation, require_offline


def install(root, bins, name):
    location = root / name
    location.mkdir(mode=0o700)
    app = Installation(location, bins)
    app.tn("init", "--network", name, "--console-stdin", data=app.password * 2)
    return app


def join(source, target, name, *options):
    offer = source.tn("network", "invite", name, *options)
    inspected = target.tn("network", "join", "--inspect", "--link", offer["link"])
    assert inspected["fingerprint"] == offer["fingerprint"]
    result = target.tn("network", "join", "--name", name, "--link", offer["link"],
                       "--fingerprint", offer["fingerprint"])
    assert not result["enrolled"]
    return offer


def note(app, name, network, value):
    app.tn("persona", "create", name)
    app.tn("network", "enroll", name, "--network", network)
    app.tn("context", "use", f"{name}@{network}")
    app.tn("collection", "create", "notes", "--schema", "personal/note/1")
    assert not app.tn("collections")["incomplete"]
    address = "notes/" + sha256(b"Friday").hexdigest()
    (app.root / "entry").write_text(value)
    app.tn("put", address, "entry", "--schema", "personal/note/1", "--expected", "0")
    assert app.tn("get", address)["value"] == value
    return address


def grant(app, network, address, subject):
    for service in (app.tn("whoami")["network"], app.tn("status")["storage"]):
        app.tn("network", "permit", network, subject, service)
    app.tn("access", "lookup", "notes", subject, "--allow")
    return app.tn("access", "grant", address, subject, "--through", "2100000000")["grant"]


def trial(root, bins):
    home = install(root, bins, "home")
    with home.operator(40), home.agent(48):
        address = note(home, "personal", "home", "Meet at the orchard")
        original = home.tn("describe", "item", address)["evidence"]
        uri = home.tn("address", address)
        home.tn("service", "add", "desk", home.tn("status")["storage"], "--profile", "ids/1")
        folder = root / "phone"
        folder.mkdir(mode=0o700)
        phone = Installation(folder, bins)
        subprocess.run(["tn-agent", "init", "--console-stdin"], env=phone.env,
                       input=phone.password * 2, check=True)
        with phone.agent(12):
            offer = join(home, phone, "home", "--once")
            assert phone.tn("persona", "list") == []
            phone.tn("persona", "create", "reader")
            reader = phone.tn("network", "enroll", "reader", "--network", "home",
                              "--offer", offer["offer"])["subject"]
            phone.tn("context", "use", "reader@home")
            decision = grant(home, "home", address, reader)
            assert phone.tn("get", uri)["value"] == "Meet at the orchard"
            home.tn("access", "withdraw", decision)
            failure = subprocess.run(["tn", "get", uri], env=phone.env, capture_output=True)
            assert failure.returncode and not failure.stdout
        assert home.tn("describe", "item", address)["evidence"] == original
        family = install(root, bins, "family")
        with family.operator(14), family.agent(10):
            supper = note(family, "host", "family", "Supper at seven")
            join(home, family, "home")
            join(family, home, "family")
            assert home.tn("whoami")["context"] == "personal@home"
            offer = home.tn("federation", "offer", "family", "--identity", "personal", "--out", "key")
            assert offer["pending"] and offer["kind"] == "credential"
            family.tn("federation", "accept", home.root / "key", "--peer", "home", "--out", "receipt")
            home.tn("federation", "ack", "family", family.root / "receipt")
            grant(family, "family", supper, offer["subject"])
            remote = family.tn("address", supper)
            assert home.tn("--context", "personal@family", "get", remote)["value"] == "Supper at seven"
            home.tn("federation", "withdraw", "family", "--out", "withdrawal")
            family.tn("federation", "accept", home.root / "withdrawal", "--peer", "home", "--out", "end")
            assert not home.tn("federation", "ack", "family", family.root / "end")["pending"]
            assert subprocess.run(["tn", "--context", "personal@family", "get", remote],
                                  env=home.env, capture_output=True).returncode
        assert home.tn("describe", "item", address)["evidence"] == original
        print("Verified reader withdrawal and scoped federation. Home evidence unchanged.")


if __name__ == "__main__":
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder), Path("target/debug").resolve())
