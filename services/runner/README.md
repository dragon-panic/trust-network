# trust-runner

The function provider's grants, order decisions and inspection results.

Start with `Function::offer`, record the authorized grant and accept the order before executing it. `collect` returns the signed result to the named party.

Run `cargo check -p trust-runner --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/orders.feature) · [Workspace guide](../../docs/architecture/workspace.md)
