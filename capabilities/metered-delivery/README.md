# trust-metered-delivery

Portable terms, signed batches, delivery reports and lookup evidence.

Use `list_digest` to bind the private ordered addresses to a salt. `Batch::check_list` lets the selected provider check the disclosed list before dispatch.

Run `cargo check -p trust-metered-delivery --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/screening.feature) · [Workspace guide](../../docs/architecture/workspace.md)
