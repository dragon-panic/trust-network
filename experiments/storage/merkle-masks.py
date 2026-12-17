"""Deterministic signed-frame and renewal replay. No socket timing."""
from importlib import import_module
from itertools import groupby
import json

base = import_module("archive-masks")
from merkle import manifest, stock
from wire import compact, digest, sign

N, ALL = base.N, base.ALL
nodes = {}
root = manifest(nodes, list(map(bytes, base.HASHES)))
objects = {bytes.fromhex(h): bytes.fromhex(b) for h, b in nodes.items()}
key = base.scoped(base.PRIMARY, digest(b"archive/merkle/1" + bytes(root)))


def mask(held, offer, child=None, missing=False):
    if child is None:
        groups = [range(i, i+64) for i in range(0, N, 64)]
    else:
        groups = [[p] for p in range(64*child, 64*(child+1))]
    presence = base.bits([i for i, g in enumerate(groups) if any(p in held for p in g)], 64)
    complete = base.bits([i for i, g in enumerate(groups) if all(p in held for p in g)], 64)
    return dict(all_nodes=not missing, presence=presence, complete=complete, offer=offer)


def listing(seller, held, missing=False):
    wallet = base.SUPPLIERS[seller]
    offer = digest(bytes(wallet["id"]))
    value = {"MerkleV1": mask(held, offer, missing=missing)}
    return sign(wallet, "directory/record/1", dict(
        network=[19]*16, key=key, publisher=wallet["id"], id=key[:16],
        revision=1, issued=1800000000, expires=1800000060, value=list(compact(value))))


def advertisements(fmt, holdings):
    if fmt == "recursive":
        return [[listing(i, h) for i, h in enumerate(holdings)]]
    width = base.span(fmt)
    return [[base.make(fmt, h, base.SUPPLIERS[i], first)
             for i, h in enumerate(holdings) if not h.isdisjoint(range(first, first+width))]
            for first in range(0, N, width)]


def replay(fmt, name, holdings, positions, loss):
    # Isolate the marginal data discovery cost. All layouts start with
    # authenticated membership and one verified path for each request.
    records = advertisements(fmt, holdings)
    ads = [ad for group in records for ad in group]
    width = N if fmt == "recursive" else base.span(fmt)
    touched = {p//width for p in positions}
    lookup = sum(base.lookup(records[k]) for k in touched if records[k])
    seen = set()
    coarse = stale = calls = delivered = direct = filtered = 0
    actual = [h-loss.get(i, set()) for i, h in enumerate(holdings)]
    for p in positions:
        choices = []
        for i, held in enumerate(holdings):
            step = 1 if fmt == "group64" else 64 if fmt == "recursive" else N//int(fmt[-2:])
            group = range(p//step*step, (p//step+1)*step)
            if not held.isdisjoint(group):
                full = fmt != "single64" and all(k in held for k in group)
                choices.append((not full, i))
        for partial, i in sorted(choices):
            if partial and fmt == "recursive":
                page = p//64
                if (page, i) not in seen:
                    seen.add((page, i))
                    offer = digest(bytes(base.SUPPLIERS[i]["id"]))
                    query = dict(root=root, path=[page])
                    child = manifest({}, list(map(bytes, base.HASHES[page*64:page*64+64])))
                    reply = dict(path=query, node=child, mask=mask(actual[i], offer, page))
                    direct += base.exchange("Query", {"CoverageV1": query}, {"CoverageV1": reply})
                    calls += 1
                if p not in actual[i]:
                    filtered += 1
                    continue
            available = p in actual[i]
            attempts = 2 if available else 1
            calls += attempts
            direct += attempts * base.stock(p, i, available)
            if available:
                delivered += 1
                break
            if p in holdings[i]:
                stale += 1
            else:
                coarse += 1
    assert delivered == sum(any(p in h for h in actual) for p in positions)
    return dict(fmt=fmt, trace=name, suppliers=len(holdings), ads=len(ads),
                idle=base.renewal(fmt, ads, 60, True)["bytes_per_hour"],
                publish=sum(map(base.publish, ads)), tracker=len(touched), lookup=lookup,
                direct=calls, direct_bytes=direct, filtered=filtered, false=coarse, stale=stale,
                success=delivered, failed=len(positions)-delivered,
                bytes_per_success=round((lookup+direct)/delivered, 2) if delivered else None,
                signatures=len(ads)+2*delivered)


def sweep(fmt):
    # Each supplier has the whole manifest throughout the sweep. Drop the
    # root after the last leaf to withdraw a manifest-only advertisement.
    previous = {}
    signed = withdrawals = 0
    for index in range(65):
        held = set(range(index*64, N))
        if fmt == "recursive":
            values = {0: mask(held, [])}
        else:
            span = base.span(fmt)
            values = {k: base.coverage(fmt, held, k, [])
                      for k in range(0, N, span) if not held.isdisjoint(range(k, k+span))}
        signed += sum(previous.get(k) != v for k, v in values.items())
        withdrawals += len(previous.keys()-values.keys())
        previous = values
    return dict(fmt=fmt, publications=signed, withdrawals=withdrawals+len(previous))


def recovery(layout, sellers, lease, tiers, gap):
    # A page after the root is missing at seller zero. Other suppliers can
    # fill the hole. With a single supplier no amount of waiting repairs it.
    arrivals = [[] for _ in range(N)]
    offers = []
    pages = [[] for _ in range(33)]
    data_at = []
    ads = []
    for i in range(sellers):
        broken = gap and i == 0
        if layout == "tree":
            record = listing(i, ALL-set(range(64)) if broken else ALL, broken)
            ads.append(record)
            t = base.scheduled(record, lease, True)
            offers.append(t)
            for p in range(64 if broken else 0, N):
                arrivals[p].append(t)
        else:
            seller = base.SUPPLIERS[i]
            records = [base.make("hash", ALL, seller, k, True) for k in range(33)]
            data = base.make("double64", ALL, seller, 0)
            ads.append(data)
            for k, record in enumerate(records):
                if not broken or k != 1:
                    ads.append(record)
                    pages[k].append(base.scheduled(record, lease, True))
            offers.append(base.scheduled(records[0], lease, True))
            data_at.append(base.scheduled(data, lease, True))
    if layout == "chain":
        for p in range(N):
            last = (16+32*(p+1)-1)//4018
            required = pages[:last+1] + [data_at]
            if all(required):
                arrivals[p].append(max(min(group) for group in required))
    ready = [min(a) if a else None for a in arrivals]
    # Assume a first refusal at each bad tier per publisher and one reader,
    # then open breakers. Count one successful lookup per distinct key.
    return dict(layout=layout, sellers=sellers, lease=lease, overloaded=tiers, missing=gap,
                first_offer=min(offers), first_path=min(t for t in ready if t),
                all_verified_ready=max(ready) if all(ready) else None,
                failed=ready.count(None), positions=[[v, len(list(g))] for v, g in groupby(ready)],
                refusals=tiers*(sellers+1), accepted_publications=len(ads),
                lookups=1 if layout == "tree" else (2 if gap and sellers == 1 else 34),
                idle_hour=base.renewal(layout, ads, lease, True)["bytes_per_hour"])


def main():
    traces = [
        ("dense", [ALL], list(range(N)), {}),
        ("sparse", [set(range(i, N, 64)) for i in range(8)], list(range(64)), {}),
        ("rare", [set(range(128)) for _ in range(8)]+[{N-1}], [1, 127, N-1], {}),
        ("evicted", [set(range(0, N, 64)), ALL], [1, 64, 65], {1: {1, 64}}),
    ]
    # Check a real child reply against the independent wire implementation.
    sizes = {h: len(b) for h, b in objects.items()}
    query = dict(root=root, path=[63])
    checked = stock("CoverageV1", query, [8]*32, sizes, objects.__getitem__)
    assert checked["CoverageV1"]["mask"] == mask(set(), [8]*32, 63)
    formats = ["group64", "single64", "double32", "double64", "recursive"]
    rows = [replay(fmt, *trace) for fmt in formats for trace in traces]
    gaps = [recovery(layout, n, lease, tiers, gap)
            for layout in ["tree", "chain"] for n in [1, 4, 10]
            for lease in [12, 60] for tiers in [1, 2] for gap in [False, True]]
    assert all(sum(pair[1] for pair in r["positions"]) == N for r in gaps)
    print(json.dumps(dict(samples=rows, churn=list(map(sweep, formats)), recovery=gaps), indent=2))


if __name__ == "__main__":
    main()
