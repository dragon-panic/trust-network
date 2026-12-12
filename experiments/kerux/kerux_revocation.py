"""Exercise the publisher outbox and present an old confirmation directly to each operator."""
import json
import sys

sys.dont_write_bytecode = True
from kerux_screen import HERE, HOSTS, Screening

sys.path.insert(0, str(HERE.parents[1] / "interop"))
from control import Client, Denied
from wire import compact, digest, sign


def trial(e):
    e.run("sh", HERE / "kerux-fixture.sh", "source")
    e.provision()
    e.publish()
    e.buy("jo", "public/access")
    e.buy("reader", "public/access")
    e.k("offer", "mira", "staging", "public/second", "--credits", 99, "--delegate", *e.terms)
    e.k("buy", "society-client", e.wallet("jo"), "public/second", "jo/second", "--max-credits", 99)
    e.rotate()
    membership = e.file("jo/pass")

    def connect(name, pattern):
        route = {"network": e.keys["library"]["id"], "host": e.keys[name],
                 "command": [e.kerux, "operator", "relay", e.root / "library-client", e.key(name)]}
        return Client(route, e.file("jo/new"), pattern)

    def present(name, revoked=False):
        with connect(name, "Command" if name in HOSTS else "Query") as client:
            try:
                if name in HOSTS:
                    result = client.call("Renew", {"pass": membership, "confirmation": proof})
                else:
                    request = {"Confirm": membership} if name == "delegate" else {"Issue": [membership, proof]}
                    result = client.call("KeruxV1", {"Membership": request})
            except Denied as err:
                assert revoked and "membership delegation revoked" in str(err), (name, err)
                return
            assert not revoked, name
            return result

    # Present a member's signed withdrawal directly, bypassing publisher CLI checks.
    offer = e.file("public/access")
    claim = sign(e.file("jo/new"), "authorization/revoke/1", {"grant": digest(compact(offer))})
    notice = {"offer": offer, "claim": claim}
    for name, role in [("delegate", "Delegate"), ("collection", "KeyService"), ("alice", None)]:
        with connect(name, "Command") as client:
            try:
                if role:
                    client.call("KeruxV1", {"Membership": {"RevokeDelegation": [role, notice]}})
                else:
                    client.call("RevokeDelegation", notice)
                raise AssertionError("accepted withdrawal from viewer")
            except Denied as err:
                assert "expected publisher withdrawal" in str(err), err

    proof = present("delegate")
    present("collection")
    present("alice")
    outbox = e.root / "mira" / "withdrawal"

    def withdraw(who="mira", terms=e.terms, **kwargs):
        return e.k("revoke-delegation", "society-client", e.wallet(who),
                   "public/access", outbox, *terms, **kwargs)

    withdraw("reader", refuse="expected publisher withdrawal")
    withdraw(terms=e.terms[:-4], refuse="expected three funded custody terms")
    withdraw(terms=e.terms[:-4] + e.terms[:4], refuse="duplicate custody provider")
    assert not outbox.exists()
    e.stop("bob")
    partial = json.loads(withdraw(refuse="pending at 1 service"))
    assert [p[0] for p in partial["pending"]] == [e.keys["bob"]["id"]]
    assert len(partial["acknowledged"]) == 4
    for name in ["delegate", "collection", "alice", "carol"]:
        e.stop(name)
        e.start(name, "swarm" if name in HOSTS else name, advertise=False)
        present(name, revoked=True)
        if name == "collection":
            e.k("member-share", "society-client", e.wallet("reader"), "reader/pass", "reader/key")

    # An independent delegation for the very same edition, viewer and operators survives.
    e.k("member-share", "library-client", "jo/new", "jo/second", "jo/second-key")
    e.op("renew", "library-client", "jo/new", "jo/second", e.offer("carol"))
    for name in ["delegate", "collection", "alice", "carol"]:
        e.stop(name)

    # An offline recipient still accepts the old confirmation until its own commit.
    e.start("bob", "swarm", advertise=False)
    present("bob")
    complete = json.loads(withdraw())
    assert not complete["pending"] and len(complete["acknowledged"]) == 5
    present("bob", revoked=True)

    def receipt(name):
        return next(p for p in outbox.glob("*.json") if p.name != "withdrawal.json"
                    and json.loads(p.read_bytes())["issuer"] == e.keys[name])

    bob = receipt("bob")
    original = bob.read_bytes()
    bob.write_bytes(receipt("alice").read_bytes())
    assert json.loads(withdraw(refuse="pending at 1 service"))["pending"][0][0] == e.keys["bob"]["id"]
    bob.rename(e.root / "substituted")
    assert json.loads(withdraw()) == complete and bob.read_bytes() == original
    e.stop("bob")
    assert json.loads(withdraw()) == complete
    print(json.dumps(complete))


if __name__ == "__main__":
    with Screening(*sys.argv[1:]) as env:
        trial(env)
