# trust-crypto

Wallet generation, statement signing, signature checks and authenticated encryption.

Sign a typed `Statement` through `Signer`. A [participant agent](../../docs/applications/signing-agent.md) keeps the private key out of the application. Providers and lab fixtures can use a direct `Wallet`. Verify the result against an independently selected credential. The signed JSON includes the profile, schema, issuer and body. `Signed::reference` hashes the serialized signed record, including the signature. Check encoding changes with `cargo test --locked --test archive_vectors`.

Run `cargo check -p trust-crypto --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

The [AEAD functions](src/aead.rs) use libsodium XChaCha20-Poly1305-IETF with associated data. Check the [private value encoding](../../docs/protocols/private-collections.md) with `cargo test --locked --offline --test private_envelope`.
