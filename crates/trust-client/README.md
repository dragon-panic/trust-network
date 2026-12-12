# trust-client

Public role pins, challenge-bound directory answers and operator routing.

Decode either lab or operator role pins with `Attachment::from_json` using a trusted attachment. For an operator installation, `Authority::from_attachment` also checks the directory issuer against the network role. `Authority::channel` resolves the service, verifies the fresh answer against the service pin and connects to the returned endpoint.

Run `cargo check -p trust-client --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
