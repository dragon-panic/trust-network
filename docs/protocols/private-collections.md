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

Plaintext is one byte giving the length of the inner versioned ASCII schema (1–128), the schema and the remaining application bytes. At most **32,768 − 45 − schema length** application bytes fit. No compression or padding. Reject malformed or unauthenticated contents, a different expected schema or an invalid application payload. Verify the signed record and acceptance against trusted placement before interpreting a value. Authentication alone cannot establish freshness.

See the [independent Python writer](../../interop/private_envelope.py), [example](../../interop/private_envelope.json) and [Rust reader](../../tests/integration/private_envelope.rs). The fixed test key and nonce are disposable.

## What remains visible

Put names, links, notes, URLs, indexes, usernames, tags and private schema details inside the ciphertext. Providers see signer, assignment, opaque addresses, access patterns, item counts, revisions, removals, key versions, times, sizes and network metadata. Retained history counts toward the revision quota, including removals. Keep enough space for a planned rollover. Rotating a key protects future writes. Removing an old key also prevents local reads of unchanged values encrypted with it.
