# trust-protocol

Circuit introduction, session envelopes, public identity descriptors and [authorization claims](../../docs/protocols/authorization.md).

Use [`profiles::find`](src/profiles.rs) to inspect a reference vocabulary. Each [`ServiceProfile`](src/authorization.rs) declares operations, resource keys, input and output schemas and public events. The root SDK exports `authorization`, `profiles`, [resources](src/resources.rs) and [resolution](src/resolution.rs). A service selects a trusted issuer and checks its own state before honoring a grant.

`Opening::begin` signs a request for a specific network and service. `finish` verifies the service’s welcome and its request reference before opening the session key. A `Session` checks the circuit, sequence, direction and interaction pattern. The [circuit service](../../services/circuit) decides admission.

Run `cargo check -p trust-protocol --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

Use [private values](../../docs/protocols/private-collections.md) to authenticate a stable address, revision and version under a separate collection key.

[Recovery statements](src/recovery.rs) describe the [opaque snapshot service](../../docs/protocols/recovery.md).
