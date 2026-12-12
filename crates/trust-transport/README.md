# trust-transport

Length-bounded packets, encrypted channels, FIFO rendezvous and subprocess lifetime.

Pass a transport command, caller wallet and pinned destination to `with_channel`. The callback owns the conversation. The helper closes its handles and waits for the child.

Run `cargo check -p trust-transport --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
