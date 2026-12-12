# trust-swarm

Participant storage, routed discovery, paid delivery, renewal and retention settlement.

A household signs an offer, accepts an inventory and grants delivery separately. The [tracker client](src/tracker.rs) locates candidates. [`Download`](src/download.rs) records attempts and spending. `reconcile` retries saved evidence without ordering more blocks. [Run a paid recovery](../../docs/architecture/cas-swarm-walkthrough.md#paid-recovery-with-the-publisher-offline).

Run `cargo check -p trust-swarm --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
