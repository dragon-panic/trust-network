# trust-protocol

Circuit introduction, session envelopes and public identity descriptors.

Start with `Opening::begin` and verify the signed welcome with `finish`. A session correlates a response to a circuit, sequence and interaction pattern. The circuit service checks admission.

Run `cargo check -p trust-protocol --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
