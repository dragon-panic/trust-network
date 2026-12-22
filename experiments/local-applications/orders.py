"""Review orders in installed Panels and exchange signed files with the simulated desk."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from desktop_lab import BIN, HERE, ROOT, Installation, install, require_offline, serve

sys.path.insert(0, str(ROOT / "interop"))
from media.host import until
from wire import compact, digest, guid, identity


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
        return json.loads(subprocess.check_output(["python3", "-B", HERE / "parts.py", action, "201"],
                                                  cwd=root, input=compact(data)))

    cmd = ["tn-app", "--network", "home", "--packages", HERE.parents[1] / "applications/guest-kit/fixtures", "--profile",
           profile, "--shortcut", "Panels", "--line"]

    def changed_terms():
        with subprocess.Popen(cmd, cwd=root, env=app.env, stdin=subprocess.PIPE,
                              stdout=subprocess.PIPE, bufsize=0) as child:
            try:
                child.stdin.write(b"enter\nactivate 2\n")
                until(child, b"y Allow once")
                (profile / "parts.json").write_bytes(compact({**terms, "stock": 2}))
                out, _ = child.communicate(b"yes\nquit\n", timeout=8)
                assert child.returncode == 0 and b"Failed" in out, out[-1200:]
            finally:
                if child.poll() is None:
                    child.kill()
                (profile / "parts.json").write_bytes(compact(terms))

    def panels(want, *events):
        result = subprocess.run(cmd, cwd=root, env=app.env, text=True, capture_output=True,
                                timeout=30, input="\n".join(["enter", *events, "quit", ""]))
        out = result.stdout
        assert result.returncode == 0 and want in out and "Worker lost" not in out, (
            want, result.stderr, out[-3200:])
        return out

    def orders():
        return set(profile.glob("parts/*/*.outgoing"))

    with serve(app, ["tn", "start", "--records"], b"yes\n"*120, ["stop"]):
        with serve(app, ["tn-agent", "serve"], app.password + b"yes\n"*100, ["agent", "lock"]):
            app.tn("persona", "create", "jo")
            app.tn("network", "enroll", "jo", "--network", "home")
            app.tn("persona", "use", "jo", "--network", "home")
        agent = ["tn-agent", "serve", "--desktop", "--orders"]
        with serve(app, agent, app.password + b"yes\n"*350, ["agent", "lock"]):
            app.tn("app", "bind", "tn-app", "jo")
            app.tn("app", "use", "tn-app", "jo")
            panels("Denied", "change 101 3", "change 102 47", "activate 2", "no")
            assert not orders()
            changed_terms()
            assert not orders()
            actions = [(3, "Reserve", "Reserved"), (5, "Buy", "Purchased")]
            if full:
                actions = [(2, "Stock", "Available 12 sufficient true"),
                           (3, "Reserve", "Reserved"), (4, "Cancel", "Cancelled"), *actions]
            for button, action, label in actions:
                previous = orders()
                out = panels("Pending", f"activate {button}", "yes")
                assert f"{action} part 7" in out and "Total 141 credits" in out, out[-2400:]
                path, = orders() - previous
                claim = json.loads(path.read_bytes())
                (root / "buyer").write_bytes(compact(claim["issuer"]))
                instruction = json.loads(bytes(claim["body"]["content"]["Value"]))
                assert instruction["action"] == action and instruction["part"] == 7
                assert not {"customer", "quantity", "unit"}.intersection(instruction)
                receipt = desk("submit", claim)
                if action in ("Stock", "Buy"):
                    panels("Indeterminate", "activate 6", "yes")
                    panels("Unavailable", f"activate {button}")
                    assert len(orders()) == len(previous) + 1
                    assert receipt == desk("status", digest(compact(claim)))
                    wrong = {**receipt, "signature": [0]*64}
                    path.with_suffix(".incoming").write_bytes(compact(wrong))
                    panels("Failed", "activate 6", "yes")
                path.with_suffix(".incoming").write_bytes(compact(receipt))
                panels(label, "activate 6", "yes")
                panels("Unavailable", "activate 6")
            assert len(orders()) == len(actions)
            expected = [["Reserved", 2], ["Purchased", 49]]
            if full:
                expected = [["Stock", 1], ["Reserved", 2], ["Cancelled", 0], *expected]
            assert desk("summary", None) == expected
    print("Installed Panels, changed terms refused, lost purchase reconciled", expected)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--smoke", action="store_true", help="exercise one reservation and purchase")
    args = parser.parse_args()
    require_offline()
    if "TN_APP_BIN" not in os.environ:
        install.build(BIN.parent, debug=True)
    with tempfile.TemporaryDirectory() as folder:
        trial(Path(folder), full=not args.smoke)
