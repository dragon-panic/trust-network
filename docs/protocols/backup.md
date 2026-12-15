# Participant backup format

The [recovery service](recovery.md) handles opaque bytes. A trusted participant tool interprets them. Use the same canonical signed encoding and field order as the service. See [the independent example](../../interop/kit_vectors.py), its [synthetic output](../../interop/kit.json) and the [Rust verifier](../../crates/trust-backup/src/tests.rs).

## Words and card

The word order for `tn/kit/1` is the zero-based index in [words.txt](../../crates/trust-backup/src/words.txt), split on ASCII whitespace. The original list of ordinary words is available under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). Its UTF-8 file has SHA-256 `cda2120c7a50b739fd1f986cc8f05aee3fac2aa62c7dafd2907a5f3d504f098e`. Generate 24 random bytes from the OS. Append the first two SHA-256 digest bytes of those 24 bytes. Encode one word per byte, with a single ASCII space between words. On input ignore ASCII case and repeated ASCII whitespace. Require exactly 26 words and verify the checksum locally. Never choose the words yourself.

Use [HKDF](https://www.rfc-editor.org/rfc/rfc5869.html) with SHA-256. Extract with a fresh independent 32-byte public salt as HMAC key and 24 entropy bytes as message. For every output take one block, HMAC under that extract of the compact JSON info array followed by byte 01. The first two elements of info are `"tn/kit/1"` and the purpose string.

| Purpose | Additional elements | Use |
| --- | --- | --- |
| card | none | HMAC-SHA256 over compact card body |
| recipient | none | libsodium crypto_box_seed_keypair seed |
| identity | provider service credential, agreement GUID | First 16 bytes as possession credential GUID |
| possession | provider service credential, agreement GUID | Ed25519 seed for that credential |

The [schedule check](../../interop/check_schedule.py) uses OpenSSL 3 HKDF on the fixed public test input. It reconstructs the card tag, recipient and provider credential independently of the Python generator's HMAC expansion and the Rust implementation. It checks both provider and agreement changes. Reusing a provider credential across agreements would let that provider correlate proofs. Including the complete credential in both derivations binds a provider key change as well as an ID change. The card and recipient belong to the kit as a whole. Issuing another card under the same kit leaves previously encrypted copies readable. Replacing the kit requires new entropy. These checks cover the derivation and encoding only. Keep tests synthetic pending independent security review.

The card has body then tag. Body order is format, salt, signer, minimum, providers. Minimum is a signed `tn/checkpoint/1` with generation and manifest (signed manifest reference). Each of one to eight providers carries route (signed endpoint), agreement and accepted terms. Verify the MAC before using any address. Verify the checkpoint against signer and each route against its network pin. The card permits offline checking of guesses. Keep it away from the words.

## Copies

The [envelope code](../../crates/trust-backup/src/envelope.rs) chooses a fresh 32-byte random key. Prefix its 80-byte [sealed box](https://doc.libsodium.org/public-key_cryptography/sealed_boxes) for the recovery recipient. Append a fresh 24-byte nonce and combined XChaCha20-Poly1305-IETF ciphertext and 16-byte tag. Plaintext is the uncompressed length as four big-endian bytes then the zlib stream. Authenticate before decompressing. Cap service and key envelopes at 16 MiB uncompressed and opaque service copies at the negotiated limit. The independent operator history permits 320 MiB uncompressed. Associated data for a service copy is the compact JSON array of `"tn/copy/1"`, service credential, agreement, local upload version and nullable predecessor ciphertext digest. Use different randomized copies even for identical contents. Compression, length and upload timing can still correlate participants.

An encrypted bundle contains manifest then parts. The backup signer signs `tn/manifest/1` with generation (one based), ancestors (all earlier signed manifest references in order) and components (arrays of name, byte length and SHA-256 digest). Parts contain unique name and octet array pairs in that order. Verify every digest, generation and signature. Require the card checkpoint at its exact index in the complete history including this manifest. Histories from available providers must be prefixes of the same sequence. The signed digest sequence covers skipped generations. A sole available provider cannot prove no newer generation exists.

## Local owner components

The independent format example uses a one-part bundle with two signed cutoffs and empty file maps. The participant tool requires exactly four parts. Each contains compact JSON. The [operator](../../crates/trust-backup/src/operator.rs) includes the directory files and the identical `tn/operator-cutoff/1` statement signed by both roles. The fields are network and IDS credentials, retired flag, SHA-256 references of the directory and IDS file maps, per-stream cutoffs and collection definitions. The ordered file maps preserve original event strings. Only owner processes interpret them. The inventory contains public signing references, sealed software and collection key packages and selections. The participant part carries pins, context choices, preferences when approved, rotation intents and delivery records. Archive is null or the SHA-256 address of the separate encrypted history file.

Use the envelope above with fresh keys for each local package. Associated data is a compact JSON array with the following elements in order.

| Purpose | Elements |
| --- | --- |
| Operator or participant software key | `tn/ed25519-recipient/1`, `software signing key`, random package GUID, role (`operator:network` or `operator:ids`) or local key name (`PERSONA/KEY`), public credential |
| Collection keys | `tn/collection-key/1`, domain (issuer and collection), password protection flag, ordered versions |
| Archive | `tn/history/1`, reference of the signed network cutoff, reference of the signed IDS cutoff |

A collection package carries the exact versioned keyring. The archive contains bulk and collections file maps. Accepted streamed bytes use hex at their payload paths. A staged restore uses a 16-byte salt followed by authenticated ciphertext with associated data `tn/recovery-stage/2`. Check its digest, both cutoff signatures, the complete history digest, ordered event names, accepted revisions and current authority before promotion. There is no provider journal API. This owner-local format requires compatible tools and the same signed locations for continuity.
