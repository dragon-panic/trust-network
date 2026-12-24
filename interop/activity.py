"""One disposable, signed private activity batch, produced without the Rust SDK."""
import ctypes as c
import struct

from wire import N, P, compact, digest, identity, require, sign, sodium


def octets(start, count=16):
    return list(range(start, start + count))


owner = dict(id=octets(0), seed=octets(16, 32))
device = dict(id=octets(48), seed=octets(64, 32))
ids = dict(id=octets(96), seed=octets(112, 32))
network = identity(dict(id=octets(160), seed=octets(208, 32)))
collection = dict(subject=owner["id"], collection=octets(144))
route = dict(network=network["id"], collection=collection, provider=identity(ids), assignment=1)
scope = digest(compact(["ids/collection/1", owner["id"], collection["collection"]]))
grant = sign(owner, "authorization/grant/2", dict(
    issuance=octets(176), network=network, subject={"Identity": device["id"]}, service=ids["id"],
    profile="ids-contributions/1", scope={"Reference": ["IdsCollection", scope]},
    rights={"Direct": [{"Command": "Append"}]}, through=100))
terms = dict(stream=octets(192), bytes=32768, per_minute=1)
approval = sign(owner, "ids-contributions/change/1", dict(
    route=route, id=octets(208), action={"Grant": dict(grant=grant, terms=terms)}))


def event(sequence, detail, attempt=None):
    return dict(schema="participant/activity/1", source="Desktop", session=octets(224),
                sequence=sequence, time=42, action=1, parent=sequence - 1 or None,
                attempt=attempt, network=route["network"], subject=owner["id"], peer=None,
                guest="Notes", release=None, recipient={"Ids": octets(240)} if attempt else "Local",
                operation="Submit" if attempt else "Save", scope="Session", detail=detail)


snapshot = dict(started=40, gaps=0, truncated=0, events=[
    event(1, "Action"),
    event(2, "Attempted", 2),
    event(3, {"Accepted": dict(revision=1, digest=digest(b"verified envelope"))}, 2),
])
value = compact(snapshot)
inner = b"ids-contributions/observation/1"
position = dict(route=route, grant=digest(compact(grant)), stream=terms["stream"], sequence=1)
proof = sign(device, inner.decode(), dict(**position, schema="tn/activity/1", members=[digest(value)]))
message = bytes([len(inner)]) + inner + compact(proof) + b"\n" + value
address = digest(compact(["ids-contributions/item/1", route["network"], collection,
                          terms["stream"], 1, 0]))
item = dict(collection=collection, key=address)
schema = "tn/private/1"
aad = compact([schema, item, 0, 1])
# Fixed keys and nonce are only for reproducing these example bytes.
key, nonce = bytes(octets(144, 32)), bytes(octets(32, 24))
encrypt = sodium.crypto_aead_xchacha20poly1305_ietf_encrypt
encrypt.argtypes = [P, P, P, N, P, N, P, P, P]
encrypt.restype = c.c_int
out = c.create_string_buffer(len(message) + 16)
require(encrypt(out, None, message, len(message), aad, len(aad), None, nonce, key) == 0,
        "encryption failed")
envelope = struct.pack(">I", 1) + nonce + out.raw
record = sign(owner, "ids/record/2", dict(
    item=item, schema=schema, revision=1, content={"Value": list(envelope)},
    inline=dict(length=len(envelope), sha256=digest(envelope))))
batch = sign(owner, "ids-contributions/batch/1", dict(**position, records=[record]))
receipt = sign(ids, "ids-contributions/receipt/1", dict(batch=digest(compact(batch))))
print(compact(dict(network=network, owner=identity(owner), producer=identity(device), key=list(key), route=route,
                   approval=approval, batch=batch, receipt=receipt, snapshot=snapshot)).decode())
