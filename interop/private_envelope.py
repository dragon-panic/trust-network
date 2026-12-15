"""One deterministic, disposable XChaCha20-Poly1305 value for independent readers."""
import ctypes as c
import json
import struct
from wire import digest, N, P, compact, require, sign, sodium

encrypt = sodium.crypto_aead_xchacha20poly1305_ietf_encrypt
encrypt.argtypes = [P, P, P, N, P, N, P, P, P]
encrypt.restype = c.c_int

wallet = dict(id=list(range(16)), seed=list(range(32, 64)))
collection = dict(subject=wallet["id"], collection=list(range(16, 32)))
item = dict(collection=collection, key=list(range(64, 96)))
key = bytes(range(96, 128))
nonce = bytes(range(24))
schema = "tn/private/1"
inner = b"personal/note/1"
value = b"apricot"
message = bytes([len(inner)]) + inner + value
version = 7
expected = 2
aad = compact([schema, item, expected, version])
out = c.create_string_buffer(len(message) + 16)
require(encrypt(out, None, message, len(message), aad, len(aad), None, nonce, key) == 0,
        "encryption failed")
envelope = struct.pack(">I", version) + nonce + out.raw
body = dict(item=item, schema=schema, revision=expected + 1, content={"Value": list(envelope)})
body["inline"] = dict(length=len(envelope), sha256=digest(envelope))
record = sign(wallet, "ids/record/2", body)
print(json.dumps(dict(key=list(key), record=record), indent=2))
