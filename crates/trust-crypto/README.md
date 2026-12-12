# trust-crypto

Wallet generation, statement signing, signature checks and authenticated encryption.

Sign a typed `Statement` with the owner’s `Wallet`. Verify the result against an independently selected credential. The signed JSON includes the profile, schema, issuer and body. `Signed::reference` hashes the serialized signed record, including the signature. Check encoding changes with `cargo test --locked --test archive_vectors`.

Run `cargo check -p trust-crypto --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
