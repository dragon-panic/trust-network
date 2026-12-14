# Private collection values

Use the ordinary [IDS profile](../services/identity.md) with a neutral definition accepting only `tn/private/1`, without public metadata, schema documents or links. Choose a random collection identifier and random 32-byte item keys. A removal signs `Content::Removed` at the next revision. All other private values use `Content::Value`. No relationship is published by opening or saving one. Publishing a relationship requires a separate, deliberate public record.

## Encoding

A value contains the following bytes in order.

| Bytes | Meaning |
| --- | --- |
| 4 | Positive key version, unsigned big endian |
| 24 | Fresh random nonce per encryption |
| variable | Ciphertext, followed by a 16-byte authentication tag |

Use [libsodium XChaCha20-Poly1305-IETF combined mode](https://doc.libsodium.org/secret-key_cryptography/aead/chacha20-poly1305/xchacha20-poly1305_construction) with an independent 32-byte random key. Follow the [AEAD interface](https://www.rfc-editor.org/rfc/rfc5116.html#section-2). Associated data is compact UTF-8 JSON of the array `["tn/private/1",item,expected,version]` in that order. Use the [record encoding](../../crates/trust-protocol/src/resources.rs) for item, with fields `collection` then `key`, nested `subject` then `collection`, and decimal byte arrays. Numbers use unsigned decimal without leading zeros. The expected revision is the signed revision minus one. Retry identical signed bytes after an uncertain write.

Plaintext is one byte giving the length of the inner versioned ASCII schema (1–128), the schema and the remaining application bytes. With the [current Rust inline value limit](../services/identity.md#open-a-collection), at most **32,768 − 45 − schema length** application bytes fit. No compression or padding. Reject malformed or unauthenticated contents, a different expected schema or an invalid application payload. Verify the signed record and acceptance against trusted placement before interpreting a value. Authentication alone cannot establish freshness.

See the [independent Python writer](../../interop/private_envelope.py), [example](../../interop/private_envelope.json) and [Rust reader](../../tests/integration/private_envelope.rs). The fixed test key and nonce are disposable.

## What remains visible

Put names, links, notes, URLs, indexes, usernames, tags and private schema details inside the ciphertext. Providers see signer, assignment, opaque addresses, access patterns, item counts, revisions, removals, key versions, times, sizes and network metadata. Retained history counts toward the revision quota, including removals. Keep enough space for a planned rollover. Rotating a key protects future writes. Removing an old key also prevents local reads of unchanged values encrypted with it.

## Password vault files

The [vault archive](../../applications/tn/src/private/continuity.rs) is a JSON object with `keys` and `history`. History is null for keys only or the full IDS transfer package with a signed ordinary backup checkpoint. Verify the definition, all signed records, removals and receipts against that checkpoint. Keep the fingerprint from the agent separately. It is the address of the compact JSON serialization of [Backup](../../src/agent/secrets.rs) with fields `format`, `domain`, `checkpoint`, `salt`, `sealed` in order.

Use format `tn/vault-keys/1`, the issuer credential and collection domain, the signed checkpoint reference or null, a fresh 16-byte salt and XChaCha20-Poly1305 with a fresh prepended nonce. Associated data is compact JSON of the first four fields as an array. Derive 32 bytes with the agent's Argon2id v1.3 parameters, 64 MiB, three passes, one lane. The encrypted plaintext is the compact JSON [keyring](../../tools/tn-agent/src/private.rs) with the same domain and a map from decimal version strings to 32-byte keys. The protected inner entry schema `tn/password/1` has six UTF-8 fields in order, title, URL, username, password, notes and tags. Separate fields with one zero byte. Each field is at most 1,024 bytes without control characters. Password is required.
