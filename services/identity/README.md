# trust-identity

The selected identity provider's current credentials and signed descriptors.

Use `IdentityData::at` with the provider root and credential. `associate` requires the expected previous credential. `publish` retains the owner's original signature.

Run `cargo check -p trust-identity --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
