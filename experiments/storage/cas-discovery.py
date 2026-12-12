"""Compare root leases and direct block leases on the same three independent peers."""
import argparse
import json
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[2]
CLI = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/trust-share"


def run(work):
    work.mkdir(parents=True, exist_ok=True)

    def cmd(*args):
        return subprocess.check_output([CLI, *args], cwd=work, text=True).strip()

    def swarm(*args):
        return cmd("swarm", *args)

    cmd("init", "network")
    (work / "source").write_bytes(bytes(range(256)) * 112)
    cmd("cas", "pack", "source", "blocks", "share", "--mode", "small")
    root = bytes(json.loads((work / "share").read_text())["share"]["root"]).hex()
    addresses = sorted(p.name for p in (work / "blocks").iterdir())
    peers = ["alice", "bob", "carol"]
    offers = [p + "/offer.json" for p in peers]
    for name in peers:
        swarm("init", name, "--capacity", "65536", "--period-seconds", "3600", "--installment", "12",
              "--credits-per-kib", "1")
    for offer in offers:
        swarm("enroll", "network", offer, "mira", "reader", *offers)
    for idx in (1, 2):
        swarm("join", "network", peers[idx], offers[idx-1])

    groups = []
    for idx, (name, offer) in enumerate(zip(peers, offers)):
        group = [a for i, a in enumerate(addresses) if i % 3 == idx or a == root]
        groups.append(group)
        (work / (name + "-list")).write_text("\n".join(group))
        swarm("agree", offer, "network/wallets/mira.json", root, "blocks", name + "-list", name + "-terms")
        swarm("place", "network", offer, "network/wallets/mira.json", name + "-terms", "blocks", name + "-receipt")

    result = {}
    for isolated in (False, True):
        leases = copies = registrations = 0
        for name in peers:
            if isolated:
                batch = json.loads(swarm("announce-blocks", "network", name, offers[0], name + "-list"))
                copies += batch["acknowledged_records"]
                registrations += batch["registration_requests"]
                leases += batch["announcements"]
            else:
                _, count = json.loads(swarm("announce", "network", name, offers[0], root))
                copies += count
                registrations += count
                leases += 1
        totals = dict(lookup_hops=0, empty_replies=0, have_queries=0, failed_have_queries=0)
        for addr in addresses:
            found = json.loads(swarm("locate", "--measure", "network", "network/wallets/reader.json",
                                     offers[0], addr, *([] if isolated else ["--root", root])))
            expected = {name for name, group in zip(peers, groups) if addr in group}
            actual = {Path(p["body"]["endpoint"]).name for p in found["providers"]}
            if actual != expected:
                raise RuntimeError(f"wrong candidates for {addr}: {actual}, expected {expected}")
            for field in totals:
                totals[field] += found[field]
        result["block_leases" if isolated else "root_leases"] = dict(
            announcements=leases, registration_requests=registrations, acknowledged_lease_copies=copies, confirmed_blocks=len(addresses), **totals)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="fresh directory for this experiment")
    run(parser.parse_args().work.resolve())
