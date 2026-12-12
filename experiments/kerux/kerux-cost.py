"""Four cold purchases with payment and custody histories varied independently."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import statistics
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
CLI = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")).resolve() / "release/trust-share"


def counters(path):
    counts = Counter()
    for line in path.read_text().splitlines():
        kind, aggregate, value = line.split()
        counts[kind] += int(value)
        if kind in ("write", "projection"):
            counts[kind + "_files"] += 1
        if aggregate == "trust_payment::Accounts" or aggregate.endswith("::payment::Accounts"):
            counts["payment_" + kind] += int(value)
        if aggregate.endswith("::custody::State"):
            counts["custody_" + kind] += int(value)
    return dict(counts)


def experiment(work, mode, payment, custody):
    work.mkdir(parents=True)
    environment = dict(os.environ, KERUX_REPLAY=str(int(mode == "replay")),
                       KERUX_BATCH=str(int(mode == "batch")))

    def run(*args):
        return subprocess.check_output([CLI, *map(str, args)], cwd=work, env=environment)

    def swarm(*args):
        return run("swarm", *args)

    run("init", "village")
    swarm("issue", "village", "jo", 1000000)
    source = work / "source"
    with source.open("wb") as f:
        for n in range(32):
            f.write(hashlib.shake_256(str(n).encode()).digest(2 ** 20))
    expected = hashlib.sha256(source.read_bytes()).hexdigest()
    run("cas", "pack", "source", "blocks", "share")
    root = bytes(json.loads((work / "share").read_text())["share"]["root"]).hex()
    inventory = sorted(p.name for p in (work / "blocks").iterdir())
    assert len(inventory) == 130
    (work / "inventory").write_text("\n".join(inventory))
    offer = "home/offer.json"
    wallet = "village/wallets/mira.json"
    swarm("init", "home", "--capacity", 50000000, "--period-seconds", 7200,
          "--installment", 0, "--credits-per-kib", 1)
    swarm("enroll", "village", offer, "mira", "jo", offer)
    swarm("agree", offer, wallet, root, "blocks", "inventory", "term")
    swarm("place", "village", offer, wallet, "term", "blocks", "receipt")
    swarm("announce", "village", "home", offer, root, "--ttl", 3600)
    swarm("permit", "village", "home", "term", "jo")
    # These independent prefix events leave the buyer's funds and the
    # household's effective capacity identical in all four cells.
    for _ in range(payment):
        swarm("issue", "village", "reader", 1)
    for n in range(custody):
        swarm("exposure", "home", "--bytes", 2097152 + n % 2)
    swarm("exposure", "home", "--bytes", 2097152)

    def balances():
        return [json.loads(swarm("balance", "village", a)) for a in ("jo", offer)]

    rows = []
    for i in range(4):
        session = f"reader-{i}"
        trace = work / (session + ".trace")
        args = [CLI, "swarm", "read", "village", "village/wallets/jo.json", offer, "share",
                session, "--cap", "33280"]
        start = time.perf_counter()
        result = subprocess.run(args, cwd=work, capture_output=True,
                                env=dict(environment, KERUX_COUNTERS=str(trace)))
        seconds = time.perf_counter() - start
        assert not result.returncode, result.stderr.decode()
        assert hashlib.sha256(result.stdout).hexdigest() == expected
        network = json.loads(result.stderr)["network"]
        assert network["dispatches"] == 130
        statement = swarm("spending", session)
        (work / (session + ".statement")).write_bytes(statement)
        report = json.loads(statement)
        assert report["posted"] == 33280
        orders = [t["request"] for t in report["transfers"]]
        assert len(set(orders)) == 130
        evidence = [p for p in (work / session / "orders").rglob("*.json")
                    if p.read_bytes().startswith(b'{"Verified":')]
        assert len(evidence) == 130
        totals = counters(trace)
        assert totals["events"] and totals["write_files"] and totals["circuit"]
        rows.append(dict(purchase=i+1, seconds=round(seconds, 4), counters=totals, network=network,
                         evidence_bytes=sum(p.stat().st_size for p in evidence)))
        print(mode, payment, custody, i + 1, round(seconds, 2), flush=True)
    before = balances()
    assert [a["available"] for a in before] == [1000000 - 4 * 33280, 4 * 33280]
    assert all(a["reserved"] == 0 for a in before)
    projections = list(work.rglob(".projection"))
    for p in projections:
        p.unlink()
    assert balances() == before
    for i in range(4):
        session = f"reader-{i}"
        assert swarm("spending", session) == (work / (session + ".statement")).read_bytes()
    return dict(mode=mode, payment_prefix=payment, custody_prefix=custody, purchases=rows,
                source_sha256=expected, projections_removed=len(projections), balances=before)


def summarize(work, path):
    result = dict(binary_sha256=hashlib.sha256(CLI.read_bytes()).hexdigest(),
                  version=subprocess.check_output(["rustc","--version"],text=True).strip(),
                  modes={})
    for mode in ["replay", "snapshot", "batch"]:
        rows = json.loads((work / (mode+".json")).read_bytes())
        assert len(rows)==4
        purchases=[p for row in rows for p in row["purchases"]]
        assert len(purchases)==16
        result["modes"][mode] = dict(
            median_seconds=statistics.median(p["seconds"] for p in purchases),
            total_seconds=round(sum(p["seconds"] for p in purchases),4),
            median_circuits=statistics.median(p["counters"]["circuit"] for p in purchases),
            median_events=statistics.median(p["counters"]["events"] for p in purchases),
            median_wait_ms=round(statistics.median(p["counters"]["wait_ns"] for p in purchases)/1e6,3),
            trials=rows)
    path.write_text(json.dumps(result,indent=2)+"\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--mode", choices=["replay", "snapshot", "batch"])
    parser.add_argument("--summarize",type=Path,help="combine three existing experiment results")
    parser.add_argument("--prefix", type=int, default=256)
    args = parser.parse_args()
    work = args.directory.resolve()
    if args.summarize:
        return summarize(work,args.summarize)
    if not args.mode:
        parser.error("choose --mode or --summarize")
    work.mkdir(parents=True, exist_ok=True)
    rows = []
    for payment, custody in [(0, 0), (args.prefix, 0), (0, args.prefix), (args.prefix, args.prefix)]:
        rows.append(experiment(work / f"{args.mode}-{payment}-{custody}", args.mode, payment, custody))
        (work / (args.mode + ".json")).write_text(json.dumps(rows, indent=2) + "\n")


if __name__ == "__main__":
    main()
