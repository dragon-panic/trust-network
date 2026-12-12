# trust-tracking

One participant's routing neighbors, signed leases and withdrawal history.

Use `Tracker::record` to validate a lease and `find` to answer for a key. The swarm client follows the returned neighbors. This service never receives plaintext shares.

Run `cargo check -p trust-tracking --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Workspace guide](../../docs/architecture/workspace.md)
