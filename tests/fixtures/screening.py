"""Provision disposable paid memberships and an offline-only viewing directory."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import uuid
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BIN = Path(os.environ.get("TN_APP_BIN", ROOT / "target/debug"))
WALLET = "village/wallets/jo.json"


def command(root, name, *args):
    return subprocess.check_output([BIN / name, *args], cwd=root)


def prepare(root, library, *, live=False, indexed_cuts=20):
    """Use only a fresh lab. Keep the lab and all signing keys outside the library."""
    library = library.resolve()
    library.mkdir(mode=0o700)

    def swarm(*args):
        return command(root, "trust-share", "swarm", *args)

    def fixture(*args):
        return command(root, "service-fixture", *args)

    command(root, "trust-share", "init", "village")
    swarm("issue", "village", "jo", "10000", str(uuid.uuid4()))
    hosts = ("alice", "bob", "carol")
    for host in hosts:
        swarm("init", host, "--capacity", "67108864", "--period-seconds", "3600",
              "--installment", "12", "--credits-per-kib", "1")
        swarm("enroll", "village", f"{host}/offer.json", "mira", "jo", "reader", "observer")
    shutil.copy(root / "village/attachment.json", library)
    (library / "viewer").write_text("jo")
    for index, (title, script) in enumerate([("Night screening", "indexed.sh"),
                                             ("The ferry", "short.sh")], 1):
        if live and index == 1:
            continue
        source = root / f"source{index}"
        options = [str(indexed_cuts)] if index == 1 else []
        subprocess.run(["sh", ROOT / "tests/media" / script, source, *options], check=True)
        folder = library / str(index)
        folder.mkdir(mode=0o700)
        staging = root / f"staging{index}"
        publisher = "village/wallets/mira.json"
        edition = folder / "edition"
        fixture("index", publisher, source / "film.m3u8", title, staging, edition)
        draft = json.loads((staging / "draft.json").read_bytes())
        terms = []
        for i, host in enumerate(hosts):
            offer = f"{host}/offer.json"
            agreement, receipt = f"{host}-{index}.agreement", f"{host}-{index}.receipt"
            inventory = [a for n, a in enumerate(draft["data"]) if n % 3 != i] + draft["index"]
            (root / "inventory").write_text("\n".join(bytes(a).hex() for a in inventory))
            swarm("agree", offer, publisher,
                  staging / "blocks", "inventory", agreement)
            swarm("place", "village", offer, publisher, agreement, staging / "blocks", receipt)
            terms += ["--custody", offer, agreement, receipt]
        access = f"offer{index}"
        fixture("offer", "village", staging, access, "--credits", "100", *terms)
        if live:
            return
        fixture("buy", "village", WALLET, access, folder / "pass", "--max-credits", "100")
        fixture("member-share", "village", WALLET, folder / "pass", folder / "share")
        # Local handoff of ciphertext. No paid network delivery in this trial.
        shutil.copytree(staging / "blocks", folder / "blocks")
    assert json.loads(swarm("balance", "village", "jo"))["available"] == 9800


if __name__ == "__main__":
    os.umask(0o077)
    with tempfile.TemporaryDirectory() as temp:
        prepare(Path(temp), Path(sys.argv[1]))
    print("Private lab library created. Access expires with the fixture memberships.")
