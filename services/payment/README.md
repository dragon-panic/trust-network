# trust-payment

The custodian's credit ledger, holds, spending limits and posting receipts.

Open `Payment::at` in the custodian’s private home. Reserve against an obligation and post the clearer’s signed instruction once. With 120 reserved and 90 earned, posting pays 90 and releases 30. [Spending limits](src/budget.rs) apply across sessions. `rebuild` checks the projection against full replay.

Run `cargo check -p trust-payment --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
