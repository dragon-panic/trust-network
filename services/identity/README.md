# trust-identity

The Identity Data Service (IDS) hosts signed resources in independently revisioned collections. [Save a watchlist entry, edit it and retry after restart](../../docs/services/identity.md). The [directory](../../docs/services/directory.md) determines which signing key and collection assignment the network recognizes.

Use `Collections::handle` for owner and [delegated operations](../../docs/protocols/authorization.md#delegate-access-to-identity-resources), including [snapshot pages and ordered notices](../../docs/services/identity.md#follow-changes), under the selected network. Open `IdentityData::at` with the storage provider’s credential and the pinned network credential. For each `publish`, the runtime resolves a fresh challenge. The provider verifies the destination and signer and records its signed acceptance. Use `publication` to retrieve that evidence and `Publication::verify` to verify the original descriptor after a key rotation.

Under a provider GUID, journal paths use `collections/<network>/<subject>/<collection>`, including the descriptor collection whose GUID equals its subject. The `payloads` and `contributions` directories use the same network component. [Credential::storage_key](../../crates/trust-core/src/lib.rs) computes it as SHA-256 of the network GUID bytes followed by its public key. [Operator recovery](../../tools/tn-node/src/recovery.rs) checks the component against the local authority.

The [transfer procedure](../../docs/services/identity.md#move-a-collection-and-reopen-it) covers the owner’s export, `Collections::import`, fresh grants and recovery from an incomplete backup.

Run `cargo check -p trust-identity --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/identity_resources.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

[Recovery](../../docs/services/identity.md#recover-the-operator-and-its-local-collections) requires verified history through the last authorized write and fresh reader permissions.
