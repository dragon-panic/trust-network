# trust-circuit

The network's durable permissions and the admission of a live circuit.

Call `Ncs::establish` locally or `Circuit::accept_remote` with a pinned authority. Dispatch checks the permission again before handing a `Caller` to a service.

Run `cargo check -p trust-circuit --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
