# trust-content-addressing

The indexed ciphertext format, fixed-size blocks and range traversal.

Use `pack` to stream data into 4 KiB or 256 KiB stored blocks. `compose` joins existing children without reading their payloads. Keep the share private. `read_child_batched` lets a client schedule verified range reads. Try the [local round trip](../../docs/architecture/cas-swarm-walkthrough.md#a-verified-indexed-read).

Run `cargo check -p trust-content-addressing --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
