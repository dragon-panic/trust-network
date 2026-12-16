# trust-payment-contracts

Funding terms, clearing instructions and posting receipts.

`Funding::for_offer` derives the reservation limit and deadline from the signed terms. The [clearer](../../services/clearing) signs an `Instruction` referring to the reservation. The [custodian](../../services/payment) signs a `Posting` referring to that instruction and recording both the amount paid and the surplus released.

A payer can bind a lifetime `Limit` to a purpose and verify signed `Usage` and `Lines` against that account. Each line identifies the reservation and its disposition. The [Archive client](../trust-archive-client/src/paid.rs) checks the payer, purpose and reference before returning the statement.

Run `cargo check -p trust-payment-contracts --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
