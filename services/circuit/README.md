# trust-circuit

The network's durable permissions and the admission of a live circuit.

The network circuit service (NCS) checks permission for an actor and a service. Use `Ncs::establish` locally or `Circuit::accept_remote` with a pinned authority. Dispatch checks both recognized credentials and permission again, so revocation stops the next operation on an open circuit.

Run `cargo check -p trust-circuit --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
