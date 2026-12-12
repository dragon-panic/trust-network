# trust-runner

The function provider's grants, order decisions and inspection results.

Use `Function::offer`, record a grant and accept the delegate’s signed request. `execute` checks the pinned input and signs its byte count, digest and eligible KiB rounded up. `collect` requires the named collector’s credential and an unexpired pickup term.

Run `cargo check -p trust-runner --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/orders.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
