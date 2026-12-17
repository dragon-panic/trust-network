"""Independent traversal and four-party signatures for bounded graph orders."""
from pathlib import Path
from struct import pack
from uuid import UUID

from merkle import decode, vectors
from wire import compact, digest, identity, require, sign


def inventory(root, selection, fetch):
    objects = {}
    nodes = leaves = volume = 0
    start, end = 0, None
    if isinstance(selection, dict) and "Range" in selection:
        start = selection["Range"]["first"]
        count = selection["Range"]["count"]
        require(0 <= start and 1 <= count <= 64, "bad range")
        end = start + count

    def get(h):
        nonlocal volume
        data = fetch(h)
        require(bytes(digest(data)) == h, "incorrect object")
        if h not in objects:
            objects[h] = len(data)
            volume += len(data)
            require(volume <= 32 * 1024**2, "byte limit")
        return data

    def visit(h, first, parent=None, expected=None):
        nonlocal nodes, leaves, end
        nodes += 1
        require(nodes <= 256, "node limit")
        size, rank, span, edges = decode(get(h))
        if parent is not None:
            require(expected == span and size == parent[0], "wrong child")
            require(rank < parent[1] if parent[1] >= 4 else rank+1 == parent[1], "wrong rank")
        else:
            end = span if end is None else end
            require(end <= span and end-start <= 8192, "position limit")
        if parent is None or parent[1] >= 4:
            require(rank >= 4 or not rank or span > 64**rank, "bad root")
        for n, child in edges:
            if first < end and first+n > start:
                if rank:
                    visit(child, first, (size, rank), n)
                else:
                    if child not in objects:
                        leaves += 1
                        get(child)
                    require(objects[child] == size, "wrong data size")
            first += n

    visit(bytes(root), 0)
    data = b"archive/inventory/graph/1" + b"".join(
        h + pack(">I", length) for h, length in sorted(objects.items()))
    return {"commitment": digest(data), "positions": end-start, "nodes": len(objects)-leaves,
            "leaves": leaves, "bytes": volume}


def cases():
    fixture = vectors()
    root = fixture["cases"][-1]["record"]["body"]["content"]["MerkleV1"]["root"]
    buyer, seller, clearer, bank = [{"id": [n]*16, "seed": [n]*32} for n in range(1, 5)]
    for i, selection in enumerate(({"Seed": {"through": 30000}}, "Whole",
                                   {"Range": {"first": 4095, "count": 2}})):
        operation = [10+i]*16
        request = {"operation": operation, "buyer": identity(buyer), "root": root,
                   "selection": selection, "ceiling": 10, "deadline": 900}
        info = inventory(root, selection, lambda h: bytes.fromhex(fixture["objects"][h.hex()]))
        price = 5 if i == 0 else info["leaves"]
        quote = sign(seller, "archive/graph-quote/1", {
            "request": request, "inventory": info, "price": price})
        order = sign(buyer, "archive/graph-order/1", quote)
        reference = digest(b"archive/graph-order/1" + str(UUID(bytes=bytes(operation))).encode())
        key = {"production": buyer["id"], "reference": reference[:16]}
        funds = sign(bank, "payment/reservation/1", {
            "order": key, "offer": digest(compact(order)), "payer": identity(buyer),
            "payee": identity(seller), "clearer": identity(clearer), "arbiter": identity(clearer),
            "custodian": identity(bank), "unit": "CooperativeCredit", "limit": price, "through": 1200})
        receipt = sign(seller, "archive/graph-accepted/1", {
            "reservation": digest(compact(funds)), "accepted": 810})
        ack = sign(buyer, "archive/graph-verified/1", digest(compact(receipt)))
        instruction = sign(clearer, "clearing/post-instruction/1", {
            "order": key, "reservation": digest(compact(funds)), "payee": seller["id"],
            "unit": "CooperativeCredit", "amount": price})
        posting = sign(bank, "payment/posting/1", {
            "instruction": digest(compact(instruction)), "order": key, "payee": seller["id"],
            "unit": "CooperativeCredit", "paid": price, "released": 0})
        yield [{"custodian": identity(bank), "clearer": identity(clearer)},
               {"funded": {"approval": order, "funds": funds}, "receipt": receipt, "ack": ack},
               {"instruction": instruction, "posting": posting}]


if __name__ == "__main__":
    Path(__file__).with_suffix(".json").write_bytes(compact(list(cases())) + b"\n")
