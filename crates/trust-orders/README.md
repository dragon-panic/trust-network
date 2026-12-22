# trust-orders

Order identifiers, offers, delegated grants, acceptance and completion evidence.

An `OrderId` pairs the production with a saved request reference. Pass the signed offer, grant, delegate acceptance and [runner](../../services/file-inspection) record to `historical_authority` with the runner and owner credentials. Valid signatures without the runner’s record yield `Undetermined`. The runner enforces the grant budget across orders.

Run `cargo check -p trust-orders --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/orders.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
