# trust-orders

Order identifiers, offers, delegated grants, acceptance and completion evidence.

Call `historical_authority` with the offer, grant and recorded acceptance to check what the delegate could authorize at the time. The runner keeps the grant budget.

Run `cargo check -p trust-orders --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/orders.feature) · [Workspace guide](../../docs/architecture/workspace.md)
