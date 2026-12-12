# trust-identity

The selected identity provider's current credentials and signed descriptors.

Open `IdentityData::at` for the provider selected by the [directory](../directory). `associate` checks the administrator and expected current credential. `publish` verifies a descriptor against the subject’s credential and retains its signature.

Run `cargo check -p trust-identity --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
