"""Run the 32 MiB paid swarm through the release CLI in a fresh directory."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
CLI = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "release/trust-share"
SIZE = 32 * 1024**2


def run(d, period):
    d.mkdir(parents=True, exist_ok=True)
    if any(d.iterdir()):
        raise ValueError("choose an empty experiment directory")

    def cmd(*args):
        return subprocess.check_output([CLI, *map(str, args)], cwd=d, text=True).strip()

    def swarm(*args):
        return cmd("swarm", *args)

    def offer(p):
        return p + "/offer.json"

    def wallet(p):
        return "network/wallets/" + p + ".json"

    def account(p):
        return json.loads(swarm("balance", "network", p))

    def content(p):
        return json.loads((d / p).read_text())

    def place(node, owner, blocks, items):
        (d / (node + "-list")).write_text("\n".join(items))
        swarm("agree", offer(node), wallet(owner), root, blocks, node + "-list", node + "-term")
        swarm("place", "network", offer(node), wallet(owner), node + "-term", blocks, node + "-receipt")

    def read(viewer, entry, session, output, cap, *extra, interrupt=False, expect_missing=None):
        args = [CLI, "swarm", "read", "network", wallet(viewer), offer(entry), "share",
                session, "--cap", str(cap), *map(str, extra)]
        before = time.monotonic()
        with (d / output).open("wb") as dest, (d / (output + ".log")).open("wb") as log:
            proc = subprocess.Popen(args, cwd=d, stdout=dest, stderr=log)
            if interrupt:
                while (d / output).stat().st_size < 2**20 and proc.poll() is None:
                    time.sleep(0.02)
                assert proc.poll() is None, "provider must leave during an active read"
                (d / "bob/wallet.json").rename(d / "bob-offline")
            code = proc.wait()
        elapsed = time.monotonic() - before
        log = (d / (output + ".log")).read_text()
        if expect_missing:
            assert code and expect_missing in log, log
        elif code:
            raise RuntimeError(log)
        metrics = next(json.loads(line)["network"] for line in reversed(log.splitlines()) if line.startswith('{"'))
        return dict(seconds=round(elapsed, 3), output_bytes=(d / output).stat().st_size, **metrics)

    cmd("init", "network")
    for viewer in ["reader", "jo"]:
        swarm("issue", "network", viewer, 200000)
    with (d / "source").open("wb") as f:
        for i in range(32):
            f.write(hashlib.shake_256(str(i).encode()).digest(2**20))
    cmd("cas", "pack", "source", "blocks", "share")
    root = bytes(content("share")["share"]["root"]).hex()
    addresses = sorted(p.name for p in (d / "blocks").iterdir())
    peers = ["alice", "bob", "carol"]
    all_nodes = [*peers, "single", "seed"]
    for name, rate in zip(all_nodes, [1, 1, 2, 1, 2]):
        swarm("init", name, "--capacity", 48*1024**2, "--period-seconds", period,
              "--installment", 12 if name in peers else 0, "--credits-per-kib", rate)
    for name in all_nodes:
        swarm("enroll", "network", offer(name), "mira", "observer", "reader", "jo", *map(offer, all_nodes))
    for node, entry in [("bob", "alice"), ("carol", "bob")]:
        swarm("join", "network", node, offer(entry))
    groups = {}
    for i, node in enumerate(peers):
        groups[node] = [a for k, a in enumerate(addresses) if a == root or k % 3 != i]
        assert len(groups[node]) < len(addresses)
        place(node, "mira", "blocks", groups[node])
        swarm("permit", "network", node, node + "-term", "reader")
        swarm("announce", "network", node, offer("alice"), root, "--ttl", 3600)
        finding = swarm("audit-retention", "network", offer(node), node + "-term", node + "-receipt", 0, node + "-audit")
        assert json.loads(finding) == "Passed"
    place("single", "mira", "blocks", addresses)
    swarm("permit", "network", "single", "single-term", "jo")
    swarm("announce", "network", "single", offer("single"), root, "--ttl", 3600)
    (d / "blocks").rename(d / "offline-staging")
    (d / wallet("mira")).rename(d / "offline-publisher-wallet")
    with (d / "source").open("rb") as f:
        expected = hashlib.file_digest(f, "sha256").hexdigest()
    (d / "source").rename(d / "offline-source")
    baseline = read("jo", "single", "baseline", "single-copy", 80000)
    assert hashlib.file_digest((d / "single-copy").open("rb"), "sha256").hexdigest() == expected
    read("jo", "single", "tail-probe", "probe-byte", 1024, "--start", SIZE-1, "--length", 1)
    tail, = (p.name for p in (d / "tail-probe/blocks").iterdir() if p.name != root)
    for node in peers:
        if tail in groups[node]:
            (d / node / "blocks" / tail).rename(d / (node + "-tail"))
    # An earlier tracker outage leaves the other two peers able to answer.
    (d / "carol/wallet.json").rename(d / "carol-offline")
    lookup = json.loads(swarm("lookup", "network", wallet("reader"), offer("alice"), root))
    assert any(not hop["answered"] for hop in lookup["trace"])
    (d / "carol-offline").rename(d / "carol/wallet.json")
    first = read("reader", "alice", "reader-session", "prefix", 80000, interrupt=True, expect_missing=tail)
    n = first["output_bytes"]
    assert 0 < n < SIZE
    with (d / "offline-source").open("rb") as f:
        assert (d / "prefix").read_bytes() == f.read(n)
    for node in peers:
        if tail in groups[node]:
            (d / (node + "-tail")).rename(d / node / "blocks" / tail)
    resume = read("reader", "alice", "reader-session", "complete", 80000)
    with (d / "complete").open("rb") as f:
        assert hashlib.file_digest(f, "sha256").hexdigest() == expected
    selected = read("reader", "alice", "reader-session", "range", 80000, "--start", 262096, "--length", 8)
    with (d / "offline-source").open("rb") as f:
        f.seek(262096)
        assert (d / "range").read_bytes() == f.read(8)
    assert selected["dispatches"] == 0
    (d / "bob-offline").rename(d / "bob/wallet.json")
    swarm("sync", "network", "bob", offer("alice"))
    swarm("join", "network", "seed", offer("alice"))
    place("seed", "reader", "reader-session/blocks", [root, tail])
    swarm("permit", "network", "seed", "seed-term", "jo")
    swarm("announce", "network", "seed", offer("alice"), root)
    read("jo", "seed", "from-seed", "seed-byte", 1024, "--start", SIZE-1, "--length", 1)
    assert (d / "seed-byte").read_bytes() == (d / "probe-byte").read_bytes()
    ends = [content(node + "-term")["body"]["end"] for node in peers]
    time.sleep(max(0, max(ends) - time.time()+0.05))
    retention = {}
    for node in peers:
        for _ in range(2):
            swarm("settle-retention", "network", offer(node), node + "-term", node + "-receipt", node + "-audit", node + "-posting")
        retention[node] = content(node + "-posting")["Posted"]["body"]["paid"]
    sessions = {s: json.loads(swarm("spending", s)) for s in ["reader-session","baseline","tail-probe","from-seed"]}
    payouts = {node: 0 for node in all_nodes}
    owners = {tuple(content(offer(node))["body"]["payout"]["id"]): node for node in all_nodes}
    for session in sessions.values():
        assert session["allocated"] == session["posted"] <= session["cap"]
        for row in session["transfers"]:
            p = row["posting"]["body"]
            payouts[owners[tuple(p["payee"])]] += p["paid"]
    balances = {n: account(offer(n))["available"] for n in all_nodes}
    assert all(balances[n] == payouts[n] + retention.get(n, 0) for n in all_nodes)
    assert account("mira")["available"] == 1000000-sum(retention.values())
    for viewer, paid in [("reader",sessions["reader-session"]["posted"]),("jo",sum(sessions[s]["posted"] for s in ("tail-probe","from-seed","baseline")))]:
        b = account(viewer)
        assert b["available"] == 200000-paid and b["reserved"] == 0
    count = len(sessions["reader-session"]["transfers"])
    assert count == len(addresses) == first["dispatches"] + resume["dispatches"]
    assert first["peak_concurrent_providers"] >= 2 and sum(payouts[n] > 0 for n in peers) >= 2
    return dict(logical_bytes=SIZE, sha256=expected, stored_block_count=count,
                stored_bytes=count*262144, provider_inventory_counts={k:len(v) for k,v in groups.items()},
                baseline=baseline, interrupted=first, resumed=resume, cached_range=selected,
                baseline_mib_per_second=round(32/baseline["seconds"],2),
                recovery_mib_per_second=round(32/(first["seconds"]+resume["seconds"]),2),
                duplicate_gets=first["dispatches"]+resume["dispatches"]-count, missing_address=tail,
                session_fees={s:v["posted"] for s,v in sessions.items()}, retention=retention,
                delivery=payouts, closing_provider_balances=balances)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--period-seconds", type=int, default=90)
    args = parser.parse_args()
    print(json.dumps(run(args.work.resolve(), args.period_seconds), indent=2))
