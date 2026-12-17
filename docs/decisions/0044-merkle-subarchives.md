# 0044. Join reusable streams at their own roots

Accepted on 2026-12-16.

A correction can replace one passage without republishing the rest of a recording. A concatenated stream has short final blocks inside it. Their public position counts cannot tell the reader where the next passage starts. Publishing exact boundaries leaks private lengths, while trusting unsigned offsets can send a partial read to the wrong passage.

## Decisions

- Extend [Merkle editions](0043-merkle-editions.md) with a public concatenation node. It lists independent nonempty roots in playback order with position counts. All children use one block mode. Bound nesting by strictly decreasing ranks above ordinary tree heights. Repeated references occupy distinct positions.
- Commit to the child byte lengths using SHA-256 with a fresh, secret 32-byte salt. Deliver the salt and lengths under the root they open. Authorize each child key separately. Verify the commitment before selecting a child. A reader may hold only the keys needed for one range.
- Keep a selectable bundle in a signed IDS document as in [ADR 0031](0031-stream-shares.md). Each dependency has its own pin and release policy. A curator can link a publication without copying it, promising retention or granting [execution authority](0030-local-application-authority.md).

## Consequences

The same stock, coverage and retention mechanisms can serve shared objects. A supplier can link repeated ciphertext and estimate sizes. Reuse only where the audience permits it. Give new or changed private material a new key and fresh encryption. Excluding a previous key holder from any reused part requires encrypting that part again. No withdrawal retracts bytes or keys already delivered.
