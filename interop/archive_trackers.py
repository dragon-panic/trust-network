"""Generate scoped supplier and service overload records independently."""
from pathlib import Path
from uuid import UUID
from wire import compact, digest, sign


def scoped(primary, key):
    guid = str(UUID(bytes=bytes(primary))).encode("ascii")
    return digest(b"tracker/key/1" + guid + bytes(key))


def vectors():
    host, seller = [{"id": [n]*16, "seed": [n]*32} for n in (17, 18)]
    network = [19]*16
    block = digest(b"ciphertext")
    key = scoped(host["id"], digest(b"archive/availability/1" + bytes(block)))
    value = {"provider": seller["id"], "hash": block, "offer": digest(b"offer")}
    listing = sign(seller, "directory/record/1", {
        "network": network, "key": key, "publisher": seller["id"], "id": key[:16],
        "revision": 7, "issued": 10, "expires": 70, "value": list(compact(value))})
    notice = sign(host, "tracker/busy/1", {
        "network": network, "key": key, "issued": 12, "retry": 22})
    return [listing, notice]


if __name__ == "__main__":
    Path(__file__).with_suffix(".json").write_bytes(compact(vectors()) + b"\n")
