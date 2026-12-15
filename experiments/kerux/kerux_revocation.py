"""Exercise the publisher outbox and present an old confirmation directly to each operator."""
import json
import sys

sys.dont_write_bytecode = True
from kerux_screen import HERE, Screening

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
        profile = "kerux/membership/1"
        return Client(route, e.file("jo/new"), pattern, profile)

    def present(name, revoked=False):
        with connect(name, "Query") as client:
            try:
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
    for name, role in [("delegate", "Delegate"), ("collection", "KeyService")]:
        with connect(name, "Command") as client:
            try:
                client.call("KeruxV1", {"Membership": {"RevokeDelegation": [role, notice]}})
                raise AssertionError("accepted withdrawal from viewer")
            except Denied as err:
                assert "expected publisher withdrawal" in str(err), err

    proof = present("delegate")
    present("collection")
    outbox = e.root / "mira" / "withdrawal"

    def withdraw(who="mira", **kwargs):
        return e.k("revoke-delegation", "society-client", e.wallet(who),
                   "public/access", outbox, **kwargs)

    withdraw("reader", refuse="expected publisher withdrawal")
    assert not outbox.exists()
    e.stop("collection")
    partial = json.loads(withdraw(refuse="pending at 1 service"))
    assert [p[0] for p in partial["pending"]] == [e.keys["collection"]["id"]]
    assert partial["acknowledged"] == [e.keys["delegate"]["id"]]
    e.stop("delegate")
    e.start("delegate","delegate",advertise=False)
    present("delegate",revoked=True)
    e.start("collection","collection",advertise=False)
    present("collection")
    complete = json.loads(withdraw())
    assert not complete["pending"] and len(complete["acknowledged"])==2
    e.stop("collection")
    e.start("collection","collection",advertise=False)
    present("collection",revoked=True)
    e.k("member-share","society-client",e.wallet("reader"),"reader/pass","reader/key")
    e.k("member-share","library-client","jo/new","jo/second","jo/second-key")

    def receipt(name):
        return next(p for p in outbox.glob("*.json") if p.name != "withdrawal.json"
                    and json.loads(p.read_bytes())["issuer"] == e.keys[name])

    saved = receipt("collection")
    original = saved.read_bytes()
    saved.write_bytes(receipt("delegate").read_bytes())
    assert json.loads(withdraw(refuse="pending at 1 service"))["pending"][0][0] == e.keys["collection"]["id"]
    saved.rename(e.root / "substituted")
    assert json.loads(withdraw()) == complete and saved.read_bytes() == original
    e.stop("collection")
    assert json.loads(withdraw()) == complete
    print(json.dumps(complete))


if __name__ == "__main__":
    with Screening(*sys.argv[1:]) as env:
        trial(env)
