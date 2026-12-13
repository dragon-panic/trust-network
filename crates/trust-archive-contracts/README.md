# trust-archive-contracts

Signed retention inventories and scoped delivery allowances.

Verify a `Signed<Inventory>` against the selected archive credential. It identifies the owner, root, ciphertext blocks, stored bytes and retention deadline. The owner requests delivery separately with a `DeliveryGrant` naming the root, reader, purpose, deadline and byte limit. The [archive](../../services/archive) tracks what each reader spends.

The [audit module](src/audit.rs) signs observations from a caller-supplied fetch function and clock. The [participant client](../../docs/applications/tn.md#inspect-and-run-an-action) can use an inventory from an IDS or a file.

Run `cargo check -p trust-archive-contracts --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive_interop.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
