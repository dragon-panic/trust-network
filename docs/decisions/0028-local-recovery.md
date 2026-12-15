# 0028. Separate an offline recovery kit from network continuity

Accepted on 2026-12-13.

[ADR 0038](0038-operator-payload-recovery.md) extends the operator history archive to cover the accepted bytes of streamed items and defines the limit for that archive.

A [recovery service](0027-recovery-service.md) can return opaque bytes after the participant loses every device. It cannot decide whether another writer has a later revision, a revoked reader still holds a grant or a surviving network still accepts a credential. A participant might want just one key and a few preferences.

## Decisions

Use a trusted controlling terminal and a fresh 192-bit secret represented by 24 independent byte words plus two checksum words from a fixed 256-word list. Use a separate authenticated card with public salt, exact provider pins, agreement IDs, accepted terms, backup signer and signed minimum checkpoint. Use [HKDF-SHA256](https://www.rfc-editor.org/rfc/rfc5869.html) with one expansion block per purpose. Separate authentication, box recipient and per-provider possession signing domains. Pin the byte layout through [independent vectors](../../interop/kit_vectors.py). Keep words and derived secrets offline between ceremonies.

Use independently randomized [sealed keys](https://doc.libsodium.org/public-key_cryptography/sealed_boxes) and authenticated encryption for each copy, operator archive and selected key. Bind the signed inner manifest to the entire ordered digest ancestry and all component hashes and lengths. Only a trusted owner process exports keys. Require explicit selection per credential, independent operator approval and exclusive offline locks. No binding, executable policy or signing handle travels. Reauthorize locally after recovery. Keep bulky histories separate.

Require an empty recovery home, fresh local protection and explicit inspection before activation. A signed checkpoint sets a floor. A provider cannot prove there was no later backup. Reject forks, stale copies and unauthenticated contents. Record unavailability and unknown freshness. A test operation never installs a writer.

Only a deliberately retired home may resume its old authority. Require its verified terminal cutoff, both original operator keys, exact archived histories, original signed locations, exclusive access and explicit confirmation that no other writer can run. Leave a local fence at export. Suspend unresolved writers. An unplanned loss calls for a fresh network, direct reenrollment and new grants. Neither path asks a remote IRS to recognize a replacement. Surviving operators decide that independently.

## Consequences

The card permits offline guessing. Use generated words and keep them apart. Anyone controlling both, or the recovery machine, can use all included credentials and retained copies. Loss of either sole component blocks this path. Provider withdrawal cannot erase disclosures. A compromised kit requires a new enrollment, tested copies and withdrawal at every old provider. The service and backup signer can withhold information. A dishonest signer can fork history. There is no distributed fencing guarantee after uncontrolled loss.
