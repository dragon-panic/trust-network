# trust-runtime

Service hosting, existing installation access and the local or routed circuit adapters.

`Network::open` reads an existing installation. [`endpoint::serve`](src/endpoint.rs) matches each signed introduction against the exposed role and profile pairs before admitting a circuit. An operator home checks its own wallet against the selected role. A [lab](../../tools/trust-lab) selects from named wallets. The [directory host](src/directory_host.rs) handles routed decisions.

The network and IDS operator endpoints also accept signed circuit introductions for [private lookups and data requests](../../docs/services/directory.md#route-two-private-calendars). The private lookup checks the caller before disclosing the provider.

Run `cargo check -p trust-runtime --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

The directory host's `serve_with_limit` passes a per-collection quota to the IDS. The default service entry point uses the protocol maximum.

[Live transit](../../docs/services/runtime.md) manages a standing relay agreement, a workshop budget, provider allocations and downstream capacity. The [controlled scenarios](../../features/network/transit.feature) keep spending authority and node management separate. See the [virtual links](../../docs/experiments/virtual-links.md#carry-the-note-through-the-relay) for the free relay workload and [screening trials](../../docs/experiments/virtual-links.md#change-carriers-during-playback) for metered fallback.
