"""Review orders in installed Panels and exchange signed files with the simulated desk."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from desktop_lab import BIN, PACKAGES, ROOT, Installation, require_offline

sys.path.insert(0, str(ROOT / "interop"))
from media.host import until
from wire import compact, digest, guid, identity

REVIEW = ["host", "next", "next", "enter", *(["next"] * 7), "enter"]


def signatures(events):
    return [e for e in events if e["operation"] == "SignRecord" and "Sent" in e["detail"]]


def supplier(events):
    return [e for e in events if "SimulatedDesk" in e["recipient"]]


def charges(events):
    return [e["detail"]["Charge"]["credits"] for e in events if "Charge" in e["detail"]]


def trial(root, full):
    app = Installation(root, BIN)
    app.tn("init", "--network", "home", "--console-stdin", data=app.password * 2)
    profile = root / "profile"
    profile.mkdir(mode=0o700)
    seller = dict(id=guid(), seed=list(os.urandom(32)))
    (root / "seller").write_bytes(compact(seller))
    terms = dict(provider=identity(seller), stock=1, reserve=2, purchase=49,
                 limit=49, through=int(time.time()) + 600)
    (profile / "parts.json").write_bytes(compact(terms))

    def desk(action, data):
        return json.loads(subprocess.check_output(["python3", "-B", ROOT / "tests/fixtures/parts.py", action, "201"],
                                                  cwd=root, input=compact(data)))

    cmd = ["tn-app", "--network", "home", "--packages", PACKAGES, "--profile",
           profile, "--shortcut", "Panels", "--line"]

    def changed_terms(button, action, field, price):
        previous, signed = orders(), agent_signatures()
        with subprocess.Popen(cmd, cwd=root, env=app.env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, bufsize=0) as child:
            try:
                child.stdin.write(f"enter\nactivate {button}\n".encode())
                # The console can wrap in the middle of "price".
                review = until(child, b"y Allow once").replace(b"\n", b"")
                assert f"{action} part 7".encode() in review, review
                assert f"price {terms[field]} ".encode() in review, review
                (profile / "parts.json").write_bytes(compact({**terms, field: price}))
                out, _ = child.communicate(b"yes\nquit\n", timeout=8)
                assert child.returncode == 0 and b"Failed" in out, out[-1200:]
            finally:
                if child.poll() is None:
                    child.kill()
                (profile / "parts.json").write_bytes(compact(terms))
        assert orders() == previous and agent_signatures() == signed

    def paused_purchase():
        from presentation import Window
        from managers import inspect_choose

        previous, signed = orders(), agent_signatures()
        with Window(app, "jo", "Panels", profile="profile") as p:
            p.send("inspect")
            inspect_choose(p, "Permissions")
            inspect_choose(p, "Pause before spending commitment")
            inspect_choose(p, "Close")
            for decision in ("refuse", "change", "continue"):
                p.send("activate", id=5)
                assert p.view["title"] == "Before privileged work", p.view
                assert p.view["allow_label"] == "Continue once" and p.view["deny_label"] == "Refuse"
                assert "price 49" in str(p.view["rows"])
                assert orders() == previous and agent_signatures() == signed
                if decision == "change":
                    try:
                        (profile / "parts.json").write_bytes(compact({**terms, "purchase": 48}))
                        p.decide()
                        assert p.view["kind"] == "form"
                        p.contains("Conflict")
                    finally:
                        (profile / "parts.json").write_bytes(compact(terms))
                elif decision == "continue":
                    ticket = p.view["ticket"]
                    p.decide()
                    assert p.view["title"] == "Host approval"
                    p.send("allow", ticket=ticket)
                    assert p.view["title"] == "Host approval"
                    p.decide(False)
                else:
                    p.decide(False)
                assert orders() == previous and agent_signatures() == signed

    def panels(want, *events, review=False, recording=True):
        commands = ["enter", *events, *(REVIEW if review else []), "quit", ""]
        flags = [] if recording else ["--no-activity"]
        result = subprocess.run([*cmd, *flags], cwd=root, env=dict(app.env, TN_CHECK_ACTIVITY="1"),
                                text=True, capture_output=True, timeout=30, input="\n".join(commands))
        out = result.stdout
        assert result.returncode == 0 and want in out and "Worker lost" not in out, (
            want, result.stderr, out[-3200:])
        if review:
            assert "Activity - Panels" in out, out[-2500:]
        snapshots = [line.split(" ", 1)[1] for line in result.stderr.splitlines()
                     if line.startswith("session-activity ")]
        if not recording:
            assert not snapshots
            return out, []
        raw, = snapshots
        for secret in (str(root), compact(terms["provider"]["key"]).decode(), "signature",
                       "handle", "quantity", "customer", app.password.decode().strip()):
            assert secret not in raw
        snapshot = json.loads(raw)
        assert not snapshot["truncated"] and not snapshot["gaps"]
        observed = [e for e in snapshot["events"] if e["guest"] == "Panels"]
        assert observed and all(e["source"] == "Desktop" for e in observed)
        assert all("Sent" not in e["detail"] for e in supplier(observed))
        return out, observed

    def orders():
        return set(profile.glob("parts/*/*.outgoing"))

    def agent_signatures():
        return sum(json.loads(line)["operation"] == "record"
                   for line in (app.home / "audit.jsonl").read_bytes().splitlines())

    with app.operator(120, "--records"):
        with app.agent(100):
            app.tn("persona", "create", "jo")
            app.tn("network", "enroll", "jo", "--network", "home")
            app.tn("persona", "use", "jo", "--network", "home")
        with app.agent(350, "--desktop", "--orders"):
            app.tn("program", "--network", "home", "bind", "tn-app", "jo")
            app.tn("program", "--network", "home", "use", "tn-app", "jo")
            before = agent_signatures()
            edit = ["change 101 3", "change 102 47"]
            panels("Total 141 credits", *edit, recording=False)
            out, local = panels("Total 141 credits", *edit, review=True)
            assert "local estimate edit" in out and not supplier(local)
            assert not any("Sent" in e["detail"] for e in local)
            assert sum(e["operation"] == "Draft" and e["detail"] == "Action" for e in local) == 2
            _, refused = panels("Denied", "activate 2", "no")
            assert any(e["operation"] == "Stock" and e["detail"] == {"Outcome": "Refused"}
                       for e in refused)
            assert not signatures(refused) and not supplier(refused)
            assert not orders()
            changed_terms(2, "Stock", "stock", 2)
            assert not orders() and agent_signatures() == before
            actions = [(3, "Reserve", "Reserved"), (5, "Buy", "Purchased")]
            if full:
                actions = [(2, "Stock", "Available 12 sufficient true"),
                           (3, "Reserve", "Reserved"), (4, "Cancel", "Cancelled"), *actions]
            observed_charges = []
            for button, action, label in actions:
                previous = orders()
                if action == "Buy":
                    # Even a lower price inside the ceiling invalidates the
                    # displayed purchase. The reservation remains usable.
                    paused_purchase()
                    changed_terms(5, "Buy", "purchase", 48)
                    before_block = agent_signatures()
                    _, refused = panels("Denied", "activate 5", "block")
                    assert not signatures(refused) and not supplier(refused)
                    blocked, detail = panels("Unavailable", "activate 5")
                    assert "Host approval" not in blocked and not supplier(detail)
                    out, stock = panels("Denied", "activate 2", "no")
                    assert "Stock part 7" in out and not signatures(stock)
                    assert orders() == previous and agent_signatures() == before_block
                    panels("Local rule removed", *REVIEW[:4], *(["next"] * 14), "enter", "enter", "yes", recording=False)
                out, queued = panels("Pending", f"activate {button}", "yes", review=True)
                assert f"{action} part 7" in out and "Total 141 credits" in out, out[-2400:]
                assert "part, payer, terms" in out and "Simulated desk" in out
                assert not charges(queued)
                path, = orders() - previous
                claim = json.loads(path.read_bytes())
                (root / "buyer").write_bytes(compact(claim["issuer"]))
                instruction = json.loads(bytes(claim["body"]["content"]["Value"]))
                assert instruction["action"] == action and instruction["part"] == 7
                assert not {"customer", "quantity", "unit"}.intersection(instruction)
                scope = {"Order": digest(f"activity/order/1/{path.stem}".encode())}
                operation = {"Buy": "Purchase", "Cancel": "CancelOrder"}.get(action, action)

                def check_desk(events):
                    steps = supplier(events)
                    assert steps and all(e["recipient"] == {"SimulatedDesk": seller["id"]}
                                         and e["operation"] == operation and e["scope"] == scope
                                         and e["subject"] == claim["issuer"]["id"] for e in steps)
                    for value in (instruction["session"], instruction["operation"], claim["issuer"]["key"],
                                  claim["body"]["item"]["key"], claim["signature"]):
                        assert compact(value) not in compact(events)
                    return steps

                signed, = signatures(queued)
                fields, = [e for e in check_desk(queued) if e["detail"] == {
                    "Access": {"direction": "Out", "category": "OrderFields"}}]
                recorded, = [e for e in check_desk(queued) if "OrderTerms" in e["detail"]]
                assert recorded["attempt"] == fields["attempt"]
                assert recorded["detail"]["OrderTerms"] == {
                    "credits": instruction["price"], "ceiling": instruction["ceiling"],
                    "through": instruction["through"]}
                assert signed["recipient"] == "Agent" and signed["action"] == fields["action"]
                assert signed["sequence"] < fields["sequence"]
                receipt = desk("submit", claim)
                if action in ("Stock", "Buy"):
                    _, missing = panels("Indeterminate", "activate 6", "yes")
                    assert any(e["detail"] == {"Outcome": "Unknown"} for e in check_desk(missing))
                    assert not charges(missing) and not signatures(missing)
                    _, blocked = panels("Unavailable", f"activate {button}")
                    assert not supplier(blocked) and not signatures(blocked)
                    assert len(orders()) == len(previous) + 1
                    assert receipt == desk("status", digest(compact(claim)))
                    wrong = {**receipt, "signature": [0]*64}
                    path.with_suffix(".incoming").write_bytes(compact(wrong))
                    _, rejected = panels("Failed", "activate 6", "yes")
                    assert not charges(rejected) and not signatures(rejected)
                    assert not any("Trust" in e["detail"] for e in check_desk(rejected))
                path.with_suffix(".incoming").write_bytes(compact(receipt))
                out, recovered = panels(label, "activate 6", "yes", "inspect", "back", review=True)
                assert not signatures(recovered) and recovered[0]["session"] != fields["session"]
                assert any(e["detail"] == {"Outcome": "Recovered"} and e["operation"] == "OrderStatus"
                           for e in recovered)
                steps = check_desk(recovered)
                assert any(e["detail"] == {"Trust": {"claim": "Receipt", "evidence": "SupplierSignature"}}
                           for e in steps)
                charged, = charges(steps)
                assert charged == receipt["body"]["charged"] and f"verified charge {charged} credits" in out
                assert f"{receipt['body']['result']} · verified charge {charged} credits" in out, out[-3800:]
                observed_charges.append([receipt["body"]["result"], charged])
                _, repeated = panels("Unavailable", "activate 6")
                assert not charges(repeated) and not supplier(repeated)
                assert agent_signatures() == before + len(observed_charges)
            assert len(orders()) == len(actions)
            expected = [["Reserved", 2], ["Purchased", 49]]
            if full:
                expected = [["Stock", 1], ["Reserved", 2], ["Cancelled", 0], *expected]
            assert desk("summary", None) == observed_charges == expected
    print("Installed Panels, changed terms refused, lost purchase reconciled", expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--smoke", action="store_true", help="exercise one reservation and purchase")
    args = parser.parse_args()
    require_offline()
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder), full=not args.smoke)
