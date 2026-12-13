# trust-identity

The Identity Data Service (IDS) hosts signed resources in independently revisioned collections. [Save a watchlist entry, edit it and retry after restart](../../docs/services/identity.md). The [directory](../../docs/services/directory.md) determines which signing key and collection assignment the network recognizes.

Use `Collections::handle` for owner and [delegated operations](../../docs/protocols/authorization.md#delegate-access-to-identity-resources), including [snapshot pages and ordered notices](../../docs/services/identity.md#follow-changes), under the selected network. Open `IdentityData::at` with the storage provider's credential. For each `publish`, the runtime supplies a pinned network and resolves a fresh challenge. The provider verifies the destination and signer and records its signed acceptance. Use `publication` to retrieve that evidence and `Publication::verify` to verify the original descriptor after a key rotation.

The [transfer procedure](../../docs/services/identity.md#move-a-collection-and-reopen-it) covers the owner’s export, `Collections::import`, fresh grants and recovery from an incomplete backup.

Run `cargo check -p trust-identity --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/identity_resources.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

[Recovery](../../docs/services/identity.md#recover-the-operator-and-its-local-collections) requires verified history through the last authorized write and fresh reader permissions.
