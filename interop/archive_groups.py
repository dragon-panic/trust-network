"""Generate independent group address and partial coverage vectors."""
import hashlib
import json
from pathlib import Path


def vector(width, positions, held):
    hashes = [hashlib.sha256(bytes([i])).digest() for i in positions]
    raw = b"archive/group/1" + bytes([width, len(hashes)]) + b"".join(hashes)
    mask = sum(1 << i for i, value in enumerate(positions) if value in held)
    return {"width": width, "positions": positions, "held": held,
            "key": hashlib.sha256(raw).hexdigest(),
            "mask": list(mask.to_bytes(width // 8, "little"))}


if __name__ == "__main__":
    cases = [vector(32, list(range(32)), [0, 7, 8, 31]),
             vector(64, list(range(64)), [0, 1, 32, 63]),
             vector(32, [1, 2, 1], [1]), vector(64, [1, 2, 1], [1])]
    Path(__file__).with_suffix(".json").write_text(json.dumps(cases, indent=2) + "\n")
