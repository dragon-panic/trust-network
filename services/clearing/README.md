# trust-clearing

The clearinghouse's earnings decisions and portable inspection receipts.

Check an `Evidence` bundle against the selected `Parties`. `Clearinghouse::assess` produces a calculation and posting instruction. Give the custodian the instruction and retain the calculation.

Run `cargo check -p trust-clearing --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Workspace guide](../../docs/architecture/workspace.md)
