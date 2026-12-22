# trust-keydesk

Entrusted encrypted-object shares and withdrawals for individual membership grants.

Use `KeyDesk::deposit` as the publisher. `issue` checks the caller, membership, expiry and withdrawals before releasing the private share. `withdraw` stops fresh issuance and returns a [signed receipt](../../docs/protocols/authorization.md#deliver-a-withdrawal) for that membership. A reader who already has the key can use cached ciphertext. The [archive](../archive) controls further delivery.

For a changing audience, [community::Desk](src/community.rs) orders signed seat replacements and editorial releases independently of purchases. It verifies the live item grant through the assigned IDS at each opening. [Operate a desk](../../docs/applications/communities.md) or read the [decision](../../docs/decisions/0069-community-access.md).

Run `cargo check -p trust-keydesk --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/screening.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
