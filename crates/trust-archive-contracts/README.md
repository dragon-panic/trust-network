# trust-archive-contracts

[Archive](../../docs/services/archive.md) quotes retention for an exact inventory and delivery for one ciphertext hash. Verify a signed receipt against the supplier credential, agreement, customer, blocks and deadline. A delivery order buys bytes separately.

The [graph order contract](src/graph.rs) binds a verified range, complete delivery or seed term to its buyer, seller and settlement. The [Merkle stock contract](src/merkle.rs) binds range and coverage replies to verified manifest paths and offers. The [group contract](src/group.rs) binds a coverage mask to ordered addresses. The [payment evidence](src/paid.rs) binds an independent custody order, funding, dispatch and acknowledgment to a posting. See the [signed vectors](../../interop/archive_trade.json).

The [audit module](src/audit.rs) signs observations from a caller-supplied fetch function and clock. The [participant client](../../docs/applications/tn.md#inspect-and-run-an-action) can use an inventory from an IDS or a file.

[Market types](src/market.rs) · [Scenarios](../../features/services/archive_interop.feature) · [Workspace guide](../../docs/architecture/workspace.md)
