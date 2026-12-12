# trust-relay

A sender's admitted frames, receiver acknowledgments and the relay's receipts.

Use `Relay::enqueue` for a named sender. The selected receiver can pull by ID and acknowledge the frame. Retries preserve the admission evidence.

Run `cargo check -p trust-relay --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/cooperation.feature) · [Workspace guide](../../docs/architecture/workspace.md)
