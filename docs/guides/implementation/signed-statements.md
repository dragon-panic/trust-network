# 3. Signed statements and verification

[Reference implementation](README.md) · [Protocol](../internals/signed-statements.md) · [Previous · Cryptography](cryptography.md) · [Next · Identity](identity.md)

Mira signs a record. Her storage provider signs a receipt. How can Jo tell that the receipt belongs to this record?

A **statement** is something a signer asserts. Mira’s statement contains the words she wrote. The provider’s statement says which record it accepted. Both travel in an **envelope** that carries the signer’s public credential, the statement itself (the body) and a signature.

## Two serializations

Turning a piece of structured information into a sequence of bytes is called **serialization**. Imagine Mira’s program writes the revision number first and the text second. Jo’s program puts the text first. They may show exactly the same note on screen, yet the signature check would fail if Jo used his own order. The two programs need a precise agreement about which bytes to sign.

Start at [`Statement`, `signing_bytes` and `Signed<T>`](../../../crates/trust-crypto/src/lib.rs). A Rust type implementing `Statement` supplies a fixed `SCHEMA` string. [`Record`](../../../crates/trust-protocol/src/resources.rs) uses `ids/record/2`. Its body can carry the application schema `personal/note/1`. The first describes the statement that Mira signs. The second describes the value a note reader should display.

These are the two layouts, with placeholders for the data.

```text
["trust-internet-lab/1","ids/record/2",issuer,body]    -> Ed25519 signature
{"issuer":issuer,"body":body,"signature":signature}   -> SHA-256 reference
```

1. `Wallet::sign` gets its public credential, serializes the first array as compact UTF-8 JSON, then signs those bytes. The fixed prefix and statement schema bind the signature to its use.
2. The wire envelope carries the issuer, body and signature. Jo’s decoder chooses the expected statement type from the operation. That type supplies the schema again during verification.
3. `Signed::verify(expected)` first compares the whole issuer credential with `expected`. It reconstructs the signing bytes and calls `verify_strict`. Passing the envelope’s own issuer as the expected signer would leave the choice of authority to the sender.
4. `Signed::reference` hashes the compact envelope, including the signature. The IDS puts two such references in [`Acceptance`](../../../crates/trust-protocol/src/resources.rs), one for the record and one for the directory resolution. It signs that body under `ids/accepted/1`. Jo can check the record’s digest against both the receipt and Mira’s exact link.

The [signed JSON convention](../../protocols/authorization.md#signed-claims) fixes field order and represents binary fields as arrays of unsigned bytes. Rust serializes the decoded typed fields in declaration order. An independent implementation must reproduce that order, even if its JSON library normally sorts keys. Hashing the indented bytes of a fixture file gives a different result.

## Sign once and ask three questions

Use the [Python implementation](../../../interop/wire.py) with a fresh test identity. The example signs a teaching statement in memory. Real services accept their own specified statement types.

```sh
PYTHONPATH=interop python3 -B - <<'PY'
import os
from wire import guid, identity, sign, verify, compact, digest

wallet = {"id": guid(), "seed": list(os.urandom(32))}
mira = identity(wallet)
other = identity({"id": mira["id"], "seed": list(os.urandom(32))})
schema = "example/directions/1"
body = {"gate": "north"}
claim = sign(wallet, schema, body)
verify(claim, schema, mira, body)
print("reference:", bytes(digest(compact(claim))).hex())
for expected, value in [(mira, {"gate": "south"}), (other, body)]:
    candidate = dict(claim, body=value)
    try:
        verify(candidate, schema, expected, candidate["body"])
    except ValueError as error:
        print(error)
    else:
        raise AssertionError("unexpected acceptance")
PY
```

The original passes. Editing the gate yields `invalid signature`. Keeping the original bytes and expecting a different key under the same GUID yields `unrecognized signer`. That last call fails at the credential comparison. The original signature remains valid under Mira’s key. Whether a service would let her change the directions is a [separate decision](authorization.md).

## Match a real record

Use the public test credential in the [identity vectors](../../../interop/identity_resources.py) as the expected signer. The fixture contains a signed removal of a watchlist entry. Hash that envelope, including its signature.

```sh
PYTHONPATH=interop python3 -B - <<'PY'
import json
from pathlib import Path
from wire import verify, compact, digest

v = json.loads(Path("interop/identity_resources.json").read_bytes())
record = v["removal"]
checked = verify(record, "ids/record/2", v["owner"], record["body"])
reference = digest(compact(checked))
assert reference == v["removal_reference"]
print(bytes(reference).hex())
PY
```

Expect a digest beginning `2aaaafec`. The [typed resource decision](../../decisions/0004-profile-resources.md) puts signatures on records so a new provider can preserve their provenance. A verifier still has to check the item, revision, schema and acceptance history. A valid removal for a watchlist entry says nothing about Friday’s note.
