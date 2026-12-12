# trust-keydesk

Entrusted encrypted-object shares and withdrawals for individual membership grants.

Use `KeyDesk::deposit` as the publisher. `issue` checks the caller, grant, expiry and withdrawals before releasing a share. Keep the provider directory private.

Run `cargo check -p trust-keydesk --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/screening.feature) · [Workspace guide](../../docs/architecture/workspace.md)
