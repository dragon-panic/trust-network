"""A paid screening with independently running, separately provisioned operators."""
import json
from pathlib import Path
import sys

from kerux_operators import Operators, write

HERE = Path(__file__).resolve().parent
HOSTS = ["alice", "bob", "carol"]
SERVICES = ["collection", "payment", "clearer", "delegate"]
CATALOGS = ["club", "shelves", "third"]
VIEWERS = ["jo", "reader"]


class Screening(Operators):
    def k(self, *args, **kwargs):
        return self.run(self.kerux, *args, **kwargs).stdout

    def file(self, name):
        return json.loads((self.root / name).read_bytes())

    def offer(self, name):
        return self.public / (name + ".offer")

    def provision(self, period=1800, seed=False):
        networks = ["society", "library"]
        for name in [*networks, "ids", "mira", "arbiter", "observer", *CATALOGS, *VIEWERS, *SERVICES]:
            self.create(name)
        for name in HOSTS:
            profile = json.loads(self.swarm(
                "init", name, "--capacity", 536870912, "--period-seconds", period,
                "--installment", 12, "--credits-per-kib", 1))
            write(self.offer(name), profile)
            self.create(name, profile["issuer"])
        if seed:
            profile = json.loads(self.swarm(
                "init", "seed", "--capacity", 536870912, "--period-seconds", period,
                "--installment", 0, "--credits-per-kib", 1, "--payout", self.key("jo")))
            write(self.offer("seed"), profile)
            self.create("seed", profile["issuer"])
        self.networks = {n: self.authority(n) for n in networks}
        roles = {n: n for n in [*SERVICES, *VIEWERS, "mira", "arbiter", "observer"]}
        for network in networks:
            self.attach(network, network)
            self.attach(network + "-client", network, **roles)
        self.attach("ids", "society", ids="ids")
        if seed:
            self.attach("seed", "society", **roles)
        for name in ["mira", "observer", *SERVICES, *HOSTS]:
            self.attach(name, "society", **roles, **({"auditor": "observer"} if name == "payment" else {}))
        for name in CATALOGS:
            self.attach(name, "society" if name == "club" else "library", catalog=name)
        for account in ["mira", *VIEWERS]:
            self.op("fund", "payment", self.key(account), 1000000)
        public = [*VIEWERS, *SERVICES, *HOSTS, "mira"]
        if seed:
            public.append("seed")
        view = [(v, s) for v in VIEWERS for s in [*SERVICES, *HOSTS]]
        policy = [*view, ("clearer", "payment"), ("mira", "collection"), ("mira", "delegate"), ("mira", "payment")]
        policy += [("observer", "payment"), *[(name, "payment") for name in HOSTS]]
        if seed:
            policy += [(name, "seed") for name in ["seed", "jo", "reader"]]
        policy += [(v, h) for v in ["mira", "observer", *HOSTS] for h in HOSTS]
        self.enroll("society", [*public, "observer", "club"],
                    policy + [(v, "club") for v in VIEWERS])
        self.enroll("library", ["shelves", "third", *VIEWERS],
                    view + [(v, c) for v in VIEWERS for c in ["shelves", "third"]])
        self.recognize("library", "society", [p for p in public if p not in VIEWERS])
        for name in ["ids", *networks]:
            self.start(name, "ids" if name == "ids" else "network")
        for name in [*SERVICES, *HOSTS, *CATALOGS]:
            self.start(name, "swarm" if name in HOSTS else "catalog" if name in CATALOGS else name)
        if seed:
            self.start("seed", "swarm")
        for name in HOSTS[1:]:
            self.swarm("join", name, name, self.offer("alice"))

    def publish(self, alternate=False, refuse_renewal=None, control=False, seeker=False):
        self.k("index", self.wallet("mira"), "source/film.m3u8", "Night screening",
               "staging", "public/edition")
        draft = self.file("staging/draft.json")
        self.root_id = bytes(draft["child"]["share"]["root"]).hex()
        self.data = [bytes(a).hex() for a in draft["data"]]
        self.pages = [bytes(a).hex() for a in draft["index"]]
        self.cap = (len(self.data) + len(self.pages)) * 256
        terms = []
        self.groups = {}
        for i, host in enumerate(HOSTS):
            items = self.pages + [a for n, a in enumerate(self.data) if n % 3 != i]
            if control and host == "alice":
                items = self.pages + self.data
            else:
                assert len(items) < len(self.pages) + len(self.data)
            self.groups[host] = items
            inventory = self.public / (host + ".list")
            inventory.write_text("\n".join(items))
            agreement = self.public / (host + ".agreement")
            receipt = self.public / (host + ".receipt")
            self.swarm("agree", self.offer(host), self.wallet("mira"), self.root_id,
                       "staging/blocks", inventory, agreement)
            self.swarm("place", "mira", self.offer(host), self.wallet("mira"),
                       agreement, "staging/blocks", receipt)
            terms += ["--custody", self.offer(host), agreement, receipt]
            self.swarm("exposure", host, "--bytes", 2097152)
            if not control or host == "alice":
                self.swarm("permit", host, host, agreement, "jo",
                           *([] if host == refuse_renewal else ["--renewable"]))
                if seeker:
                    self.swarm("permit", host, host, agreement, "reader")
                self.swarm("announce", host, host, self.offer("alice"), self.root_id, "--ttl", 3600)
        self.terms = terms
        self.k("offer", "mira", "staging", "public/access", "--credits", 100, "--delegate", *terms)
        if alternate:
            self.k("offer", "mira", "staging", "public/no-delegate", "--credits", 100, *terms)
        self.reference = bytes(self.file("public/access")["body"]["edition"]).hex()
        for catalog in CATALOGS[:2]:
            self.list_film(catalog)

    def list_film(self, catalog):
        ref = self.op("list", catalog, self.key("mira"), "public/edition", "public/access")
        assert ref.decode().strip() == self.reference

    def open_film(self, network, catalog, wallet):
        ref = self.op("open", network + "-client", wallet, self.key(catalog), self.reference,
                      "jo/" + catalog + ".film", "jo/" + catalog + ".offer")
        assert ref.decode().strip() == self.reference
        assert (self.root / "jo" / (catalog + ".film")).read_bytes() == (self.public / "edition").read_bytes()
        assert (self.root / "jo" / (catalog + ".offer")).read_bytes() == (self.public / "access").read_bytes()

    def buy(self, who="jo", offer="jo/club.offer"):
        return self.k("buy", "society-client", self.wallet(who), offer, who + "/pass", "--max-credits", 100)

    def screen(self, *options, library=False, host="alice", **kwargs):
        network, wallet, catalog = (("library-client", "jo/new", "shelves")
                                    if library else ("society-client", self.wallet("jo"), "club"))
        return self.run(self.kerux, "screen", network, wallet, "jo/pass", "jo/" + catalog + ".film",
                        self.offer(host), "jo/session", "--cap", self.cap, *options, **kwargs)

    def bill(self, library=False):
        network, wallet = ("library-client", "jo/new") if library else ("society-client", self.wallet("jo"))
        return json.loads(self.k("bill", network, wallet, "jo/pass"))

    def lost_reply(self, network):
        return ["--", sys.executable, "-B", HERE / "kerux-link.py", "--drop-role", "clearer", "--drop-once", "jo/dropped",
                network + "/attachment.json", self.kerux, "operator", "relay", network, self.key("clearer")]

    def rotate_viewer(self, name):
        # These are independent registrations. Both networks require a countersignature.
        replacements = [json.loads(self.op("rotate", client, self.wallet(name), name + "/new"))
                        for client in ("society-client", "library-client")]
        assert replacements[0] == replacements[1]
        return replacements[0]

    def rotate(self):
        self.new = self.rotate_viewer("jo")
        assert self.new["id"] == self.keys["jo"]["id"] and self.new != self.keys["jo"]
        self.op("introduce", "library-client", self.wallet("jo"), self.key("shelves"),
                refuse="unrecognized signer")

    def renew(self, host, **kwargs):
        return self.op("renew", "library-client", "jo/new", "jo/pass", self.offer(host), **kwargs)

    def close_studio(self):
        self.stop("club")
        for name in ["mira", "staging", "source"]:
            (self.root / name).rename(self.root / ("offline-" + name))


def trial(e):
    e.run("sh", HERE / "kerux-fixture.sh", "source")
    original = b"".join(p.read_bytes() for p in sorted((e.root / "source").glob("*.ts")))
    e.provision()
    e.publish(alternate=True, refuse_renewal="bob")
    e.cap += 256
    e.open_film("society", "club", e.wallet("jo"))
    assert e.buy() == e.buy()
    e.buy("reader", "public/no-delegate")
    e.k("member-share", "society-client", e.wallet("jo"), "jo/pass", "jo/key")
    e.screen("--count", 1, "--output", "jo/play.ts")
    prefix = (e.root / "jo/play.ts").read_bytes()
    assert original.startswith(prefix) and 0 < len(prefix) < len(original)
    bad = e.root / "jo/session/blocks" / e.data[1]
    assert not bad.exists()
    bad.write_bytes(bytes(262144))
    e.screen("--resume", "--output", "jo/play.ts", refuse="wrong stored address")
    bad.unlink()
    stopped = json.loads(e.k("screen-status", "jo/session"))
    uncertain, = [t for t in stopped["spending"]["transfers"] if t["state"] == "dispatch uncertain"]
    before = e.bill()
    assert before["delivery"]["body"]["reserved"] == 256
    assert before["delivery"]["body"]["posted"] == 512
    e.close_studio()
    e.stop("collection")
    e.k("member-share", "library-client", e.wallet("reader"), "reader/pass", "reader/missing",
        refuse="issuance unavailable")
    assert not (e.root / "reader/missing").exists()
    replay = e.k("play-indexed", "jo/club.film", "jo/key", "jo/session/blocks", "jo/session",
                 "library-client/attachment.json", e.wallet("jo"), "--count", 1)
    assert replay == prefix
    (e.root / "jo/key").unlink()
    e.start("collection", "collection", advertise=False)
    e.rotate()
    e.rotate_viewer("reader")
    e.k("member-share", "library-client", "reader/new", "reader/pass", "reader/denied",
        refuse="publisher withheld delegation")
    e.open_film("library", "shelves", "jo/new")
    e.list_film("third")
    e.open_film("library", "third", "jo/new")
    e.renew("bob", refuse="household has not authorized")
    e.stop("bob")
    e.stop("carol")
    e.start("carol", "swarm", route="carol-moved")
    for host in ["alice", "carol"]:
        permit = json.loads(e.renew(host))
        assert permit["body"]["viewer"] == e.new
    assert e.bill(library=True) == before
    e.screen("--resume", "--output", "jo/play.ts", library=True, refuse="uncertain dispatch")
    e.screen("--resume", "--output", "jo/play.ts", "--replace-order", uncertain["request"],
             *e.lost_reply("library-client"), library=True, refuse="peer closed before reply")
    recorded = e.bill(library=True)
    assert recorded["delivery"]["body"]["posted"] == 768
    assert (e.root / "jo/play.ts").read_bytes() == prefix
    for _ in range(2):
        for service in ["payment", "clearer"]:
            e.stop(service)
            e.start(service, service, advertise=False)
        report = json.loads(e.k("reconcile-screen", "library-client", "jo/new", "jo/session"))
        assert report["spending"]["posted"] == 768
        assert e.bill(library=True) == recorded
    e.screen("--resume", "--output", "jo/play.ts", library=True)
    assert (e.root / "jo/play.ts").read_bytes() == original
    after = e.bill(library=True)
    assert after["membership"] == before["membership"]
    assert after["delivery"]["body"]["reserved"] == 256
    assert after["delivery"]["body"]["posted"] == e.cap - 256
    assert after["delivery"]["body"]["unused"] == 0
    print(json.dumps(dict(posted=e.cap-256, reserved=256, same_edition=True, delegated=True, cached=True)))


if __name__ == "__main__":
    with Screening(*sys.argv[1:]) as screening:
        trial(screening)
