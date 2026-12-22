# 0067. Recover a public selection separately from its storage

Accepted on 2026-12-21. Extends [Merkle editions](0043-merkle-editions.md) and [desktop publication access](0063-publication-access.md).

## Problem

A publisher has a signed list too large for an inline document. The IDS can deliver its stream under the collection's read policy. Public readers need the publisher's approved layout and key. Power can fail between signing, arranging storage and releasing that key. A receipt for one step cannot tell the publisher whether the next one happened.

## Decision

With an explicitly selected supplier, the [host](../../applications/tn-app/src/desktop/publications/streams.rs) prepares fresh ciphertext for the selection alone. The publisher approves the exact record, including root, predecessor when applicable, length and digest. Keep the objects and root-bound key in the encrypted publisher profile before submitting the signed record. An IDS can independently arrange storage for its own copy.

Show the Archive, inventory size, price and term separately from the public release. Save the agreement before retention and reuse it while valid at the same provider. Check receipts. Show the exact selection again before releasing the key. A public read or follow checks [the observation](0047-public-mirrors.md) before requesting any selection blocks. Resolve no targets as part of that read.

Journal the [public change](../../applications/tn-app/src/desktop/publications/decisions.rs) independently, including the previous sequence and exact release or suspension. Reconciliation requests a fresh observation. Confirm success only for the next sequence and identical decision. Preserve conflicting evidence. A newly approved retry uses the service's conditional operation. A missing answer leaves the outcome uncertain.

## Rationale and consequences

Reordering creates a new selection and key. It requires no copy of the works it names. Withholding the key after retention leaves ciphertext at the Archive. The public material and any downloaded copy can outlive suspension. Back up the publisher profile to retain the ability to release the same root. Rebuilding from plaintext generally produces another root and requires a new signed edition.

The [desktop exercise](../../experiments/local-applications/publications.py) interrupts submission, release and suspension independently. It checks the stored inventory, reader orders and a replacement reader's private follow.
