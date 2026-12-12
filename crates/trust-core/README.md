# trust-core

Stable identifiers, content addresses and public credentials.

Use `Id::new` for principals and `Address::of` for bytes. A credential binds a signing key to an ID. The private seed lives in a wallet.

Run `cargo check -p trust-core --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
