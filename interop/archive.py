"""An independently operated archive. Control of the private host directory is its operator capability."""
import argparse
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
CREATE TABLE events(seq INTEGER PRIMARY KEY, kind TEXT NOT NULL, body TEXT NOT NULL);
CREATE TABLE inventories(root BLOB PRIMARY KEY, receipt TEXT NOT NULL);
CREATE TABLE members(root BLOB, address BLOB, PRIMARY KEY(root,address));
CREATE TABLE grants(root BLOB, reader BLOB, purpose TEXT, ref BLOB, terms TEXT NOT NULL,
                   active INTEGER NOT NULL, spent INTEGER NOT NULL,
                   PRIMARY KEY(root,reader,purpose,ref));
"""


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


def grant_fields(g):
    ref = g.get("reference")
    require(g["purpose"] in ("Retrieval", "Audit"), "unknown purpose")
    return {"reference": None if ref is None else list(octets(ref, 16)),
            "root": list(octets(g["root"], 32)), "reader": list(octets(g["reader"], 16)),
            "purpose": g["purpose"], "through": number(g["through"]), "byte_limit": number(g["byte_limit"])}


def grant_key(g):
    return bytes(g["root"]), bytes(g["reader"]), g["purpose"], bytes(g["reference"] or [])


def project(db, kind, body):
    if kind == "Retained":
        root = bytes(body["body"]["root"])
        db.execute("INSERT INTO inventories VALUES (?,?)", (root, compact(body)))
        db.executemany("INSERT INTO members VALUES (?,?)", ((root, bytes(a)) for a in body["body"]["blocks"]))
    elif kind == "Authorized":
        key = grant_key(body)
        db.execute("UPDATE grants SET active=0 WHERE root=? AND reader=? AND purpose=?", key[:3])
        db.execute("INSERT INTO grants VALUES (?,?,?,?,?,1,0)", (*key, compact(body)))
    elif kind == "Revoked":
        db.execute("UPDATE grants SET active=0 WHERE root=? AND reader=? AND purpose=? AND ref=?", grant_key(body))
    elif kind == "Dispatched":
        db.execute("UPDATE grants SET spent=spent+? WHERE root=? AND reader=? AND purpose=? AND ref=?",
                   (body["bytes"], *grant_key(body)))
    else:
        raise ValueError("unknown archive event")


def record(db, kind, body):
    db.execute("INSERT INTO events(kind,body) VALUES (?,?)", (kind, compact(body)))
    project(db, kind, body)


def retain(db, wallet, package, source, through, capacity):
    claim = package["inventory"]
    b = claim["body"]
    old = {"owner": list(octets(b["owner"], 16)), "root": list(octets(b["root"], 32)),
           "blocks": [list(octets(a, 32)) for a in b["blocks"]], "bytes": number(b["bytes"]),
           "through": number(b["through"])}
    verify(claim, "cas/retention/1", source, old)
    require(0 < len(package["blocks"]) <= 257, "invalid inventory size")
    blocks = {}
    for raw in package["blocks"]:
        data = octets(raw)
        require(40 <= len(data) <= 65576, "invalid encrypted block")
        address = bytes(digest(data))
        require(address not in blocks, "duplicate block")
        blocks[address] = data
    size = sum(map(len, blocks.values()))
    require(sorted(map(list, blocks)) == old["blocks"] and size == old["bytes"]
            and bytes(old["root"]) in blocks, "inventory mismatch")
    require(number(through) >= int(time.time()), "expired retention")
    receipt = sign(wallet, "cas/retention/1", dict(old, through=through))
    with write(db):
        prior = db.execute("SELECT receipt FROM inventories WHERE root=?", (bytes(old["root"]),)).fetchone()
        if prior:
            require(json.loads(prior[0]) == receipt, "retention terms conflict")
            return receipt
        occupied = sum(json.loads(row[0])["body"]["bytes"] for row in db.execute("SELECT receipt FROM inventories")
                       if json.loads(row[0])["body"]["through"] >= int(time.time()))
        require(occupied + size <= capacity, "insufficient retention capacity")
        db.executemany("INSERT OR IGNORE INTO blobs VALUES (?,?)", blocks.items())
        record(db, "Retained", receipt)
    return receipt


def decide(db, actor, request, wallet):
    require(isinstance(request, dict) and len(request) == 1, "expected one operation")
    op, payload = next(iter(request.items()))
    root = octets(payload["root"], 32)
    with write(db):
        row = db.execute("SELECT receipt FROM inventories WHERE root=?", (root,)).fetchone()
        require(row is not None, "unknown inventory")
        inv = json.loads(row[0])["body"]
        if op in ("GrantDelivery", "RevokeDelivery"):
            require(bytes(inv["owner"]) == actor, "inventory owner required")
            grant = grant_fields(payload)
            key = grant_key(grant)
            row = db.execute("SELECT terms,active FROM grants WHERE root=? AND reader=? AND purpose=? AND ref=?", key).fetchone()
            if op == "GrantDelivery":
                require(grant["through"] <= inv["through"], "grant exceeds retention")
                if row:
                    require(row[1] and json.loads(row[0]) == grant, "grant retired or conflicting")
                else:
                    record(db, "Authorized", grant)
            else:
                require(row is not None and json.loads(row[0]) == grant, "unknown grant")
                if row[1]:
                    record(db, "Revoked", grant)
                return sign(wallet, "authorization/revoked/1", {
                    "profile": "content-archive/1", "grant": digest(compact(grant))})
            return None
        require(op in ("ReadBlock", "ReadBlockMeasured", "AuditBlock"), "unknown archive operation")
        address = octets(payload["address"], 32)
        purpose = "Audit" if op == "AuditBlock" else "Retrieval"
        row = db.execute("SELECT terms,spent FROM grants WHERE root=? AND reader=? AND purpose=? AND active=1",
                         (root, actor, purpose)).fetchone()
        require(row is not None, "no delivery grant")
        grant, spent = json.loads(row[0]), row[1]
        require(int(time.time()) <= grant["through"], "delivery grant expired")
        row = db.execute("SELECT data FROM members JOIN blobs USING(address) WHERE root=? AND address=?",
                         (root, address)).fetchone()
        require(row is not None, "address outside grant")
        block = row[0]
        require(bytes(digest(block)) == address, "stored block digest mismatch")
        require(len(block) <= grant["byte_limit"] - spent, "delivery byte limit exceeded")
        record(db, "Dispatched", dict(grant, address=list(address), bytes=len(block)))
    if op == "ReadBlockMeasured":
        return {"block": list(block), "events_read": 0, "events_written": 1}
    return list(block)


def serve(db, config):
    inp, out = sys.stdin.buffer, sys.stdout.buffer
    try:
        hello = json.loads(packet(inp))
        actor = octets(hello["issuer"]["id"], 16)
        peer = db.execute("SELECT key FROM peers WHERE id=?", (actor,)).fetchone()
        require(peer is not None, "unrecognized peer")
        welcome, circuit, key = accept(hello, config["network"], config["wallet"],
                                       {"id": list(actor), "key": list(peer[0])})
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
            require(frame["pattern"] == "Command", "archive requires Command")
            reply = {"Ok": decide(db, actor, frame["body"], config["wallet"])}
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
    imp = sub.add_parser("retain")
    imp.add_argument("package")
    imp.add_argument("source_pin")
    imp.add_argument("through", type=int)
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
        elif args.op == "retain":
            print(json.dumps(retain(db, config["wallet"], load(args.package), credential(load(args.source_pin)),
                                    args.through, config["capacity"])))
        elif args.op == "rebuild":
            with write(db):
                for table in ("members", "grants", "inventories"):
                    db.execute("DELETE FROM " + table)
                for kind, body in db.execute("SELECT kind,body FROM events ORDER BY seq"):
                    project(db, kind, json.loads(body))
        else:
            serve(db, config)


if __name__ == "__main__":
    main()
