"""Provision independent media operators and run their public commands."""
import json
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def write(path, value):
    path.write_text(json.dumps(value))
    return path


HERE = Path(__file__).resolve().parent


class Operators:
    def __init__(self, root, fixture, share):
        self.root = Path(root).resolve()
        self.root.mkdir(exist_ok=True, parents=True)
        self.fixture, self.share = Path(fixture).resolve(), Path(share).resolve()
        self.public = self.root / "public"
        self.public.mkdir()
        self.keys, self.networks, self.children = {}, {}, {}
        self.endpoints = tempfile.TemporaryDirectory(prefix="fixture-")
        self.bindings = {}
        self.recognized = {}
        self.link = None
        self.isolated = False
        if shutil.which("setpriv"):
            probe = subprocess.run(["setpriv", "--no-new-privs", "--landlock-access",
                                    "fs:read-file", "--landlock-rule",
                                    "path-beneath:read-file:/usr", "--", "/usr/bin/true"],
                                   capture_output=True)
            self.isolated = probe.returncode == 0
        if os.environ.get("TN_REQUIRE_ISOLATION") and not self.isolated:
            raise RuntimeError("this trial requires setpriv with Landlock support")

    def confine(self, own, *attachments):
        """Grant each daemon only its own installation and the shared transport directory."""
        if not self.isolated:
            return []
        readable = "read-file,read-dir"
        writable = readable + ",write-file,make-fifo,make-reg,make-dir,remove-file,remove-dir,refer,truncate"
        cmd = ["setpriv", "--no-new-privs", "--landlock-access", "fs:" + writable]
        for root in ["/usr", "/etc", "/dev", "/lib", "/lib64", HERE,
                     self.fixture.parent, self.share.parent, self.public, *attachments]:
            if Path(root).is_dir():
                cmd += ["--landlock-rule", f"path-beneath:{readable}:{root}"]
        for root in [own, self.endpoints.name]:
            cmd += ["--landlock-rule", f"path-beneath:{writable}:{root}"]
        return [*cmd, "--"]

    def viewer_rules(self, cmd):
        if cmd[0] != self.fixture:
            return []
        if cmd[1] == "operator" and cmd[2] in ("rotate", "introduce", "open"):
            network, wallet = cmd[3:5]
        elif cmd[1] in ("screen", "bill", "buy", "member-share", "reconcile-screen", "revoke-delegation"):
            network, wallet = cmd[2:4]
        elif cmd[1] == "play-indexed":
            network, wallet = Path(cmd[6]).parent, cmd[7]
        else:
            return []
        return self.confine((self.root / wallet).parent, self.root / network)


    def __enter__(self):
        return self

    def __exit__(self, *_):
        for name in list(self.children):
            self.stop(name)
        self.endpoints.cleanup()

    def run(self, *cmd, refuse=None, **kwargs):
        result = subprocess.run([*self.viewer_rules(cmd), *map(str, cmd)], cwd=self.root, capture_output=True, **kwargs)
        error = result.stderr.decode(errors="replace")
        if refuse is not None:
            assert result.returncode and refuse in error, (cmd, error)
        elif result.returncode:
            raise RuntimeError(f"{cmd} failed\n{error}")
        return result

    def op(self, *args, **kwargs):
        return self.run(self.fixture, "operator", *args, **kwargs).stdout

    def swarm(self, *args, **kwargs):
        return self.run(self.share, "swarm", *args, **kwargs).stdout

    def key(self, name):
        return self.public / (name + ".json")

    def wallet(self, name):
        return self.root / name / "wallet.json"

    def create(self, name, credential=None):
        if credential is None:
            credential = json.loads(self.op("create", name))
        self.keys[name] = credential
        write(self.key(name), credential)

    def endpoint(self, name):
        return Path(self.endpoints.name) / name

    def authority(self, name):
        return dict(issuer=self.keys[name], endpoint=str(self.endpoint(name)))

    def attach(self, name, network, **roles):
        directory = self.root / name
        directory.mkdir(exist_ok=True)
        roles = dict(roles, network=network)
        return write(directory / "attachment.json", {
            "profile": "tn/operators/1",
            "roles": {alias: self.keys[participant] for alias, participant in roles.items()},
            "collection": self.keys[roles.get("collection", network)]["id"],
            "networks": self.networks,
        })

    def enroll(self, name, participants, permissions=(), identity="ids"):
        setup = {
            "participants": [json.loads(self.op("register", self.wallet(p),
                                                self.key(name), self.key(name)))
                             for p in participants],
            "identity": self.authority(identity),
            "permissions": [[self.keys[a]["id"], self.keys[b]["id"]] for a, b in permissions],
        }
        path = write(self.root / name / "setup.json", setup)
        self.bindings[name] = json.loads(self.op("enroll", name, path))
        self.recognized[name] = set(participants)

    def recognize(self, network, peer, names):
        subjects = [self.keys[name]["id"] for name in names]
        selected = []
        for record in self.bindings[peer]:
            body = record["body"]
            subject = (body["Key"]["credential"]["id"] if "Key" in body
                       else body["Placement"]["subject"])
            if subject in subjects:
                selected.append(record)
        assert len(selected) == 2 * len(names)
        records = write(self.public / f"{peer}-to-{network}.json", selected)
        self.op("recognize", network, self.key(peer), records)
        # Incoming records cannot authorize introductions or route publication.

    def start(self, name, role, *, route=None, advertise=True):
        path = self.endpoint(route or name)
        assert name not in self.children and not path.exists()
        log = self.root / name / "service.log"
        with log.open("ab") as stderr:
            environment = dict(os.environ)
            if self.link and role == "swarm":
                environment["TN_EXPERIMENT_LINK"] = str(self.link)
            child = subprocess.Popen([*self.confine(self.root / name), self.fixture, "operator", "serve", ".", role, path],
                                     cwd=self.root / name, stderr=stderr, env=environment,
                                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        self.children[name] = (child, path)
        deadline = time.monotonic() + 10
        while not (path / "listen").exists():
            if child.poll() is not None or time.monotonic() > deadline:
                raise RuntimeError(f"could not start {name}\n{log.read_text()}")
            time.sleep(.01)
        if role not in ("ids", "network") and advertise:
            profile = {"swarm": "custody/2", "catalog": "fixture/catalog/1",
                       "delegate": "membership/1", "collection": "membership/1",
                       "clearer": "clearing/1", "payment": "payment/1"}[role]
            for network, members in self.recognized.items():
                if name in members:
                    self.op("advertise", name, network, profile, path)

    def stop(self, name):
        child, path = self.children.pop(name)
        child.terminate()
        child.wait(timeout=10)
        shutil.rmtree(path, ignore_errors=True)

    def locate(self, client, name):
        return json.loads(self.op("locate", client, self.key(name), "fixture/catalog/1"))


def boundaries(env):
    for name in ["society", "library", "third", "ids", "other-ids", "catalog", "jo", "reader"]:
        env.create(name)
    env.networks = {n: env.authority(n) for n in ["society", "library", "third"]}
    for name in ["society", "library", "third"]:
        env.attach(name, name)
    env.attach("ids", "society", ids="ids")
    env.attach("catalog", "society", catalog="catalog")
    env.attach("society-client", "society")
    env.attach("library-client", "library")
    env.enroll("society", ["catalog", "jo", "reader"], [("jo", "catalog")])
    env.enroll("library", ["reader", "catalog"], [("reader", "catalog"), ("jo", "catalog")])
    env.enroll("third", ["jo"], identity="other-ids")
    env.recognize("library", "society", ["catalog"])
    env.start("ids", "ids")
    env.start("society", "network")
    env.start("library", "network")
    env.start("catalog", "catalog")

    def introduce(network, who, refuse=None):
        wallet = env.root / "jo" / "new.json" if who == "new" else env.wallet(who)
        env.op("introduce", network + "-client", wallet, env.key("catalog"), "fixture/catalog/1", refuse=refuse)

    introduce("society", "jo")
    introduce("society", "reader", "circuit permission denied")
    introduce("library", "reader")
    introduce("library", "jo", "outside this directory")
    env.recognize("library", "society", ["jo"])
    introduce("library", "jo", "outside this directory")
    # The lab deliberately uses the same service and participant keys twice.
    env.enroll("library", ["jo"])
    env.recognized["library"].update(["reader", "catalog"])
    introduce("library", "jo")
    old = env.locate("library-client", "catalog")
    env.stop("catalog")
    env.start("catalog", "catalog", route="moved")
    moved = env.locate("library-client", "catalog")
    assert moved["endpoint"] != old["endpoint"] and moved["credential"] == old["credential"]
    introduce("library", "reader")

    # The third network accepts another key. Only that signed recognition is imported.
    env.start("third", "network")
    env.op("rotate", "third", env.wallet("jo"), "jo/third.json")
    foreign = json.loads(env.op("export-key", "third", env.key("jo")))
    env.op("recognize", "library", env.key("third"), write(env.public / "dispute", [foreign]))
    introduce("library", "jo")
    introduce("library", "reader")
    env.op("withdraw", "library", env.key("third"), env.key("jo"),
           "--revision", foreign["body"]["Key"]["revision"])

    env.stop("ids")
    replacement = json.loads(env.op("rotate", "society-client", env.wallet("jo"), "jo/new.json"))
    assert replacement["id"] == env.keys["jo"]["id"] and replacement != env.keys["jo"]
    answer = json.loads(env.op("resolve", "society-client", env.key("jo")))
    assert answer["credential"] == replacement and answer["credential_revision"] == 2
    assert answer["assignment"] is None
    updated = json.loads(env.op("export-key", "society", env.key("jo")))
    env.op("recognize", "library", env.key("society"), write(env.public / "updated", [updated]))
    env.start("ids", "ids")
    introduce("society", "new")
    introduce("society", "jo", "unrecognized signer")
    introduce("library", "jo")
    introduce("library", "new", "unrecognized signer")
    # The second key takes effect only after a local rotation decision.
    assert json.loads(env.op("rotate", "library-client", env.wallet("jo"), "jo/new.json")) == replacement
    introduce("library", "new")
    introduce("library", "jo", "unrecognized signer")
    for network in ["society-client", "library-client"]:
        assert [p.name for p in (env.root / network).iterdir()] == ["attachment.json"]
    print(json.dumps(dict(moved=True, isolated_conflict=True, rotated=True)))


if __name__ == "__main__":
    with Operators(*sys.argv[1:]) as operators:
        boundaries(operators)
