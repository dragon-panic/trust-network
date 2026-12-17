# trust-cas

The indexed ciphertext format, fixed-size blocks and range traversal.

Use `pack` to stream data into 4 KiB or 256 KiB stored blocks. `compose` joins existing children without reading their payloads. Keep the share private. `read_child_batched` lets a client schedule verified range reads. Try the [local round trip](../../docs/architecture/cas-swarm-walkthrough.md#a-verified-indexed-read).

Use `merkle::pack` and `merkle::read` for a [public ciphertext tree](../../docs/protocols/merkle-archives.md). Share only the root with storage providers. Keep the key separate. Use [`merkle::join`](../../docs/protocols/merkle-archives.md#join-independent-streams) for ordered streams with independent keys and private byte boundaries.

Run `cargo check -p trust-cas --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
