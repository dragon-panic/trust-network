# 10. Who can read the data

[Reference implementation](README.md) · [Protocol](../internals/privacy.md) · [Previous · Data organization](data.md) · [Next · Consistency](consistency.md)

Jo has a grant to read Friday’s directions. The operator serving the ordinary note can also read them. Now Mira wants to send Jo the combination to the orchard gate. The operator should be able to store an update, reject an unauthorized edit and prove which revision it accepted. What would the operator need to see?

## Encrypt the value before signing

An encrypted circuit protects a message between its endpoints. The IDS is one endpoint. For a [private collection](../../decisions/0017-private-collections.md), Mira’s agent seals the application value with a separate key. The service handles a familiar `ids/record/2` statement. It can check the owner signature and decide whether this revision follows the previous one.

```text
Mira’s application         inner schema + combination
                                    │
Mira’s agent                encrypt with collection key
                                    │
                            sign the outer record
                                    │
IDS                         verify and store ciphertext
                                    │   check Jo’s grant
Jo’s client                 verify record and acceptance
                                    │
Jo’s agent                  open with matching key version
```

The outer schema is always `tn/private/1` for these values. The collection has a random identifier, no public title and no advertised relationships. Choose random item keys too. The digest of “Friday” from the previous chapter would be easy to recognize by trying the seven days of the week. Keep meaningful labels, links and indexes inside the encrypted data. This costs the client work. A provider that cannot see the gate name cannot search for it on Jo’s behalf.

## Inspect a sealed value

In [`private::encrypt`](../../../crates/trust-protocol/src/resources/private.rs), the plaintext starts with a one-byte length, the inner schema name and then the application bytes. The function returns a `Record` with `Content::Value` containing this sequence.

| Bytes | Meaning |
| --- | --- |
| 4 | Positive key version, big endian |
| 24 | Fresh random nonce for this encryption |
| Variable | Encrypted plaintext |
| 16 | Authentication tag |

XChaCha20-Poly1305 also authenticates `["tn/private/1",item,expected,version]` encoded as [compact JSON](../../protocols/private-collections.md#encoding). For revision 3, `expected` is 2. Copying those bytes to Saturday’s item or advancing the revision breaks authentication, even if someone signs the new record. Moving the same collection to another provider preserves the authenticated fields.

The [agent’s `Session::private`](../../../runtime/tn-agent/src/private.rs) keeps keys by network authority, collection and version. On a read, it verifies the stored evidence and uses the version to select a candidate key. Decryption checks the tag and the requested inner schema. The application still has to validate the resulting bytes. A genuine old value also passes authentication. The [CLI’s `refresh`](../../../runtime/tn/src/private.rs) compares incoming revisions and digests with its local history to catch a regression or a conflicting value.

## Withdraw what you can

Jo needs [provider permission and a separate key release](../../decisions/0018-private-readers.md). A collection key can open **every available value encrypted with that version**. If Jo should learn one secret, consider how much else the key could reveal before sharing it.

When Jo leaves, Mira withdraws his grant, rotates the collection key and writes a new combination. The agent keeps earlier versions so unchanged records remain readable. Jo’s saved ciphertext and old key still work together. Someone must also change the combination on the gate.

The provider can still observe who asks, when, how often, which opaque addresses recur, sizes, key versions and removals. There is no padding. A change in the length of a value may tell the operator something even when its words remain private.

## Try the reader’s side

From the repository root, inspect the [independent writer’s example](../../../interop/private_envelope.py) and run the [offline scenarios](../../../CONTRIBUTING.md#choose-checks).

```sh
python3 -B - <<'PY'
import json
with open("interop/private_envelope.json") as f:
    body = json.load(f)["record"]["body"]
value = bytes(body["content"]["Value"])
print(body["revision"], int.from_bytes(value[:4], "big"), len(value))
PY
"$HOME/.local/bin/tn-ipc-test" spec features/applications/private_collections.feature
```

Expect `3 7 67`. The 67 bytes include 45 bytes of overhead, the 15-byte name `personal/note/1` and seven bytes for `apricot`. The fixture includes a disposable key. Follow [`opaque_reader` and `old_copy`](../../../tests/acceptance/private_collections.rs) for two different outcomes. A phone with only service permission can follow opaque revisions. A paired phone after withdrawal can still open its cached copy while fresh synchronization fails.
