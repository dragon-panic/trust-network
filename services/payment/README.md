# trust-payment

The custodian's credit ledger, holds, spending limits and posting receipts.

Open `Payment::at` in the custodian’s private home. Reserve against an obligation and post the clearer’s signed instruction once. With 120 reserved and 90 earned, posting pays 90 and releases 30. [Spending limits](src/budget.rs) apply across sessions. `rebuild` checks the projection against full replay.

## Retry an instruction

The custodian issues credits locally. Keep the operation UUID, owner and amount together before calling `issue`. Two deliveries of one 50-credit instruction add 50 credits. A second UUID adds another 50. The [opening allocation](../../tools/tn-node/src/trade.rs) uses `issue_opening`, which derives one stable ID per owner. Restarting the node can repeat the opening even after a top-up.

A payer or clearer sends `hold` with an operation UUID and the exact reservation terms. A new dispute requires an open reservation within its claim window. A request that joins an active dispute records the same dispute ID. Each caller can recover its own result after a ruling or payment. Check `reservation` to see whether the hold is still active. The [retention clearer](../../capabilities/swarm/src/retention.rs) derives its hold ID from the signed finding it filed before contacting the custodian.

Each command has its own set of operation IDs in the custodian's journal. Successful instructions remain recoverable for the life of the journal. Changing the inputs or the requesting credential conflicts. Refusals leave unused IDs available.

Run `cargo test --locked --offline -p trust-payment --lib` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
