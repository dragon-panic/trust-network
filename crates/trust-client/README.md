# trust-client

Public role pins, challenge-bound directory answers and operator routing.

Load the attachment from a trusted channel. `Authority::from_attachment` checks the issuer against the network role. `channel` checks the service credential again before connecting.

Run `cargo check -p trust-client --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Workspace guide](../../docs/architecture/workspace.md)
