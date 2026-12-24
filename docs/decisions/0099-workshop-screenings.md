# 0099. Keep a workshop screening independently of the speaker

Accepted on 2026-12-24. Extends [workshop channels](0093-private-channels.md), [private values](0018-private-readers.md), [Merkle editions](0043-merkle-editions.md), [complete inventories](0045-archive-graph-orders.md) and [community openings](0069-community-access.md).

## Problem

Mira lets the workshop keep her film for the class. She refuses the same arrangement for a photograph in the discussion. After her source goes offline Lee should be able to check who authorized the film, which Archive kept it and why he can play it. Permission to read a channel cannot express all three decisions.

## Decision

Have the author separately sign `tn/channel-screening/1` with fields `channel, post, edition, archive, agreement, through, material`. Bind an accepted channel post without an attachment to one exact signed Merkle edition by that author. Name one Archive, a fresh deposit GUID, an exclusive Unix deadline and the SHA-256 commitment to the exact private reader material. Authorize the workshop to retain that graph and make this edition available to eligible readers until the deadline. Authorize no public listing or other work.

Verify the author's credential through the original signed acceptance evidence. Keep the original record and signature. The workshop deposits a fully verified graph in one Archive agreement. Verify the Archive's signed receipt against the graph's exact distinct objects, sizes, customer, agreement and deadline. Keep the reader material separately in a workshop-owned private item sealed under the post's channel key. Issue individual time-limited item grants at the workshop IDS. Require a current channel reader decision for that key on each new opening.

## Rationale and consequences

The [reader](../../src/channels/screening.rs) can verify the saved evidence and acquire the graph after the author's IDS goes offline. The workshop control IDS and the key item IDS remain trusted and reachable for a fresh opening. The Archive sees the workshop account, timing and requested hashes. An already acquired key or local copy can outlive the term. A source withdrawal leaves a separately authorized screening in force until its own deadline. A workshop can stop issuing the item earlier. The [handoff exercise](../../tests/acceptance/channels/week/screening.rs) checks a class copy and declined photograph independently.
