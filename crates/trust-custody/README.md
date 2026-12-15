# trust-custody

Signed provider terms, custody agreements and upload receipts.

Pass 1 to 4,096 entries to `inventory` in strictly increasing address order. Each stored block must be 4 KiB or 256 KiB. The digest covers the count and addresses. The function returns the byte total separately. The [household](../../capabilities/swarm/src/custody.rs) signs the receipt after checking the stored blocks.

Run `cargo check -p trust-custody --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/cas_swarm.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
