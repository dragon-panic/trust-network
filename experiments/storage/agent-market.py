"""Buy retention and a verified delivery without the clients' wallet files."""
from pathlib import Path
import json
import os
import subprocess
import uuid
import sys
import tempfile

HERE = Path(__file__).resolve().parent
BIN = HERE.parents[1] / "target/debug"
sys.path.insert(0, str(HERE.parents[1] / "tests/fixtures"))
from participants import agent


def trial(work):
    home = work / "participant"
    env = dict(os.environ, TN_HOME=str(home))
    def run(*args):
        return subprocess.check_output([BIN / "trust-share", *args], cwd=work, env=env, timeout=45)

    def swarm(*args):
        return run("swarm", *args)

    run("init", "network")
    swarm("issue", "network", "jo", "1024", str(uuid.uuid4()))
    offer = "supplier/offer.json"
    swarm("init", "supplier", "--capacity", "1048576", "--period-seconds", "3600",
          "--installment", "12", "--credits-per-kib", "1")
    swarm("enroll", "network", offer, "mira", "jo", "observer")
    data = b"One sealed recording"
    (work / "source").write_bytes(data)
    run("cas", "pack", "source", "blocks", "share")
    root = bytes(json.loads((work / "share").read_bytes())["share"]["root"]).hex()
    (work / "inventory").write_text(root)
    policy = work / "policy"
    policy.write_text(json.dumps({"applications": [
        {"name": exe, "manager": True, "program": str(BIN / exe),
         "allow": [{"operation": op} for op in ops.split()]}
        for exe, ops in [("tn", "list import"), ("trust-share", "list connect retain delivery")]]}))
    with agent(BIN / "tn", home, b"yes\nyes\nno\nyes\nyes\nyes\n", "--policy", policy):
        for who in ("mira", "jo"):
            wallet = work / "network/wallets" / f"{who}.json"
            subprocess.check_output([BIN / "tn", "identity", "import", who, wallet], env=env)
            wallet.rename(work / f"{who}.offline")
        agree = ["agree", offer, "agent:mira", "blocks", "inventory", "agreement"]
        try:
            swarm(*agree)
            raise AssertionError("expected denied agreement")
        except subprocess.CalledProcessError:
            assert not (work / "agreement").exists()
        swarm(*agree)
        swarm("place", "network", offer, "agent:mira", "agreement", "blocks", "receipt")
        read = ["read", "network", "agent:jo", offer, "share", "view", "--cap", "256"]
        for _ in range(2):
            assert swarm(*read) == data
        status = json.loads(swarm("spending", "view"))
        assert status["posted"] == 256 and len(status["transfers"]) == 1
        print("Agent denied and then accepted storage. One paid delivery and one warm replay.")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        trial(Path(temp))
