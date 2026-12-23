# Verify a publication from a pinned network

The [participant guide](../applications/publications.md) describes the document, IDs and editing rules. The [Python generator](../../interop/publications.py) constructs addresses, records and a full public proof without the Rust SDK. Its fixture keys are public test data. With Python 3 and libsodium, run from the repository root

```sh
python3 interop/publications.py | cmp - interop/publications.json
cargo test --locked --offline -p trust-network --lib publications
```

Use compact UTF-8 JSON without whitespace between tokens. Preserve field order as in the [vectors](../../interop/publications.json). Use arrays of unsigned bytes for binary fields, including GUIDs (16 bytes), keys and digests (32 bytes) and signatures (64 bytes). Ed25519 signs the JSON array `["trust-internet-lab/1",schema,issuer,body]`. A signed reference is SHA-256 over the complete signed object. Use an independently selected credential when verifying a signature.

## Addresses and statements

The qualified address is `ids://NETWORK/SUBJECT/COLLECTION/KEY?schema=tn/publication/1`. An exact address appends `&rev=NUMBER&digest=HASH`. Use canonical lowercase hyphenated GUIDs and lowercase hexadecimal digests. The unqualified form starts with `ids:SUBJECT/` and inherits the selected network. A qualified link never changes that selection. For home use the first 16 bytes of SHA-256 of the literal UTF-8 bytes of `tn-publications` and the full SHA-256 of `home` as the item key. A missing item is valid.

| Signature domain | Signer | Reader check |
| --- | --- | --- |
| `ids/record/2` | Publisher | Check the item, schema, revision, inline commitment or stream payload. Parse the complete document and check its indexed links. |
| `irs/resolution/1` | Pinned network | Recompute the original lookup digest including its nonce. Require the exact subject and collection. |
| `ids/accepted/1` | IDS assigned in that resolution | Check the signed record and resolution digests. Use the publisher credential recognized at acceptance. |
| `irs/public-observation/1` | Pinned network | Match network, subject and credential revision. For an edition require the exact disclosed assignment, including provider credential, endpoint and revision. |
| `ids/public-observation/1` | IDS at that assignment | Match item, schema, network, assignment revision and challenge. Require a positive release sequence. A release gives an exact pin and optional [Merkle material](merkle-archives.md). A suspension has a null release and no acceptance bundle. |
| `public/overload/1` | Contacted authority | Match network and scope. A null key covers this authority's public observations. Check the exclusive retry deadline and maximum interval of 60 seconds. |

For a signed review use an IDS record with schema `tn/publication-review/1` and revision one. Its value contains `network, edition, text` in that order. Use the reviewer's named collection `tn-reviews` and the SHA-256 of the value bytes as the key. Include one indexed relation named `edition` with that exact target. Verify the reviewer separately from the person who included the note. A stable target can resolve to a different cut later.

## Directory keys and time

Hash the compact JSON array with SHA-256. The public credential key uses `["directory/public-credential/1",network,subject]`. The public edition key uses `["directory/public-edition/1",network,item,schema]`. Preserve the complete scope even when using a truncated key in a local index. These lookups return one observation, independently of ordinary Directory record IDs, pages and supplier advertisements. A digest reply commits to the complete serialized `Evidence` variant returned by the bundle query. Check that digest and all signatures before use.

Times are Unix seconds. For **cached** reliance require each observation to satisfy `observed <= now < expires`, a positive lifetime no longer than 300 seconds and `now - observed <= max_age`. A **fresh** read additionally requires a newly chosen challenge shared by both answers. A **historical** read requires an independently saved exact link. It verifies the original signed decisions without asserting currency. The [SDK](../../crates/trust-client/src/public.rs) exposes these as separate operations.

An owner's [conditional change](../services/identity.md#release-an-exact-public-edition) returns the proof signed when the IDS committed that decision. For recovery, check both original signatures, their shared challenge, the exact disclosed assignment, item, schema and release or suspension. Require the returned sequence to equal the expected sequence plus one. The original observation can have expired. Use a separate fresh query to establish current status.

Keep credential and assignment revisions separately from the release sequence. Order release decisions by assignment revision and then sequence. A move requires a new disclosure and acceptance at the new assignment. Reject lower revisions and different decisions at the same revision. A newer observation time alone changes no decision. Preserve suspension marks across restarts. The [history implementation](../../crates/trust-protocol/src/public.rs) requires intervening proofs for a gap in an already tracked Merkle chain. Use `History::remember_edition` in increasing order before retrying. Ordinary feeds compare retained IDs across skipped edits.

See the [Directory guide](../services/record-directory.md#read-a-public-copy) for relay permissions, size limits and circuit admission. The [outside consumer](../../tests/architecture/consumer/src/main.rs) exercises this exchange with only the SDK as a dependency.
