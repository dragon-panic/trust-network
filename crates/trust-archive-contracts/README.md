# trust-archive-contracts

Signed retention inventories and scoped delivery allowances.

Check an `Inventory` against the selected archive credential. `DeliveryGrant` binds a root, reader, purpose, deadline and byte limit. These public records contain no decryption key.

Run `cargo check -p trust-archive-contracts --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive_interop.feature) · [Workspace guide](../../docs/architecture/workspace.md)
