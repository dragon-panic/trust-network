# trust-relay

A sender's admitted frames, receiver acknowledgments and the relay's receipts.

`Relay::enqueue` admits one frame within the route’s byte limit. The named receiver may pull it repeatedly until acknowledgment frees the slot. Reusing the message ID with identical bytes returns the same receipt. Different bytes conflict.

Run `cargo check -p trust-relay --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/cooperation.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
