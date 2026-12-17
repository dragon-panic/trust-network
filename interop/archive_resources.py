"""Signed whole-stream vectors. Group ranges independently by their boundaries."""
from pathlib import Path
from archive_trackers import scoped
from wire import compact, digest, sign


def vector(blocks, width, double):
    seller = {"id": [18]*16, "seed": [18]*32}
    root = digest(b"ciphertext root")
    key = scoped([17]*16, digest(b"archive/resource/1" + bytes(root)))
    ranges = min(width, blocks)
    held = [i for i in range(blocks) if i % 5 != 2 or i < 128]
    def boundary(i):
        return (i * blocks + ranges - 1) // ranges
    def mask(predicate):
        bits = 0
        for i in range(ranges):
            if predicate(p in held for p in range(boundary(i), boundary(i+1))):
                bits |= 1 << i
        return list(bits.to_bytes(width // 8, "little"))
    value = {"layout": {"blocks": blocks, "width": width, "double": double},
             "presence": mask(any)}
    if double:
        value["complete"] = mask(all)
    value["offer"] = digest(b"offer")
    return sign(seller, "directory/record/1", {
        "network": [19]*16, "key": key, "publisher": seller["id"], "id": key[:16],
        "revision": 7, "issued": 10, "expires": 70, "value": list(compact(value))})


if __name__ == "__main__":
    cases = [vector(n, w, d) for n, w, d in
             [(3, 32, True), (131, 64, False), (133, 32, False), (4097, 64, True)]]
    Path(__file__).with_suffix(".json").write_bytes(compact(cases) + b"\n")
