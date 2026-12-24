"""Archive profile 3 framing and libsodium operations, using only the Python stdlib."""
import ctypes as c
from ctypes.util import find_library
import hashlib
import json
import os
import struct
import uuid

sodium = c.CDLL(find_library("sodium") or "libsodium.so")
if sodium.sodium_init() < 0:
    raise RuntimeError("libsodium initialization failed")
P, N = c.c_void_p, c.c_ulonglong
for name, args in {
    "crypto_sign_seed_keypair": [P, P, P],
    "crypto_sign_detached": [P, P, P, N, P],
    "crypto_sign_verify_detached": [P, P, N, P],
    "crypto_box_seal": [P, P, N, P],
    "crypto_box_keypair": [P, P],
    "crypto_box_seal_open": [P, P, N, P, P],
    "crypto_secretbox_easy": [P, P, N, P, P],
    "crypto_secretbox_open_easy": [P, P, N, P, P],
}.items():
    fn = getattr(sodium, name)
    fn.argtypes = args
    fn.restype = c.c_int

PROFILE = "trust-internet/circuit-json-secretbox/1"
MAX_PACKET = 1024 * 1024


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def octets(value, size=None):
    require(isinstance(value, list) and (size is None or len(value) == size),
            "invalid byte array size")
    require(all(type(n) is int and 0 <= n <= 255 for n in value), "invalid octet")
    return bytes(value)


def compact(value):
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False).encode()


def digest(data):
    return list(hashlib.sha256(data).digest())


def guid():
    return list(uuid.uuid4().bytes)


def credential(value):
    return {"id": list(octets(value["id"], 16)), "key": list(octets(value["key"], 32))}


def keys(seed):
    pub, secret = c.create_string_buffer(32), c.create_string_buffer(64)
    require(sodium.crypto_sign_seed_keypair(pub, secret, seed) == 0, "key generation failed")
    return pub.raw, secret.raw


def identity(wallet):
    pub, _ = keys(octets(wallet["seed"], 32))
    return credential({"id": wallet["id"], "key": list(pub)})


def sign(wallet, schema, body):
    issuer = identity(wallet)
    _, secret = keys(octets(wallet["seed"], 32))
    msg = compact(["trust-internet-lab/1", schema, issuer, body])
    sig = c.create_string_buffer(64)
    require(sodium.crypto_sign_detached(sig, None, msg, len(msg), secret) == 0, "sign failed")
    return {"issuer": issuer, "body": body, "signature": list(sig.raw)}


def verify(claim, schema, pinned, body):
    issuer = credential(pinned)
    require(credential(claim["issuer"]) == issuer, "unrecognized signer")
    msg = compact(["trust-internet-lab/1", schema, issuer, body])
    sig = octets(claim["signature"], 64)
    require(sodium.crypto_sign_verify_detached(sig, msg, len(msg), bytes(issuer["key"])) == 0,
            "invalid signature")
    return {"issuer": issuer, "body": body, "signature": list(sig)}


def read_exact(stream, count):
    buf = bytearray()
    while len(buf) < count:
        part = stream.read(count - len(buf))
        if not part:
            raise EOFError("truncated frame")
        buf.extend(part)
    return bytes(buf)


def packet(stream):
    first = stream.read(1)
    if not first:
        return None
    n, = struct.unpack(">I", first + read_exact(stream, 3))
    require(0 < n <= MAX_PACKET, "invalid packet length")
    return read_exact(stream, n)


def send(stream, data):
    require(0 < len(data) <= MAX_PACKET, "frame exceeds limit")
    stream.write(struct.pack(">I", len(data)) + data)
    stream.flush()


def encrypt(key, frame):
    msg = compact(frame)
    nonce = os.urandom(24)
    buf = c.create_string_buffer(len(msg) + 16)
    require(sodium.crypto_secretbox_easy(buf, msg, len(msg), nonce, key) == 0, "seal failed")
    return nonce + buf.raw


def decrypt(key, data):
    require(data is not None and len(data) >= 40, "truncated ciphertext")
    buf = c.create_string_buffer(len(data) - 40)
    require(sodium.crypto_secretbox_open_easy(buf, data[24:], len(data)-24, data[:24], key) == 0,
            "invalid ciphertext")
    return json.loads(buf.raw)


def accept(claim, network, wallet, pinned, service_profile):
    supplied = claim["body"]
    body = {"profile": PROFILE, "service_profile": service_profile, "network": credential(network), "service": identity(wallet),
            "recipient": list(octets(supplied["recipient"], 32))}
    require(body == supplied, "unrecognized circuit parameters")
    signed = verify(claim, "ncs/connect/2", pinned, body)
    key, circuit = os.urandom(32), guid()
    buf = c.create_string_buffer(80)
    require(sodium.crypto_box_seal(buf, key, 32, bytes(body["recipient"])) == 0, "sealed key failed")
    welcome = sign(wallet, "ncs/established/1",
                   {"request": digest(compact(signed)), "circuit": circuit, "sealed_key": list(buf.raw)})
    return welcome, circuit, key
