# trust-runtime

Service hosting, existing installation access and the local or routed circuit adapters.

`Network::open` reads an existing installation. [`endpoint::serve`](src/endpoint.rs) exposes only the specified roles. An operator home checks its own wallet against the selected role. A [lab](../../tools/trust-lab) selects from named wallets. The [directory host](src/directory_host.rs) handles routed decisions.

Run `cargo check -p trust-runtime --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
