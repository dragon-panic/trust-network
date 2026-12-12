# trust-discovery

A directory of signed service descriptions selected for discovery.

Publish the caller’s signed descriptor with `Discovery::publish`. A new descriptor replaces that issuer’s listing. Query `find` by profile. A listing grants no circuit permissions.

Run `cargo check -p trust-discovery --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/cooperation.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
