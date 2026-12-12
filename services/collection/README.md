# trust-collection

The owner's sequence of signed editions and attached inspection references.

`Collection::publish` checks the next revision and previous root. `attach` requires both the expected head revision and a result for that root. A subscriber calls `since` with its last observed revision to receive subsequent editions.

Run `cargo check -p trust-collection --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/production.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
