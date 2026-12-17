"""Independent MerkleV1 encoding and signed fixture with repeated ciphertext."""
import ctypes as c
from hashlib import sha256
from pathlib import Path
from struct import pack

from wire import P, N, compact, digest, require, sign, sodium


def leaf(key, nonce, payload, size=4096):
    seal = sodium.crypto_aead_xchacha20poly1305_ietf_encrypt
    seal.argtypes = [P, P, P, N, P, N, P, P, P]
    plain = pack(">BI", 0, len(payload)) + payload
    require(len(plain) <= size - 40, "payload too long")
    plain = plain.ljust(size - 40, b"\0")
    out = c.create_string_buffer(size - 24)
    aad = b"kerux-cas-v1"
    require(seal(out, None, plain, len(plain), aad, len(aad), None, nonce, key) == 0,
            "cannot encrypt block")
    return nonce + out.raw


def manifest(objects, hashes, large=False):
    level = [(1, h) for h in hashes]
    height = 0
    while True:
        parents = []
        for i in range(0, max(1, len(level)), 64):
            part = level[i:i + 64]
            data = pack(">4sBBBB", b"TNM1", large, height, len(part), 0)
            data += b"".join(pack(">I32s", span, h) for span, h in part)
            address = sha256(data).digest()
            objects[address.hex()] = data.hex()
            parents.append((sum(span for span, _ in part), address))
        if len(parents) == 1:
            return list(parents[0][1])
        height += 1
        level = parents


def join(objects, parts, salt):
    """Parts are (root, private byte length) pairs."""
    nodes = [decode(bytes.fromhex(objects[bytes(h).hex()])) for h, _ in parts]
    require(2 <= len(parts) <= 64 and len(salt) == 32, "bad join")
    mode = nodes[0][0]
    rank = max(3, max(n[1] for n in nodes)) + 1
    require(rank <= 7 and all(n[0] == mode and n[2] for n in nodes)
            and sum(n[2] for n in nodes) <= 2**20, "bad children")
    lengths = [n for _, n in parts]
    require(all(node[2] <= size <= (mode-45)*node[2]
                for node, size in zip(nodes, lengths)), "bad length")
    commitment = sha256(b"archive/lengths/1" + salt + b"".join(pack(">Q", n) for n in lengths))
    data = pack(">4sBBBB", b"TNC1", mode == 262144, rank, len(parts), 0)
    data += b"".join(pack(">I32s", node[2], bytes(h)) for node, (h, _) in zip(nodes, parts))
    data += commitment.digest()
    h = sha256(data).digest()
    objects[h.hex()] = data.hex()
    return {"root": list(h), "salt": list(salt), "lengths": lengths}


def vectors():
    owner = {"id": [13]*16, "seed": list(range(32))}
    item = {"collection": {"subject": owner["id"], "collection": [9]*16},
            "key": digest(b"sample")}
    objects = {}
    # Each nonce is used for one encryption. Duplicate positions reuse the object.
    key = bytes(range(32))
    full = bytes(range(251))*16 + b"."*35
    short = b"!"
    hashes = []
    for i, payload in enumerate([full, short]):
        data = leaf(key, bytes([i])*24, payload)
        h = sha256(data).digest()
        objects[h.hex()] = data.hex()
        hashes.append(h)
    cases = []
    previous = None
    for count in (0, 1, 63, 64, 65, 4095, 4096, 4097):
        payload = full*(count-1) + short if count else b""
        addresses = [hashes[0]]*(count-1) + [hashes[1]] if count else []
        publication = {"payload": {"length": len(payload), "sha256": digest(payload)},
                       "root": manifest(objects, addresses), "previous": previous}
        record = sign(owner, "ids/record/2", {"item": item, "schema": "sample/data/1",
                      "revision": len(cases)+1, "content": {"MerkleV1": publication}})
        previous = digest(compact(record))
        cases.append({"record": record, "reference": previous})
    from archive_trackers import scoped
    seller = {"id": [18]*16, "seed": [18]*32}
    root = bytes(publication["root"])
    lookup = scoped([17]*16, digest(b"archive/merkle/1" + root))
    mask = {"all_nodes": True, "presence": [3]+[0]*7, "complete": [3]+[0]*7,
            "offer": digest(b"offer")}
    listing = sign(seller, "directory/record/1", {
        "network": [19]*16, "key": lookup, "publisher": seller["id"], "id": lookup[:16],
        "revision": 1, "issued": 10, "expires": 70, "value": list(compact({"MerkleV1": mask}))})
    a = cases[1]["record"]["body"]["content"]["MerkleV1"]["root"]
    b = cases[2]["record"]["body"]["content"]["MerkleV1"]["root"]
    offsets = join(objects, [(a, 1), (b, len(full)*62+1), (a, 1)], bytes(range(32)))
    material = {"root": offsets["root"], "boundaries": [offsets],
                "streams": [{"root": h, "key": list(key)} for h in (a, b)]}
    return {"objects": objects, "cases": cases, "listing": listing, "joined": material}


def decode(data):
    from struct import unpack, iter_unpack
    joined = data[:4] == b"TNC1"
    require(8 <= len(data) <= 2344 and (joined or data[:4] == b"TNM1"), "bad manifest")
    mode, height, count, reserved = unpack("BBBB", data[4:8])
    require(mode <= 1 and count <= 64 and not reserved and (not height or count)
            and (4 <= height <= 7 and count >= 2 if joined else height <= 3)
            and len(data) == 8 + count * 36 + 32 * joined, "invalid manifest fields")
    edges = list(iter_unpack(">I32s", data[8:8+36*count]))
    capacity = 2**20 if joined else 64**height
    require(all(0 < n <= capacity and (joined or n == capacity or i+1 == count)
                for i, (n, _) in enumerate(edges)), "invalid span")
    total = sum(n for n, _ in edges)
    require(total <= 2**20, "too many positions")
    return (4096, 262144)[mode], height, total, edges


def stock(op, query, offer, sizes, get):
    from wire import octets
    root = octets(query["root"], 32)
    if op == "RangeV1":
        first, count = query["first"], query["count"]
        require(set(query) == {"root", "first", "count"} and type(first) is int
                and type(count) is int and 1 <= count <= 64
                and 0 <= first <= 2**20-count, "bad range")
    else:
        path = octets(query["path"])
        require(set(query) == {"root", "path"} and len(path) <= 7
                and all(i < 64 for i in path), "bad path")
    nodes = positions = volume = 0
    checked = {}

    def node(h, parent=None, index=None):
        nonlocal nodes
        nodes += 1
        require(nodes <= 256 and sizes.get(h, 2345) <= 2344, "no manifest")
        data = get(h)
        require(sha256(data).digest() == h, "incorrect manifest")
        size, level, total, edges = decode(data)
        if parent:
            require((size, total) == (parent[0], parent[3][index][0])
                    and (level < parent[1] if parent[1] >= 4 else level+1 == parent[1]),
                    "wrong child")
        if not parent or parent[1] >= 4:
            require(level >= 4 or not level or total > 64**level, "nonminimal root")
        return size, level, total, edges

    def held(h, size):
        nonlocal volume, positions
        positions += 1
        if positions > 8192 or sizes.get(h) != size:
            return False
        if h not in checked:
            if volume + size > 32 * 1024**2:
                return False
            volume += size
            try:
                checked[h] = sha256(get(h)).digest() == h
            except ValueError:
                checked[h] = False
        return checked[h]

    def coverage(current):
        size, level, _, edges = current
        complete = presence = 0
        all_nodes = True
        for i, (_, h) in enumerate(edges):
            if level:
                try:
                    child = node(h, current, i)
                except ValueError:
                    all_nodes = False
                    continue
                known, some, full = coverage(child)
                all_nodes &= known
                full = full == (1 << len(child[3])) - 1
            else:
                some = full = held(h, size)
            presence |= bool(some) << i
            complete |= full << i
        return all_nodes, presence, complete

    def collect(current, start):
        for i, (span, h) in enumerate(current[3]):
            if start < first + count and start + span > first:
                if current[1]:
                    collect(node(h, current, i), start)
                else:
                    results.append(list(h) if held(h, current[0]) else None)
            start += span

    try:
        current = node(root)
        if op == "RangeV1":
            require(first + count <= current[2], "range outside manifest")
            results = []
            collect(current, 0)
            return {op: {"range": query, "offer": offer, "held": results}}
        address = root
        for i in path:
            require(current[1] and i < len(current[3]), "path outside manifest")
            address = current[3][i][1]
            current = node(address, current, i)
        known, some, full = coverage(current)
        mask = {"all_nodes": known, "presence": list(some.to_bytes(8, "little")),
                "complete": list(full.to_bytes(8, "little")), "offer": offer}
        return {op: {"path": query, "node": list(address), "mask": mask}}
    except ValueError:
        return "Absent"


if __name__ == "__main__":
    Path(__file__).with_suffix(".json").write_bytes(compact(vectors()) + b"\n")
