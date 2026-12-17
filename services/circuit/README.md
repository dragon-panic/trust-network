# trust-circuit

The network's durable permissions and the admission of a live circuit.

The network circuit service (NCS) checks permission for an actor and a service. Use `Ncs::establish` locally or `Circuit::accept_remote` with a pinned authority. Dispatch checks both recognized credentials and permission again. On remote `directory/1` circuits the network can authorize a [bounded interval](../../docs/decisions/0048-public-query-admission.md) of up to 60 seconds for public discovery, replica and bundle queries. A revocation may take that long to stop these reads. All commands require current admission.

`Ncs::permit` returns a [signed decision](../../docs/protocols/authorization.md#deliver-a-withdrawal) for the actor and service. Repeating the current decision preserves the pair's revision.

Run `cargo check -p trust-circuit --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
