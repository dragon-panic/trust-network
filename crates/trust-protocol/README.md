# trust-protocol

Circuit introduction, session envelopes and public identity descriptors.

`Opening::begin` signs a request for a specific network and service. `finish` verifies the service’s welcome and its request reference before opening the session key. A `Session` checks the circuit, sequence, direction and interaction pattern. The [circuit service](../../services/circuit) decides admission.

Run `cargo check -p trust-protocol --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
