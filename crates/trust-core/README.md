# trust-core

Stable identifiers, content addresses and public credentials.

`Id::new` makes a random UUID for a principal. `Address::of` hashes bytes with SHA-256. `Id::for_obligation` takes the first 16 bytes of an address so retries name the same obligation. A credential pairs a public signing key with an ID. The private seed lives in a [wallet](../trust-crypto).

Run `cargo check -p trust-core --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
