# trust-content-addressing

The indexed ciphertext format, fixed-size blocks and range traversal.

Use `pack` or `compose` with a block sink. Keep the resulting private share with the reader. `read_child_batched` lets the reader schedule retrieval of authenticated descendants.

Run `cargo check -p trust-content-addressing --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Workspace guide](../../docs/architecture/workspace.md)
