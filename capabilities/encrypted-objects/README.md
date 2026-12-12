# trust-encrypted-objects

Encrypted chunks and manifest for file tickets and archive-backed screenings.

`pack` returns a private share containing the key and a ciphertext parcel for the archive. `ObjectReader::needed` plans a range against its cache. The file limit is 16 MiB with 64 KiB plaintext chunks. For larger inputs use [indexed objects](../content-addressing).

Run `cargo check -p trust-encrypted-objects --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
