"""Simulated parts desk. One process per call, one durable SQLite transaction."""
import json
from pathlib import Path
import sqlite3
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "interop"))
from wire import compact, digest, identity, octets, require, sign, verify

UNIT = 49
OPENING = 100
PART = 7


def instruction(envelope, payer, provider):
    body = envelope["body"]
    verify(envelope, "ids/record/2", payer, body)
    require(body["schema"] == "trial/parts-operation/1" and body["revision"] == 1, "wrong application")
    data = octets(body["content"]["Value"])
    require(body["inline"] == {"length": len(data), "sha256": digest(data)}, "invalid payload")
    r = json.loads(data)
    require(set(r) == {"operation", "session", "persona", "provider", "action", "price",
                       "part", "through", "ceiling", "hold"}, "unexpected field")
    octets(r["session"], 16)
    octets(r["operation"], 16)
    require(r["persona"] == payer and r["provider"] == provider, "wrong parties")
    require(body["item"] == {"collection": {"subject": payer["id"], "collection": digest(b"orders")[:16]},
                              "key": digest(compact(r["operation"]))}, "wrong order scope")
    require(all(type(r[k]) is int and r[k] >= 0 for k in ("part", "price", "through", "ceiling")),
            "invalid numeric terms")
    require((r["action"] in ("Buy", "Cancel")) == (r["hold"] is not None), "wrong hold")
    return r


def apply(db, now, envelope, payer, wallet):
    r = instruction(envelope, payer, identity(wallet))
    op, ref = bytes(r["operation"]), bytes(digest(compact(envelope)))
    row = db.execute("SELECT request, receipt FROM journal WHERE id=?", (op,)).fetchone()
    if row:
        require(row[0] == ref, "conflicting operation")
        return json.loads(row[1])
    charge = {"Stock": 1, "Reserve": 2, "Buy": UNIT, "Cancel": 0}[r["action"]]
    total, sold = db.execute("SELECT COALESCE(SUM(charge),0),TOTAL(result='Purchased') FROM journal").fetchone()
    blocked = db.execute("SELECT COUNT(*) FROM holds WHERE deadline>? AND open", (now,)).fetchone()[0]
    remaining = 12 - int(sold) - blocked
    status = "Rejected"
    available = unit = until = None
    if now > r["through"]:
        status = "Expired"
    elif (r["part"] == PART and charge == r["price"] and charge <= r["ceiling"]
          and total + charge <= OPENING):
        if r["action"] == "Stock":
            status, available, unit = "Stock", remaining, UNIT
        elif r["action"] == "Reserve" and remaining:
            status, until = "Reserved", now + 5
            db.execute("INSERT INTO holds VALUES(?,?,1)", (op, until))
        elif r["action"] in ("Cancel", "Buy"):
            hold = octets(r["hold"], 16)
            row = db.execute("SELECT deadline,open FROM holds WHERE id=?", (hold,)).fetchone()
            if row and row[1]:
                if now >= row[0]:
                    status = "Expired"
                else:
                    status = "Cancelled" if r["action"] == "Cancel" else "Purchased"
                    db.execute("UPDATE holds SET open=0 WHERE id=?", (hold,))
    if status in ("Rejected", "Expired"):
        charge = 0
    receipt = sign(wallet, "trial/parts-receipt/1",
                   {"request": list(ref), "result": status, "charged": charge,
                    "available": available, "unit": unit, "until": until})
    db.execute("INSERT INTO journal VALUES(?,?,?,?,?)", (op, ref, status, charge, compact(receipt)))
    return receipt


def main():
    mode, now = sys.argv[1], int(sys.argv[2])
    data = sys.stdin.buffer.read(65537)
    require(len(data) <= 65536, "oversize request")
    request = json.loads(data)
    wallet = json.loads(Path("seller").read_bytes())
    payer = json.loads(Path("buyer").read_bytes())
    db = sqlite3.connect("sales.db")
    with db:
        db.execute("BEGIN IMMEDIATE")
        db.execute("""CREATE TABLE IF NOT EXISTS journal(id BLOB PRIMARY KEY, request BLOB UNIQUE,
                       result TEXT, charge INTEGER, receipt BLOB)""")
        db.execute("CREATE TABLE IF NOT EXISTS holds(id BLOB PRIMARY KEY, deadline INTEGER, open INTEGER)")
        if mode == "submit":
            out = apply(db, now, request, payer, wallet)
        elif mode == "status":
            row = db.execute("SELECT receipt FROM journal WHERE request=?",
                             (octets(request, 32),)).fetchone()
            out = json.loads(row[0]) if row else None
        elif mode == "summary":
            out = db.execute("SELECT result,charge FROM journal ORDER BY rowid").fetchall()
        elif mode == "quotes":
            # Independent remote-estimation comparison. Each row discloses
            # the chosen part and quantity before returning a signed total.
            out = [sign(wallet, "trial/quote/1", {"part": part, "quantity": quantity,
                    "total": (40 + part % 20) * quantity}) for part, quantity in request]
        else:
            raise ValueError("unsupported service operation")
    sys.stdout.buffer.write(compact(out))


if __name__ == "__main__":
    main()
