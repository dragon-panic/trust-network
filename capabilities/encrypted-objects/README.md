# trust-encrypted-objects

The original bounded file format and its encrypted manifest.

Use `pack` to obtain a private share and a ciphertext parcel. `ObjectReader::needed` plans a range against its current cache. The profile caps plaintext at 16 MiB.

Run `cargo check -p trust-encrypted-objects --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Workspace guide](../../docs/architecture/workspace.md)
