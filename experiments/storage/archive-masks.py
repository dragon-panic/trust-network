"""Deterministic signed-frame replay. No sockets, elapsed-time model or timed sleeps."""
from collections import defaultdict
from functools import lru_cache
import json
from pathlib import Path
import sys
from uuid import UUID

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "interop"))
from archive_trackers import scoped
from wire import compact, digest, identity, sign

N = 4096
ALL = set(range(N))
ROOT = digest(b"index"+bytes([0]))
HASHES = [digest(i.to_bytes(4, "big")) for i in range(N)]
PRIMARY = [17] * 16
CIRCUIT = digest(b"circuit")[:16]
SUPPLIERS = [{"id": digest(bytes([n]))[:16], "seed": [n]*32} for n in range(1, 66)]
SUPPLIERS.sort(key=lambda s: s["id"])
FORMATS = ["supplier", "single32", "double32", "single64", "double64", "group32", "group64", "hash"]


def frame(pattern, body, reply=False):
    # Four-byte length, 24-byte nonce, 16-byte authentication tag.
    return 44 + len(compact(dict(circuit=CIRCUIT, sequence=1, pattern=pattern, reply=reply, body=body)))


def exchange(pattern, request, reply):
    return frame(pattern, request) + frame(pattern, {"Ok": reply}, True)


def bits(positions, width):
    return list(sum(1 << i for i in set(positions)).to_bytes(width//8, "little"))


@lru_cache(None)
def description(fmt, first):
    width = int(fmt[-2:]) if fmt.startswith("group") else 64
    hashes = HASHES[first:first+width]
    if fmt.startswith("group"):
        key = digest(b"archive/group/1"+bytes([width, len(hashes)])+b"".join(map(bytes, hashes)))
        req = {"Describe": dict(id=key, width=width, hashes=hashes)}
    elif fmt in ("hash", "supplier"):
        return 0
    else:
        segment = dict(root=ROOT, layout=layout(fmt), first=first, hashes=hashes)
        key = digest(compact(["archive/segment/1", segment]))
        req = {"DescribeResourceV1": segment}
    return exchange("Command", req, {"Described": key})


def layout(fmt):
    return dict(blocks=N, width=int(fmt[-2:]), double=fmt.startswith("double"))


def coverage(fmt, held, i, offer):
    if fmt == "supplier":
        return dict(offer=offer)
    width = int(fmt[-2:])
    if fmt.startswith("group"):
        return dict(mask=bits([p-i for p in range(i, i+width) if p in held], width), offer=offer)
    per = N//width
    counts = [0]*width
    for p in held:
        counts[p//per] += 1
    value = dict(layout=layout(fmt), presence=bits([i for i,n in enumerate(counts) if n],width))
    if fmt.startswith("double"):
        value["complete"] = bits([i for i,n in enumerate(counts) if n == per],width)
    return dict(value, offer=offer)


def span(fmt):
    return 1 if fmt == "hash" else int(fmt[-2:]) if fmt.startswith("group") else N


def make(fmt, held, supplier, first, index=False):
    offer = digest(bytes(supplier["id"]))
    if fmt == "hash":
        h = digest(b"index"+bytes([first])) if index else HASHES[first]
        key = digest(b"archive/availability/1"+bytes(h))
        value = dict(provider=supplier["id"], hash=h, offer=offer)
    elif fmt.startswith("group"):
        width = span(fmt)
        key = digest(b"archive/group/1"+bytes([width,width])+b"".join(map(bytes,HASHES[first:first+width])))
        value = coverage(fmt, held, first, offer)
    else:
        key = digest(b"archive/resource/1"+bytes(ROOT))
        value = coverage(fmt, held, first, offer)
    key = scoped(PRIMARY,key)
    body = dict(network=[19]*16,key=key,publisher=supplier["id"],id=key[:16],
                revision=1,issued=1800000000,expires=1800000060,value=list(compact(value)))
    return sign(supplier,"directory/record/1",body)


def publish(record):
    return exchange("Command", {"Local":{"Publish":record}},
                    {"Local":{"Applied":digest(compact(record))}})


def lookup(records):
    key = records[0]["body"]["key"]
    return exchange("Query", {"Local":{"Lookup":dict(key=key,after=None)}},
                    {"Local":{"Resolved":dict(key=key,records=records,next=None,complete=True)}})


@lru_cache(None)
def stock(p, seller, present):
    supplier = SUPPLIERS[seller]
    query = {"StockQuote": HASHES[p]}
    if not present:
        return frame("Query",query)+frame("Query",{"Err":"block unavailable"},True)
    terms = dict(offer=digest(bytes(supplier["id"])),price=0,
                 payout=identity(supplier),expires=1800000300)
    quote = sign(supplier,"archive/delivery-quote/2",
                 dict(block=dict(hash=HASHES[p],bytes=4096),supply="Stock",terms=terms))
    return exchange("Query",query,{"DeliveryQuote":quote})


def cold(fmt, holdings, positions, records, indices, pages, lease):
    # One cycle after simultaneous initial publication. Every supplier can
    # reach the same empty mirror. No transport or processing delay.
    seller = {tuple(s["id"]):i for i,s in enumerate(SUPPLIERS)}
    index = [min(scheduled(r,lease,True) for r in indices[i]) for i in range(pages)]
    arrivals = {}
    for p in positions:
        candidates = records[p//span(fmt)*span(fmt)]
        arrivals[p] = min(scheduled(r,lease,True) for r in candidates
                          if p in holdings[seller[tuple(r["issuer"]["id"])]])
    last = max(arrivals.values())
    # An optimistic bound if an operator copies one specific record early.
    rest = max([0]+[t for p,t in arrivals.items() if p != N-1])
    return dict(lease=lease, root=index[0], all_index=max(index), data=last,
                ready=max(last,max(index)), copy_root=max([last]+index[1:]),
                copy_tail=max(rest,max(index)),
                curve={t:sum(v<=t for v in arrivals.values()) for t in sorted(set(arrivals.values()))})


def replay(fmt, holdings, scenarios):
    width = span(fmt)
    records = defaultdict(list)
    indices = defaultdict(list)
    # Every supplier keeps the entire encrypted small-block index.
    for seller,held in enumerate(holdings):
        for first in sorted({p//width*width for p in held}):
            records[first].append(make(fmt, held, SUPPLIERS[seller], first))
        for i in range(33):
            indices[i].append(make("hash",held,SUPPLIERS[seller],i,True))
    ads = [r for group in (records,indices) for page in group.values() for r in page]
    publication = sum(map(publish,ads))
    hourly = sum(publish(r)*(3600//scheduled(r,60,True)) for r in ads)
    base = dict(format=fmt, sellers=len(holdings), records=len(ads), publication=publication,
                idle_hour=hourly)
    for name,positions,evict in scenarios:
        actual = [held - evict.get(i,set()) for i,held in enumerate(holdings)]
        contacted = set()
        inquiries = defaultdict(list)
        positives = 0
        coarse = stale = success = calls = inventory = 0
        absent = []
        for p in positions:
            choices = []
            for i,held in enumerate(holdings):
                if fmt == "hash":
                    some = p in held
                    complete = False
                elif fmt.startswith("group"):
                    some = p in held
                    start = p//width*width
                    complete = sum(k in held for k in range(start,start+width))
                else:
                    unit = N if fmt=="supplier" else N//int(fmt[-2:])
                    start = p//unit*unit
                    some = any(k in held for k in range(start,start+unit))
                    complete = fmt.startswith("double") and all(k in held for k in range(start,start+unit))
                if some:
                    choices.append((-int(complete),i))
            for _,i in sorted(choices):
                contacted.add(i)
                inquiries[i].append(p)
                available = p in actual[i]
                # The serving Archive checks on quotation and again on acceptance.
                attempts = 2 if any(p in actual[j] for _,j in choices) else 1
                calls += attempts
                inventory += attempts * stock(p,i,available)
                if available:
                    positives += 2 * stock(p,i,True)
                    success += 1
                    break
                if p in holdings[i]:
                    stale += 1
                else:
                    coarse += 1
            else:
                absent.append(p)
        touched = {p//width*width for p in positions}
        data_lookup = sum(lookup(records[k]) for k in touched if records[k])
        fragment = width if fmt.startswith("group") else 64
        last = min(N,(max(positions)//fragment+1)*fragment) if fmt not in ("hash","supplier") else max(positions)+1
        pages = (16+last*32+4017)//4018
        index_lookup = sum(lookup(indices[i]) for i in range(pages))
        descriptions = sum(description(fmt,i) for i in {p//fragment*fragment for p in positions})
        recovery = [] if absent else [cold(fmt,holdings,positions,records,indices,pages,s)
                                      for s in (12,60)]
        yield dict(base,workload=name,cold=recovery,requested=len(positions),delivered=success,missing=absent,
                   coarse=coarse,stale=stale,candidates=len(contacted),stock_queries=calls,stock_bytes=inventory,
                   direct=[bitmap_cost(inquiries,actual,w,positives) for w in (32,64)],
                   data_lookup=data_lookup,index_lookup=index_lookup,descriptions=descriptions,
                   index_pages=pages,mapping_bytes=N*32 if fmt not in ("supplier","hash") else 0)


def churn(fmt):
    # Recompute affected values at 64-position sweep boundaries.
    held = set()
    width = span(fmt)
    ads = {}
    updates = withdrawals = 0
    for add in [True,False]:
        for i in range(0,N,64):
            batch = set(range(i,i+64))
            if add:
                held.update(batch)
            else:
                held.difference_update(batch)
            for k in {p//width*width for p in batch}:
                if not any(p in held for p in range(k,k+width)):
                    del ads[k]
                    withdrawals += 1
                else:
                    value = True if fmt=="hash" else coverage(fmt,held,k,[])
                    if ads.get(k)!=value:
                        updates += 1
                        ads[k] = value
    assert not ads
    return dict(format=fmt,updates=updates,withdrawals=withdrawals)


def bitmap_cost(history, actual, width, positives):
    # Hypothetical direct Archive exchange. Give it perfect foresight of
    # which hashes we would have asked this seller for. Positive positions
    # still require the two stock queries and a verified dispatch.
    frames = calls = 0
    for seller, positions in history.items():
        for offset in range(0, len(positions), width):
            batch = positions[offset:offset+width]
            mask = bits([i for i,p in enumerate(batch) if p in actual[seller]], width)
            frames += exchange("Query", {"HaveBatch": [HASHES[p] for p in batch]},
                               {"Present": mask})
            calls += 1
    return dict(width=width, calls=calls, bytes=frames, with_quotes=frames+positives)


def scheduled(record, lease, stagger):
    supplier = str(UUID(bytes=bytes(record["issuer"]["id"]))).encode("ascii")
    slot = record["body"]["key"][0] ^ digest(supplier)[0]
    return lease - lease//3 - (slot % (1+lease//8) if stagger else 0)


def renewal(fmt, ads, lease, stagger):
    # Advance the supplier's one-second scheduler without wall clock sleeps.
    # Keep the per-record byte cost at the measured initial revision size.
    # A full hour starts AFTER initial publication and includes t=3600.
    delays = [scheduled(r, lease, stagger) for r in ads]
    sizes = [publish(r) for r in ads]
    counts = [3600//t for t in delays]
    first = min(delays)
    # Alternative on detecting failure: publish up to 16 records per tick,
    # in scoped-key order, even if those leases aren't due.
    last_batch = first + (len(ads)-1)//16
    timeline = [sum(t <= s for t in delays) for s in range(lease+1)]
    return dict(format=fmt,lease=lease,stagger=stagger,records=len(ads),
                renewals=sum(counts),bytes_per_hour=sum(c*b for c,b in zip(counts,sizes)),
                first_s=first,last_s=max(delays),batch_last_s=last_batch,
                first_wave_peak=max(delays.count(t) for t in set(delays)),
                cumulative=timeline)


def idle():
    for count in [1, 10, 64]:
        same = [make("hash", ALL, seller, 0, True) for seller in SUPPLIERS[:count]]
        for stagger in [True,False]:
            yield renewal("hot", same, 60, stagger)
    for fmt in ["one", "single32", "double32", "single64", "double64", "group32", "group64", "hash"]:
        seller = SUPPLIERS[0]
        ads = [make("hash",ALL,seller,0,True)]
        if fmt != "one":
            # The 4,096-position stream has 33 index records.
            ads += [make("hash",ALL,seller,i,True) for i in range(1,33)]
            ads += [make(fmt,ALL,seller,i) for i in range(0,N,span(fmt))]
        for lease in [12,30,60]:
            for stagger in [True,False]:
                yield renewal(fmt,ads,lease,stagger)


def main():
    samples = []
    for fmt in FORMATS:
        samples.extend(replay(fmt,[set(range(0,N,64)),ALL],[
            ("seek",list(range(1,5)),{}),("opening",list(range(256)),{}),
            ("scattered",[(i*157+1)%N for i in range(64)],{}),
            ("evicted",[1,64,65],{1:{1,64}})]))
        samples.extend(replay(fmt,[set(range(0,N,128)),set(range(64,N,128))],[
            ("alternating",list(range(64,N,128)),{})]))
        samples.extend(replay(fmt,[ALL],[("full",list(range(N)),{})]))
        samples.extend(replay(fmt,[set(range(128)) for _ in range(8)]+[{N-1}],
                              [("rare",[1,127,N-1],{})]))
    assert all(r["missing"] == ([1] if r["workload"]=="evicted" else []) for r in samples)
    print(json.dumps(dict(samples=samples,churn=list(map(churn,FORMATS)),idle=list(idle())),indent=2))


if __name__ == "__main__":
    main()
