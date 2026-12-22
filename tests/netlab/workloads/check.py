"""Check lab reports and compare the four signed note trials without opening sockets."""
import argparse
import json
from pathlib import Path
import re
import sys


# This table is independent of the scripts driving the two installations.
EXPECTED = (
    ("enrolled", dict(grant="active", circuits="neither"),
     dict(offer="verified", resolve="verified", read="directory")),
    ("directory", dict(circuits="directory", lookup="allowed"), dict(read="storage")),
    ("storage", dict(circuits="storage"), dict(read="directory")),
    ("lookup", dict(circuits="both", lookup="private"), dict(read="private")),
    ("granted", dict(lookup="allowed"),
     dict(read="verified", revision=1, signature="verified", receipt="verified",
          content="verified", monday="item", listing="refused")),
    ("withdrawn", dict(withdraw="confirmed", owner="verified"), dict(live="item", fresh="item")),
    ("restart", dict(restart="verified", grant="active"),
     dict(enrollment="recovered", attachment="verified", fresh="item", monday="item", range="verified")),
)
BOUNDARY = dict(callback="refused", write="refused", administration="refused")


def verify_note(rows, network):
    common = []
    for row, (stage, owner, reader) in zip(rows, EXPECTED, strict=True):
        extra = BOUNDARY if network and stage == "granted" else {}
        if set(row) != {"stage", "owner", "reader"} or row["stage"] != stage:
            raise ValueError(f"expected stage {stage}")
        for role, expected in (("reader", reader | extra), ("owner", owner)):
            for pair, (operation, result) in zip(row[role], expected.items(), strict=True):
                if pair != [operation, result] or type(pair[1]) is not type(result):
                    raise ValueError(f"unexpected {role} {operation} at {stage}")
                if operation not in extra:
                    common.append((stage, role, *pair))
    return common


def validate_digests(digests):
    required = {"tn", "tn-node", "tn-agent", "note-reader", "manifest", "script"}
    if not isinstance(digests, dict) or set(digests) != required or not all(
            isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value) for value in digests.values()):
        raise ValueError("expected four executable hashes, script and manifest")


def compare(directory):
    def report(name):
        path = directory / name
        if Path(str(path) + ".exit").read_text().strip() != "0":
            raise ValueError(f"{name} launcher failed")
        return path.read_text().splitlines()

    lines = report("fifo.log")
    probe = "Verified private FIFO and Unix socket peer. IPv4/IPv6 TCP and UDP denied."
    if lines.count(probe) != 1:
        raise ValueError("missing IPC isolation probe")
    local, = [json.loads(line.removeprefix("tn-note ")) for line in lines if line.startswith("tn-note ")]
    if local["fifo"] is not True or set(local) != {"fifo", "trace", "digests", "elapsed_ms"}:
        raise ValueError("missing live FIFO exchange")
    elapsed = {"fifo": local["elapsed_ms"]}
    if type(elapsed["fifo"]) is not int or elapsed["fifo"] <= 0:
        raise ValueError("invalid FIFO workload duration")
    digests = local["digests"]
    validate_digests(digests)
    build = digests["manifest"][:16]
    if lines.count("Acceptance build " + build) != 1:
        raise ValueError("different IPC build")
    reference = verify_note(local["trace"], network=False)
    for medium in ("veth", "tun", "tap"):
        lines = report("note-" + medium + ".jsonl")
        verify(lines, medium, note=True, comparison=(digests, reference), elapsed=elapsed)
    return build, elapsed


def topology(medium):
    media = {"mixed": ["tap", "veth", "tun"]}.get(medium, medium.split(","))
    if len(media) == 1:
        media *= 3
    if len(media) != 3 or set(media) - {"tun", "tap", "veth"}:
        raise ValueError("invalid link selection")
    return media


def verify(lines, medium, quic=False, note=False, relay=False, screen=None, race=False, capacity=False,
           *, comparison=None, elapsed=None):
    media = topology(medium)
    machines = {
        "laptop": {"roof0": "10.77.1.1", "alt0": "10.77.3.1"},
        "relay": {"west0": "10.77.1.2", "east0": "10.77.2.1"},
        "host": {"line0": "10.77.2.2", "alt0": "10.77.3.2"},
    }
    ends = {"A": ("laptop", "relay"), "B": ("relay", "host"), "C": ("laptop", "host")}
    devices = {"A": ["roof0", "west0"], "B": ["east0", "line0"], "C": ["alt0", "alt0"]}
    if race:
        machines["second"] = {"roof0": "10.77.4.1", "alt0": "10.77.5.1"}
        machines["relay"]["west1"] = "10.77.4.2"
        machines["host"]["alt1"] = "10.77.5.2"
        ends.update(A2=("second", "relay"), C2=("second", "host"))
        devices.update(A2=["roof0", "west1"], C2=["alt0", "alt1"])
    records = iter(lines)
    last_time = 0
    count = delivered = 0

    def read(kind, **expected):
        nonlocal last_time
        line = next(records, None)
        if line is None:
            raise ValueError("missing " + kind)
        record = json.loads(line)
        if record["event"] != kind or any(
                record[key] != value or type(record[key]) != type(value)
                for key, value in expected.items()):
            raise ValueError(f"expected {kind} {expected}")
        if type(record["ms"]) is not int or record["ms"] < last_time:
            raise ValueError("invalid clock")
        last_time = record["ms"]
        return record

    def pair(link, blocked=()):
        nonlocal count, delivered
        for sender in ends[link]:
            count += 1
            success = sender not in blocked
            row = read("udp", number=count, sender=sender, link=link, received=success)
            if any(type(row[key]) is not int or row[key] < 0 for key in ("tx_bytes", "rx_bytes")):
                raise ValueError("invalid byte counters")
            if success:
                if row["sent"] is not True or min(row["tx_bytes"], row["rx_bytes"]) < 8:
                    raise ValueError("missing interface evidence")
                delivered += 1
            if sender in blocked and (count == (71 if race else 31)) and row["sent"] is not True:
                raise ValueError("loss probe never left the sender socket")

    def stages():
        rows = []
        for stage, _, _ in EXPECTED:
            row = read("checked", stage=stage)
            rows.append({k: v for k, v in row.items() if k not in ("event", "ms")})
        trace = verify_note(rows, network=True)
        if comparison and trace != comparison[1]:
            raise ValueError(f"{medium} diverged from FIFO")

    def result_note():
        read("note", friday=True, monday=False, callback=False, after_withdrawal=False,
             after_restart=False, receipt_recovered=True)

    read("topology", requested=medium)
    if quic or note:
        if medium not in {"veth", "tap", "tun"}:
            raise ValueError("one medium required")
        read("connected", link="C", medium=medium, devices=devices["C"])
        for role in ends["C"]:
            read("confined", machine=role, interfaces={"alt0": machines[role]["alt0"]})
        pair("C")
        read("link", link="C", up=False)
        pair("C", ends["C"])
        read("link", link="C", up=True)
        read("mtu", link="C", bytes=1280)
        pair("C")
        read("mtu", link="C", bytes=1500)
        ready = read("ready", media=[medium], direct=True)["ms"]
        ports = {"port": 44443}
        if note:
            ports = {"ports": [44443, 44444]}
            digests = read("artifacts")["digests"]
            validate_digests(digests)
            if comparison and digests != comparison[0]:
                raise ValueError(f"{medium} used different programs, manifest or script")
            stages()
        elif "duplicate 100%" not in read("shape", link="C", sender="laptop")["state"]:
            raise ValueError("missing transport duplicates")
        for role in ends["C"]:
            row = read("traffic", machine=role, device="alt0", address=machines[role]["alt0"], **ports)
            for key in ("rx_bytes", "tx_bytes", "rx_packets", "tx_packets"):
                if type(row[key]) is not int or row[key] <= 0:
                    raise ValueError("missing QUIC traffic")
        if note:
            result_note()
            if elapsed is not None:
                if last_time <= ready:
                    raise ValueError("missing note workload duration")
                elapsed[medium] = last_time - ready
        else:
            result = read("calculator", answer=42, executions=1, saturated_at=8)
            for key in ("hop_us", "service_us", "query_us"):
                if type(result[key]) is not int or result[key] <= 0:
                    raise ValueError("missing timing")
        if next(records, None) is not None:
            raise ValueError("unexpected trailing event")
        return count, delivered

    for key, driver in zip(ends, media + [media[0], media[2]]):
        read("connected", link=key, medium=driver, devices=devices[key])
    for role, interfaces in machines.items():
        read("confined", machine=role, interfaces=interfaces)
    for key in ends:
        pair(key)
    for cut in ends:
        read("link", link=cut, up=False)
        for key in ends:
            pair(key, ends[cut] if key == cut else ())
        read("link", link=cut, up=True)
        pair(cut)
    if "loss 100%" not in read("shape", link="A", sender="laptop")["state"]:
        raise ValueError("missing one-way loss")
    pair("A", ("laptop",))
    if "netem" in read("shape", link="A", sender="laptop")["state"]:
        raise ValueError("traffic control never cleared")
    pair("A")
    read("link", link="C", up=False)
    read("ready", media=media, fallback=False)
    def traffic(phase, port, paths):
        counters = {}
        for key in paths:
            for role, dev in zip(ends[key], devices[key]):
                row = read("traffic", phase=phase, port=port, link=key, machine=role, device=dev,
                           address=machines[role][dev])
                for name in ("rx_bytes", "tx_bytes", "rx_packets", "tx_packets"):
                    if type(row[name]) is not int or row[name] < 0:
                        raise ValueError("invalid traffic measurement")
                counters[key, role] = row
        return counters

    def active(counters, key):
        for role in ends[key]:
            if min(counters[key, role][d + "_bytes"] for d in ("rx", "tx")) < 1000:
                raise ValueError("missing application traffic on " + key)

    def quiet(counters, key):
        # TAP may emit Ethernet neighbor discovery on a disconnected cable.
        for role in ends[key]:
            for d in ("rx", "tx"):
                row = counters[key, role]
                n = row[d + "_packets"]
                if n == 0 and row[d + "_bytes"] == 0:
                    continue
                if media[2] != "tap" or n > 4 or row[d + "_bytes"] != n * 42:
                    raise ValueError("unexpected early use of " + key)

    budget = 0 if screen == "relay" else 40000000

    def reserve():
        read("reserved", bytes=8000000, nanocents=budget, over_budget_refused=True)

    def withdrawal():
        closed = read("withdrawn", bindings=2, circuits=2)
        if closed["peak_kib"] <= 0 or not 0 < closed["peak_frame"] <= 16384:
            raise ValueError("missing relay resources")
        return closed["accepted"]

    if screen:
        read("screening", cut=screen, port=44446)
        prefix = read("checkpoint", blocks=2)
        primary = traffic("primary", 44446, ends)
        active(primary, "A")
        active(primary, "B")
        quiet(primary, "C")
        read("link", link="C", up=True)
        if screen == "B":
            reserve()
        remaining = list(ends)
        if screen == "relay":
            free = withdrawal()
        else:
            read("link", link=screen, up=False)
            if screen == "A" and media[0] == "veth":
                read("removed", link="A", devices=["roof0", "west0"])
                remaining.remove("A")
        read("paused", authorized=screen == "B")
        quiet(traffic("paused", 44446, remaining), "C")
        if screen != "relay":
            free = withdrawal()
        if not 2 * 262144 < free <= min(8000000, primary["B", "host"]["tx_bytes"]):
            raise ValueError("invalid primary usage")
        if screen != "B":
            reserve()
        resume = read("resumed", audio=True, video=True, dispatch_recovered=True)
        fallback = traffic("fallback", 44446, remaining)
        active(fallback, "C")
        bill = read("bill", price=5 if budget else 0, held=0)
        if (bill["accepted"] > min(8000000, fallback["C", "host"]["tx_bytes"])
                or bill["nanocents"] != bill["price"] * bill["accepted"]
                or bill["nanocents"] + bill["available"] != budget
                or bill["accepted"] < resume["verified"] - 2 * 262144):
            raise ValueError("incorrect charge or byte evidence")
        active(traffic("replacement", 44446, remaining), "C")
        full = read("replacement", blocks=resume["blocks"], segments=4, same_output=True)
        if min(r[k] for r in (prefix, resume, full) for k in ("calls", "peak_kib")) <= 0:
            raise ValueError("missing guest resources")
        if (resume["blocks"] <= 2 or resume["verified"] != resume["blocks"] * 262144
                or not 0 < resume["resumed_segments"] < 4 or prefix["output"] <= 0
                or not 0 < resume["next_us"] <= resume["interrupted_us"]
                or min(r[k] for r in (prefix, full) for k in ("first_us", "service_us", "hop_us")) <= 0):
            raise ValueError("incomplete recovery evidence")

    if race:
        read("link", link="C", up=True)
        counters = traffic("race", 44447, ends)
        for path in ("C", "C2"):
            active(counters, path)
        read("race", additional_bytes=1000000000, buyers=2, pending=0,
             available=0, charged=20000000000)

    if capacity:
        for rate, priority, player in [(100, False, 1880000), (100, True, 12000000), (40, True, 7520000)]:
            state = read("shape", link="A", sender="relay")["state"]
            if f"rate {rate}Mbit" not in state:
                raise ValueError("missing downstream rate limit")
            r = read("capacity", rate=rate, priority=priority, seconds=2,
                     samples=10, misses=(10 if rate == 40 else 0), peak_queue=640000)
            if any(len(r[k]) != 5 for k in ("sent", "received", "oldest_ms")) or min(r["oldest_ms"]) <= 0:
                raise ValueError("missing workload measurements")
            for sent, received in zip(r["sent"], r["received"]):
                quota = rate * 47000
                if not 0.9 * quota < sent <= quota or not 0.9 * sent < received <= sent:
                    raise ValueError("allocation or delivery outside tolerance")
            if (not 0.9 * player < r["player"] <= player or r["verified"] * 4 != r["player"]
                    or r["verified"] > r["received"][0] or not 0 <= r["stalls"] <= 20
                    or (player < 12000000 and r["stalls"] == 0)):
                raise ValueError("invalid player measurements")
            counts = traffic("priority" if priority else "equal", 44448, ["A"])
            if (counts["A", "laptop"]["rx_bytes"] < sum(r["received"])
                    or counts["A", "relay"]["tx_bytes"] < sum(r["sent"]) * 0.9):
                raise ValueError("missing benchmark traffic")
        if "netem" in read("shape", link="A", sender="relay")["state"]:
            raise ValueError("rate limit remains active")

    if relay:
        stages()
        for key in ends:
            for role, dev in zip(ends[key], devices[key]):
                row = read("traffic", machine=role, device=dev, address=machines[role][dev])
                for counter in ("rx_bytes", "tx_bytes", "rx_packets", "tx_packets"):
                    value = row[counter]
                    if type(value) is not int or (value != 0 if key == "C" else value <= 0):
                        raise ValueError("wrong measured path on " + key)
        counts = read("transit")
        for key in ("bootstrap", "outbound", "return"):
            if type(counts[key]) is not int or counts[key] <= 0:
                raise ValueError("missing transit measurement")
        if counts["outbound"] + counts["return"] > 8 * 1024 * 1024:
            raise ValueError("over relay allocation")
        result_note()
    if next(records, None) is not None:
        raise ValueError("unexpected trailing event")
    return count, delivered


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--relay", action="store_true", help="check a signed read with C down")
    mode.add_argument("--note", action="store_true", help="check enrollment, read and withdrawal")
    mode.add_argument("--quic", action="store_true", help="check the direct TN workload")
    mode.add_argument("--screen-a", action="store_const", dest="screen", const="A")
    mode.add_argument("--screen-b", action="store_const", dest="screen", const="B")
    mode.add_argument("--screen-exit", action="store_const", dest="screen", const="relay")
    mode.add_argument("--race", action="store_true")
    mode.add_argument("--capacity", action="store_true")
    mode.add_argument("--compare", metavar="DIRECTORY", type=Path,
                      help="compare FIFO and three direct note reports and their exit statuses")
    parser.add_argument("medium", nargs="?")
    args = parser.parse_args()
    if bool(args.compare) == bool(args.medium):
        parser.error("choose a medium or --compare DIRECTORY")
    try:
        if args.compare:
            build, elapsed = compare(args.compare)
            print(f"Verified FIFO, veth, TUN and TAP on acceptance build {build}")
            for path, ms in elapsed.items():
                print(f"{path:>4}  {ms / 1000:.3f} s")
            sys.exit(0)
        count, delivered = verify(sys.stdin, args.medium, args.quic, args.note, args.relay,
                                  args.screen, args.race, args.capacity)
    except (OSError, TypeError, KeyError, ValueError) as error:
        sys.exit(f"invalid probe transcript: {error}")
    print(f"{args.medium}: {delivered} delivered, {count - delivered} blocked as expected")
    if args.quic:
        print("Recorded one calculator execution and answer 42 on link C")
    if args.note or args.relay:
        print("Recorded a signed Friday read, refusals and recovery of the enrollment receipt")
