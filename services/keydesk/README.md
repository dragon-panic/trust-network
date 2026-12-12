# trust-keydesk

Entrusted encrypted-object shares and withdrawals for individual membership grants.

Use `KeyDesk::deposit` as the publisher. `issue` checks the caller, membership, expiry and withdrawals before releasing the private share. `withdraw` stops fresh issuance and returns a [signed receipt](../../docs/protocols/authorization.md#deliver-a-withdrawal) for that membership. A reader who already has the key can use cached ciphertext. The [archive](../archive) controls further delivery.

Run `cargo check -p trust-keydesk --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/screening.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
