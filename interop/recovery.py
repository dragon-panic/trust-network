"""Independent possession/1 recovery network using SQLite and local named pipes."""
import argparse
import contextlib
import fcntl
import json
import os
from pathlib import Path
import select
import sqlite3
import stat
import threading
import time
import uuid

from wire import (accept, compact, credential, decrypt, digest, encrypt, guid, identity,
                  octets, packet, read_exact, require, send, sign, verify)

BASE = "possession/1"
LIMIT = 240 * 1024
QUERIES = {"GetStatus", "DescribeRecovery", "RetrieveSnapshot"}
REFUSED = "Refused"


def load_wallet(path):
    if not path.exists():
        with path.open("xb") as output:
            output.write(compact(dict(id=guid(), seed=list(os.urandom(32)))))
            output.flush()
            os.fsync(output.fileno())
    return json.loads(path.read_bytes())


def initialize(path):
    with contextlib.closing(sqlite3.connect(path)) as db:
        db.executescript("""
        CREATE TABLE IF NOT EXISTS contracts(id BLOB PRIMARY KEY, owner BLOB, terms BLOB,
                                            revoked BLOB, closed INTEGER);
        CREATE TABLE IF NOT EXISTS attempts(id BLOB, attempt BLOB, challenge BLOB, proof BLOB,
                                           approved INTEGER, PRIMARY KEY(id,attempt));
        CREATE TABLE IF NOT EXISTS versions(id BLOB, version INTEGER, receipt BLOB, data BLOB,
                                            PRIMARY KEY(id,version));
        CREATE TABLE IF NOT EXISTS commands(id BLOB, nonce BLOB, reference BLOB, response BLOB,
                                            PRIMARY KEY(id,nonce));
        """)


def valid_enrollment(terms, actor, policy):
    if list(terms) != ["terms", "writer", "authorities"] or compact(terms["terms"]) != compact(policy):
        return False
    if not 1 <= len(terms["authorities"]) <= 8:
        return False
    creds = [credential(c) for c in [actor, terms["writer"], *terms["authorities"]]]
    return all(len({bytes(c[field]) for c in creds}) == len(creds) for field in ("id", "key"))


def evaluate(db, wallet, offer, contract, actor, name, body):
    now = int(time.time())
    contract_row = db.execute("SELECT owner,terms,revoked,closed FROM contracts WHERE id=?",
                              (contract,)).fetchone()
    if name == "EnrollRecovery":
        if contract_row or not valid_enrollment(body, actor, offer):
            return REFUSED
        db.execute("INSERT INTO contracts VALUES(?,?,?,?,0)",
                   (contract, compact(actor), compact(body), b"[]"))
        return {"Enrolled": body}
    if not contract_row or contract_row[3]:
        return REFUSED
    owner, terms, revoked = map(json.loads, contract_row[:3])
    policy = terms["terms"]
    latest = db.execute("SELECT receipt FROM versions WHERE id=? ORDER BY version DESC LIMIT 1",
                        (contract,)).fetchone()
    head = json.loads(latest[0]) if latest else None

    def active(who):
        return who in terms["authorities"] and who not in revoked

    def attempts():
        for encoded, proof, approved in db.execute(
                "SELECT challenge,proof,approved FROM attempts WHERE id=? ORDER BY attempt", (contract,)):
            c = json.loads(encoded)["body"]
            if c["through"] >= now and active(c["authority"]):
                yield c, proof, approved

    def fetch(version):
        row = db.execute("SELECT receipt,data FROM versions WHERE id=? AND version=?",
                         (contract, version)).fetchone()
        if row:
            receipt = json.loads(row[0])
            claim = receipt["body"]
            if (claim["retain_through"] >= now and len(row[1]) == claim["length"]
                    and digest(row[1]) == claim["digest"]):
                return {"receipt": receipt, "data": list(row[1])}

    if name == "StoreSnapshot" and actor == terms["writer"]:
        parent = head["body"]["digest"] if head else None
        v = head["body"]["version"] + 1 if head else 1
        used, = db.execute("SELECT coalesce(sum(length(data)),0) FROM versions WHERE id=?",
                           (contract,)).fetchone()
        data = octets(body["data"])
        if (body["predecessor"] != parent or body["version"] != v or
                not 0 < len(data) <= policy["limit"] or len(data) != body["length"]
                or digest(data) != body["digest"] or used + len(data) > policy["capacity"]):
            return REFUSED
        receipt = sign(wallet, "recovery/receipt/1",
                       dict(agreement=list(contract), version=v, predecessor=parent, digest=digest(data),
                            length=len(data), retain_through=now+policy["retention"]))
        db.execute("INSERT INTO versions VALUES(?,?,?,?)", (contract, v, compact(receipt), data))
        return {"Stored": receipt}
    if name == "GetStatus" and (actor in (owner, terms["writer"]) or active(actor)):
        available = bool(head and fetch(head["body"]["version"]))
        pending = [c["attempt"] for c, _, approved in attempts()
                   if not approved and (actor == owner or actor == c["authority"])]
        return {"Current": dict(latest=head, available=available, pending=pending,
                                revoked=revoked if actor == owner else [])}
    if name == "BeginRecovery" and active(actor):
        v, recipient = body["version"], credential(body["recipient"])
        snapshot = fetch(v)
        if (not snapshot or any(recipient[k] == actor[k] for k in ("id", "key"))
                or len(list(attempts())) >= 32):
            return REFUSED
        attempt = guid()
        deadline = min(now+policy["seconds"], snapshot["receipt"]["body"]["retain_through"])
        challenge = sign(wallet, "recovery/challenge/1",
                         dict(agreement=list(contract), attempt=attempt, authority=actor, method=BASE,
                              version=v, recipient=recipient, through=deadline))
        db.execute("INSERT INTO attempts VALUES(?,?,?,?,0)", (contract, bytes(attempt),
                                                            compact(challenge), bytes(digest(compact(challenge)))))
        return {"ChallengeIssued": challenge}
    if name == "SubmitEvidence":
        for c, proof, _ in attempts():
            if actor == c["authority"] and proof == octets(body["challenge"], 32):
                db.execute("UPDATE attempts SET approved=1 WHERE id=? AND proof=?", (contract, proof))
                return {"Approved": dict(attempt=c["attempt"], through=c["through"])}
    if name == "RetrieveSnapshot":
        for c, _, approved in attempts():
            if approved and c["attempt"] == body["attempt"] and c["recipient"] == actor:
                data = fetch(c["version"])
                if data:
                    return {"Snapshot": data}
    if name == "RevokeRecovery" and actor == owner and active(body["authority"]):
        revoked.append(body["authority"])
        db.execute("UPDATE contracts SET revoked=? WHERE id=?", (compact(revoked), contract))
        return {"Revoked": body}
    if name == "TerminateAgreement" and actor == owner:
        db.execute("UPDATE contracts SET closed=1 WHERE id=?", (contract,))
        return {"Terminated": {"retain_through": head["body"]["retain_through"] if head else 0}}
    return REFUSED


def decide(db, wallet, policy, actor, pattern, request):
    q = request["body"]
    require(list(q) == ["id", "provider", "agreement", "action"], "request fields")
    signed = verify(request, "recovery/request/1", actor, q)
    require(q["provider"] == identity(wallet), "wrong provider")
    nonce = octets(q["id"], 16)
    op = q["action"]
    if isinstance(op, str):
        name, args = op, None
    else:
        (name, args), = op.items()
    query = name in QUERIES
    require(pattern == ("Query" if query else "Command"), "wrong pattern")
    reference = digest(compact(signed))

    def reply(outcome):
        return sign(wallet, "recovery/reply/1", dict(request=reference,
                                                     agreement=q["agreement"], outcome=outcome))
    if name == "DescribeRecovery":
        require(q["agreement"] is None, "service scope")
        return reply({"Offer": policy})
    contract = octets(q["agreement"], 16)
    with db:
        db.execute("BEGIN" if query else "BEGIN IMMEDIATE")
        if not query:
            old = db.execute("SELECT reference,response FROM commands WHERE id=? AND nonce=?",
                             (contract, nonce)).fetchone()
            if old:
                return json.loads(old[1]) if old[0] == bytes(reference) else reply(REFUSED)
        response = reply(evaluate(db, wallet, policy, contract, actor, name, args))
        if not query:
            db.execute("INSERT INTO commands VALUES(?,?,?,?)",
                       (contract, nonce, bytes(reference), compact(response)))
        return response


def session(reader, writer, path, network, wallet, policy):
    with reader, writer, contextlib.closing(sqlite3.connect(path)) as db:
        try:
            if not select.select([reader], [], [], 90)[0]:
                return
            hello = json.loads(packet(reader))
            actor = credential(hello["issuer"])
            welcome, circuit, key = accept(hello, network, wallet, actor, "recovery/1")
            send(writer, compact({"Ok": welcome}))
            seq = 0
            while (data := packet(reader)) is not None:
                frame = decrypt(key, data)
                seq += 1
                require(frame["sequence"] == seq and frame["circuit"] == circuit
                        and frame["reply"] is False, "unexpected frame")
                result = decide(db, wallet, policy, actor, frame["pattern"], frame["body"])
                send(writer, encrypt(key, dict(frame, reply=True, body={"Ok": result})))
        except (ValueError, EOFError, OSError, TypeError, KeyError, sqlite3.Error, OverflowError):
            return


def fifo(path, flags):
    fd = os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK)
    if not stat.S_ISFIFO(os.fstat(fd).st_mode):
        os.close(fd)
        raise ValueError("expected FIFO")
    os.set_blocking(fd, True)
    return fd


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("home", type=Path)
    parser.add_argument("command", choices=["serve"])
    parser.add_argument("--seconds", type=int, default=300)
    parser.add_argument("--capacity", type=int, default=64*1024*1024)
    args = parser.parse_args()
    require(1 <= args.seconds <= 900 and args.capacity > 0, "invalid terms")
    os.umask(0o077)
    policy = dict(method=BASE, seconds=args.seconds, retention=31536000,
                  limit=min(LIMIT, args.capacity), capacity=args.capacity, fee=0)
    home = args.home.resolve()
    home.mkdir(parents=True, exist_ok=True)
    require(home.stat().st_mode & 0o077 == 0, "expected private home")
    ipc = home / "ipc"
    ipc.mkdir(exist_ok=True)
    if not (ipc / "listen").exists():
        os.mkfifo(ipc / "listen")
    with os.fdopen(fifo(ipc / "listen", os.O_RDWR), "rb", buffering=0) as queue:
        fcntl.flock(queue, fcntl.LOCK_EX | fcntl.LOCK_NB)
        network, wallet = load_wallet(home / "network"), load_wallet(home / "service")
        path = home / "provider.db"
        initialize(path)
        endpoint = dict(service=identity(wallet), connection=dict(method="local-fifo/1", endpoint=str(ipc)))
        print(compact(sign(network, "recovery/endpoint/1", endpoint)).decode(), flush=True)
        while True:
            try:
                name = str(uuid.UUID(read_exact(queue, 36).decode("ascii")))
                reader = os.fdopen(fifo(ipc / (name+".in"), os.O_RDONLY), "rb", buffering=0)
                writer = os.fdopen(fifo(ipc / (name+".out"), os.O_WRONLY), "wb", buffering=0)
                writer.write(b"\x01")
                threading.Thread(target=session, daemon=True, args=(
                    reader, writer, path, identity(network), wallet, policy)).start()
            except (ValueError, OSError):
                continue


if __name__ == "__main__":
    main()
