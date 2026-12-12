# trust-keydesk

Entrusted encrypted-object shares and withdrawals for individual membership grants.

Use `KeyDesk::deposit` as the publisher. `issue` checks the caller, membership, expiry and withdrawals before releasing the private share. Withdrawal stops fresh issuance. A reader who already has the key can use cached ciphertext. The [archive](../archive) controls further delivery.

Run `cargo check -p trust-keydesk --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/screening.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
