# trust-crypto

Wallet generation, statement signing, signature checks and authenticated encryption.

Sign a typed `Statement` with the owner's `Wallet`. Verify the result against a credential selected independently of the message. A schema string and the serialized fields participate in the signature.

Run `cargo check -p trust-crypto --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
