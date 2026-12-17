"""An independently operated archive. Control of the private host directory is its operator capability."""
import argparse
import merkle
from contextlib import contextmanager
import json
import os
from pathlib import Path
import sqlite3
import sys
import time

from wire import (accept, compact, credential, decrypt, digest, encrypt, guid, identity,
                  octets, packet, require, send, sign, verify)

SCHEMA = """
CREATE TABLE peers(id BLOB PRIMARY KEY, key BLOB NOT NULL);
CREATE TABLE blobs(address BLOB PRIMARY KEY, data BLOB NOT NULL);
CREATE TABLE parts(customer BLOB, agreement BLOB, address BLOB, offset INTEGER, data BLOB,
                   PRIMARY KEY(customer,agreement,address,offset));
CREATE TABLE events(seq INTEGER PRIMARY KEY, kind TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE contracts(customer BLOB, agreement BLOB, quote TEXT, until_time INTEGER, receipt TEXT,
                       PRIMARY KEY(customer,agreement));
CREATE TABLE deliveries(buyer BLOB, order_id BLOB, dispatch TEXT, PRIMARY KEY(buyer,order_id));
"""
PART = 131072
PROFILE = "content-archive/3"


def load(path):
    return json.loads(Path(path).read_bytes())


def number(n):
    require(type(n) is int and 0 <= n < 2**64, "invalid unsigned integer")
    return n


@contextmanager
def write(db):
    db.execute("BEGIN IMMEDIATE")
    try:
        yield
        db.commit()
    except BaseException:
        db.rollback()
        raise


def inventory(r):
    blocks = []
    require(0 < len(r["blocks"]) <= 512, "invalid inventory")
    for b in r["blocks"]:
        address = list(octets(b["hash"], 32))
        require(not blocks or address > blocks[-1]["hash"], "unsorted or duplicate block")
        require(0 < number(b["bytes"]) <= 2*PART, "invalid block size")
        blocks.append({"hash": address, "bytes": b["bytes"]})
    return {"agreement": list(octets(r["agreement"],16)), "customer": list(octets(r["customer"],16)),
            "blocks": blocks, "through": number(r["through"])}


def size(r):
    return sum(b["bytes"] for b in r["blocks"])


def project(db, kind, body):
    if kind == "Accepted":
        q = body["quote"]
        r = q["body"]["retention"]
        db.execute("INSERT OR REPLACE INTO contracts VALUES (?,?,?,?,NULL)",
                   (bytes(r["customer"]), bytes(r["agreement"]), compact(q), body["until"]))
    elif kind == "Retained":
        r = body["body"]["inventory"]
        db.execute("UPDATE contracts SET receipt=? WHERE customer=? AND agreement=?",
                   (compact(body), bytes(r["customer"]), bytes(r["agreement"])))
    elif kind == "Dispatched":
        d = body["body"]
        db.execute("INSERT INTO deliveries VALUES (?,?,?)",
                   (bytes(d["buyer"]), bytes(d["order"]), compact(body)))
    else:
        raise ValueError("unknown archive event")


def record(db, kind, body):
    db.execute("INSERT INTO events(kind,body) VALUES (?,?)", (kind, compact(body)))
    project(db, kind, body)


def terms(config, expiry):
    payee = identity(config["wallet"])
    offer = digest(compact(["archive/local/1",payee,config["capacity"]]))
    return {"offer":offer, "payout":payee, "price":0, "expires":expiry}


def holdings(db, now, staging=False):
    held = {}
    for customer, agreement, quote, until, receipt in db.execute("SELECT * FROM contracts"):
        r = json.loads(quote)["body"]["retention"]
        if receipt and r["through"] > now or staging and not receipt and until > now:
            for block in r["blocks"]:
                held[bytes(block["hash"])] = block["bytes"]
        elif staging:
            db.execute("DELETE FROM parts WHERE customer=? AND agreement=?", (customer,agreement))
    return held


def read(db, address, length):
    row = db.execute("SELECT data FROM blobs WHERE address=?", (address,)).fetchone()
    require(row and len(row[0]) == length and bytes(digest(row[0])) == address, "missing or corrupt block")
    return row[0]


def decide(db, actor, request, config, pattern):
    require(isinstance(request,dict) and len(request)==1, "expected one operation")
    op, p = next(iter(request.items()))
    query = op in ("GraphQuoteV1","StorageQuote","Status","Have","StockQuote","DeliveryQuote","ManifestV1","CoverageV1","RangeV1")
    require(pattern == ("Query" if query else "Command"), "wrong interaction pattern")
    now = int(time.time())
    wallet = config["wallet"]
    if op in ("FundedFetch","Settle","GraphQuoteV1","GraphAcceptV1","GraphPartV1","GraphSettleV1"):
        raise ValueError("paid delivery disabled")
    if op in ("TrackV1", "TrackRootV1"):
        raise ValueError("tracker disclosure disabled")
    if op in ("Describe", "DescribeResourceV1"):
        raise ValueError("group descriptions disabled")
    if op in ("CoverageV1", "RangeV1"):
        sizes = holdings(db, now)
        return merkle.stock(op, p, terms(config, now+300)["offer"], sizes,
                            lambda h: read(db, h, sizes[h]))
    if op in ("Have", "StockQuote", "DeliveryQuote", "ManifestV1", "Fetch"):
        h = octets(p if query else p["quote"]["body"]["block"]["hash"], 32)
        n = holdings(db, now).get(h)
        if not n and op == "Have":
            return "Absent"
        require(n, "block unavailable")
        data = read(db, h, n)
        b = {"hash":list(h), "bytes":n}
        if op == "Have":
            return {"Present":b}
        if op == "ManifestV1":
            merkle.decode(data)
        if op in ("StockQuote", "DeliveryQuote", "ManifestV1"):
            return {"DeliveryQuote":sign(wallet,"archive/delivery-quote/2",
                    {"block":b,"supply":"Stock","terms":terms(config,now+300)})}
        expiry = number(p["quote"]["body"]["terms"]["expires"])
        require(expiry > now, "expired delivery quote")
        q = verify(p["quote"], "archive/delivery-quote/2", identity(wallet),
                   {"block":b, "supply":"Stock", "terms":terms(config,expiry)})
        require(q == p["quote"], "changed stock quote")
        order = octets(p["order"],16)
        offset = number(p["offset"])
        require(offset < n and offset % PART == 0, "invalid offset")
        prior = db.execute("SELECT dispatch FROM deliveries WHERE buyer=? AND order_id=?", (actor,order)).fetchone()
        if prior:
            dispatch = json.loads(prior[0])
            require(dispatch["body"]["quote"] == digest(compact(q)), "order conflict")
        else:
            require(offset==0, "start at first part")
            dispatch = sign(wallet,"archive/dispatched/1",{"buyer":list(actor),"order":list(order),
                "quote":digest(compact(q)),"block":b,"served":now})
            record(db,"Dispatched",dispatch)
        return {"Part":{"dispatch":dispatch,"offset":offset,"bytes":list(data[offset:offset+PART])}}
    if op in ("StorageQuote","Accept"):
        r = inventory(p if query else p["body"]["retention"])
        require(bytes(r["customer"]) == actor and r["through"] > now and size(r)<=config["capacity"],
                "invalid storage request")
        if query:
            return {op:sign(wallet,"archive/storage-quote/1",{"retention":r,"terms":terms(config,now+300)})}
        key = (actor, bytes(r["agreement"]))
    elif op in ("Put","Status","Finish"):
        key = (actor, octets(p["agreement"] if op=="Put" else p,16))
    else:
        raise ValueError("unknown operation")
    old = db.execute("SELECT quote,until_time,receipt FROM contracts WHERE customer=? AND agreement=?",key).fetchone()
    if op=="Accept":
        expiry = number(p["body"]["terms"]["expires"])
        q = verify(p,"archive/storage-quote/1",identity(wallet),{"retention":r,"terms":terms(config,expiry)})
        if old:
            require(json.loads(old[0])["body"]["retention"] == r, "agreement conflict")
            if old[2]:
                return {"Inventory":json.loads(old[2])}
        if old and old[1] > now:
            require(json.loads(old[0]) == q, "quote conflict")
        else:
            require(expiry > now, "expired offer")
            held = holdings(db,now,True)
            for (address,) in db.execute("SELECT address FROM blobs").fetchall():
                if address not in held:
                    db.execute("DELETE FROM blobs WHERE address=?",(address,))
            for b in r["blocks"]:
                require(held.setdefault(bytes(b["hash"]),b["bytes"])==b["bytes"], "size conflict")
            require(sum(held.values())<=config["capacity"], "insufficient capacity")
            record(db,"Accepted",{"quote":q,"until":min(now+3600,r["through"])})
        missing = [b["hash"] for b in r["blocks"] if not db.execute(
            "SELECT 1 FROM blobs WHERE address=?", (bytes(b["hash"]),)).fetchone()]
        return {"Staging":{"missing":missing}}
    if op=="Status":
        if old and old[2]:
            return {"Inventory":json.loads(old[2])}
        return {"StorageQuote":json.loads(old[0])} if old and old[1]>now else "Absent"
    if op=="Finish" and old and old[2]:
        return {"Inventory":json.loads(old[2])}
    require(old and old[1]>now, "unknown or expired agreement")
    q = json.loads(old[0])
    r = q["body"]["retention"]
    if op=="Finish":
        for b in r["blocks"]:
            read(db,bytes(b["hash"]),b["bytes"])
        receipt = sign(wallet,"archive/inventory/1",{"quote":digest(compact(q)),"inventory":r,"bytes":size(r)})
        record(db,"Retained",receipt)
        db.execute("DELETE FROM parts WHERE customer=? AND agreement=?",key)
        return {"Inventory":receipt}
    h = octets(p["hash"],32)
    n = next((b["bytes"] for b in r["blocks"] if bytes(b["hash"])==h),None)
    offset = number(p["offset"])
    require(n and offset < n and offset % PART==0, "invalid upload")
    part = octets(p["bytes"],min(PART,n-offset))
    if db.execute("SELECT 1 FROM blobs WHERE address=?", (h,)).fetchone():
        require(read(db,h,n)[offset:offset+PART]==part,"conflicting part")
        return "Stored"
    require(not old[2], "committed block missing")
    db.execute("INSERT OR REPLACE INTO parts VALUES (?,?,?,?,?)", (*key,h,offset,part))
    data = b"".join(row[0] for row in db.execute(
        "SELECT data FROM parts WHERE customer=? AND agreement=? AND address=? ORDER BY offset",(*key,h)))
    if len(data)==n:
        require(bytes(digest(data))==h, "wrong block hash")
        db.execute("INSERT INTO blobs VALUES (?,?)",(h,data))
        db.execute("DELETE FROM parts WHERE customer=? AND agreement=? AND address=?",(*key,h))
    return "Stored"

def serve(db, config):
    inp, out = sys.stdin.buffer, sys.stdout.buffer
    try:
        hello = json.loads(packet(inp))
        actor = octets(hello["issuer"]["id"], 16)
        peer = db.execute("SELECT key FROM peers WHERE id=?", (actor,)).fetchone()
        require(peer is not None, "unrecognized peer")
        welcome, circuit, key = accept(hello, config["network"], config["wallet"],
                                       {"id": list(actor), "key": list(peer[0])}, PROFILE)
    except (ValueError, KeyError, TypeError) as error:
        send(out, compact({"Err": str(error)}))
        return
    send(out, compact({"Ok": welcome}))
    seq = 0
    while (raw := packet(inp)) is not None:
        frame = decrypt(key, raw)
        seq += 1
        require(frame["circuit"] == circuit and type(frame["sequence"]) is int and frame["sequence"] == seq
                and frame["reply"] is False, "unexpected circuit frame")
        require(db.execute("SELECT 1 FROM peers WHERE id=?", (actor,)).fetchone(), "route withdrawn")
        try:
            with write(db):
                reply = {"Ok": decide(db, actor, frame["body"], config, frame["pattern"])}
        except (ValueError, KeyError, TypeError) as error:
            reply = {"Err": str(error)}
        send(out, encrypt(key, dict(frame, reply=True, body=reply)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("host", type=Path)
    sub = parser.add_subparsers(dest="op", required=True)
    init = sub.add_parser("init")
    init.add_argument("attachment")
    init.add_argument("--capacity", type=int, default=128*1024*1024)
    pin = sub.add_parser("pin")
    pin.add_argument("credential")
    for name in ("serve", "rebuild"):
        sub.add_parser(name)
    args = parser.parse_args()
    os.umask(0o077)
    if args.op == "init":
        net = credential(load(args.attachment)["roles"]["network"])["id"]
        config = {"network": net, "wallet": {"id": guid(), "seed": list(os.urandom(32))},
                  "capacity": number(args.capacity)}
        args.host.mkdir(mode=0o700)
        with sqlite3.connect(args.host / "archive.db") as db:
            db.executescript(SCHEMA)
        (args.host / "host.json").write_bytes(compact(config))
        print(json.dumps(identity(config["wallet"])))
        return
    config = load(args.host / "host.json")
    with sqlite3.connect(args.host / "archive.db", isolation_level=None, timeout=30) as db:
        if args.op == "pin":
            peer = credential(load(args.credential))
            with write(db):
                db.execute("INSERT OR REPLACE INTO peers VALUES (?,?)", (bytes(peer["id"]), bytes(peer["key"])))
        elif args.op == "rebuild":
            with write(db):
                for table in ("contracts", "deliveries"):
                    db.execute("DELETE FROM " + table)
                for kind, body in db.execute("SELECT kind,body FROM events ORDER BY seq"):
                    project(db, kind, json.loads(body))
        else:
            serve(db, config)


if __name__ == "__main__":
    main()
