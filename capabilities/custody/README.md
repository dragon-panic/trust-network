# trust-custody

Signed provider terms, custody agreements and upload receipts.

Use `inventory` to validate the ordered distinct block list and compute its digest and stored byte count. A host signs the receipt after accepting custody.

Run `cargo check -p trust-custody --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Workspace guide](../../docs/architecture/workspace.md)
