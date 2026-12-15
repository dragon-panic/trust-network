# trust-archive-contracts

[Archive](../../docs/services/archive.md) quotes retention for an exact inventory and delivery for one ciphertext hash. Verify a signed receipt against the supplier credential, agreement, customer, blocks and deadline. A delivery order buys bytes separately.

The [audit module](src/audit.rs) signs observations from a caller-supplied fetch function and clock. The [participant client](../../docs/applications/tn.md#inspect-and-run-an-action) can use an inventory from an IDS or a file.

[Market types](src/market.rs) · [Scenarios](../../features/services/archive_interop.feature) · [Workspace guide](../../docs/architecture/workspace.md)
