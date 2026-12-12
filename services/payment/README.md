# trust-payment

The custodian's credit ledger, holds, spending limits and posting receipts.

Open `Payment::at` in the custodian's private home. Reserve against a particular obligation, then post the clearer's signed instruction. `rebuild` compares the projection with full replay.

Run `cargo check -p trust-payment --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Workspace guide](../../docs/architecture/workspace.md)
