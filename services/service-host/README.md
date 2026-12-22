# trust-service-host

The Service Host opens existing operator installations and dispatches admitted requests. Its local subprocess relay forwards an introduction to a service. Operators that manage live links use [transit](../transit/) directly.

`Network::open` reads an existing installation. [`endpoint::serve`](src/endpoint.rs) matches each signed introduction against the exposed role and profile pairs before admitting a circuit. An operator home checks its own wallet against the selected role. A [lab](../../tools/trust-lab) selects from named wallets. The [directory host](src/directory_host.rs) handles routed decisions.

The network and IDS operator endpoints also accept signed circuit introductions for [private lookups and data requests](../../docs/services/directory.md#route-two-private-calendars). The private lookup checks the caller before disclosing the provider.

Run `cargo check -p trust-service-host --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

The directory host's `serve_with_limit` passes a per-collection quota to the IDS. The default service entry point uses the protocol maximum.
