# trust-tracking

One participant's routing neighbors, signed leases and withdrawal history.

`Tracker::record` checks a signed lease. `find` answers for a root or block key. The [swarm client](../../capabilities/swarm/src/tracker.rs) follows referrals and checks presence with providers. A lease alone grants no right to fetch a block.

Run `cargo check -p trust-tracking --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
