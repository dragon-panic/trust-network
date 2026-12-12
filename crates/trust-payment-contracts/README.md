# trust-payment-contracts

Funding terms, clearing instructions and posting receipts.

Use `Funding::for_offer` to derive the maximum reservation. Match the signed posting to the instruction and the original terms. The custodian alone moves the balance.

Run `cargo check -p trust-payment-contracts --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Workspace guide](../../docs/architecture/workspace.md)
