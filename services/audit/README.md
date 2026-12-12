# trust-audit

An auditor's sampled observations about a signed ciphertext inventory.

Pass the selected archive credential and signed inventory to `sample_inventory` with a sample count, deadline, fetch function and clock. The auditor signs each sample’s outcome in one report. A late reply counts as late even when its digest matches. Keep the inventory with the report. [Run the inventory-only audit](../../applications/trust-share/README.md#audit-without-the-private-ticket) with the auditor’s own wallet and an independent allowance.

Run `cargo check -p trust-audit --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
