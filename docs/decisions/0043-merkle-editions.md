# 0043. Let a publisher pin a public ciphertext manifest

Accepted on 2026-12-16.

Mira wants a reader to verify a minute without downloading a recording. A supplier can replace the index of an ordinary [IDS stream](0032-ids-stream-references.md) and still pass the final digest check. That check comes too late for the minute. Publishing the decrypted index would expose small inline values and the keys of child streams.

## Decisions

- Extend the [owner's record](../../crates/trust-protocol/src/resources.rs) with a versioned Merkle edition. Sign the manifest format and SHA-256 root alongside the length and SHA-256 of the exact submitted bytes, including any private envelope. Bind later editions to the previous signed revision by digest. Check the chain on append and transfer. Preserve the ordinary stream contract, including direct IDS delivery and opaque encrypted indexes. This supersedes the exclusion of layout from the signature in [ADR 0032](0032-ids-stream-references.md) for Merkle editions only. Apply the [pre-release rule](0006-pre-release-compatibility.md) to the wire format.
- The [publisher](0031-stream-shares.md) builds the tree before signing. The IDS checks the submitted stream and accepts the record. It may serve those bytes directly under the item's read policy. It cannot choose a substitute tree. Supplier, endpoint, preferred tracker, prices and retention agreements stay outside the signature. Publication alone promises no availability.
- Keep public nodes limited to layout, ordered hashes and position counts. Put every nonempty payload in authenticated ciphertext. Release root-bound reader material separately. A supplier can verify inventory and serve it without a key. A reader checks every path and decrypted block, then verifies the signed length and digest on a complete read. Preserve independent offline verification with the saved edition, recognized publisher credential, reader material and objects. Following a [stable name](0011-resource-links.md) requires fresh resolution and authorization.
- Use authenticated public paths for Merkle membership. [Ordered group disclosure](0040-archive-group-disclosure.md) remains optional for opaque streams. A hash has no universal reverse index. Disclosing a root to a peer with access to its nodes can reveal the whole graph, ordering, approximate size and shared ciphertext. Use an opaque stream when even these relationships must stay private.
- Select manifest recipients, [tracker context](0042-archive-trackers.md), peer admission, key release and spending independently. Keep local policy and eligibility per context even for shared physical storage. A manifest query authorizes no purchase. The public encoding requires no public directory.

## Consequences

A supplier change or collection move preserves the edition. Repacking or re-encrypting to a different root requires another signature even with identical logical bytes. A copy of those bytes can restore direct IDS reads under [ADR 0038](0038-operator-payload-recovery.md). Restoring the pinned tree also requires the original encrypted objects or the information to reproduce them exactly. An operator must verify that tree before claiming seed coverage. The IDS can read submitted bytes, so seal private data before submission even if the Archive transport is encrypted.
