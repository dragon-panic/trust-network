# trust-transport

Length-bounded packets, encrypted channels, FIFO rendezvous and subprocess lifetime.

Pass a command and arguments, network ID, caller wallet, pinned service credential and exact service profile to `with_channel`. It closes the pipes after the callback and waits for the child. Packets are limited to 1 MiB. A `Refusal` identifies an explicit rejection by the peer. See the [calculator client](../../tests/architecture/consumer/src/main.rs) and the [named-pipe transport](src/pipe.rs).

Run `cargo check -p trust-transport --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

[Connection methods](../../docs/architecture/transport.md) carry endpoint data. Only `local-fifo/1` is installed. Existing absolute operator paths select the same adapter.
