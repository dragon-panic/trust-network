# trust-arbitration

The signed disposition for an individual disputed reservation.

Call `decide` with the arbiter wallet, dispute ID, reservation reference and a decision on whether posting may proceed. [Payment](../payment) checks the signer and matching hold in `resolve`. The arbiter keeps no journal here.

Run `cargo check -p trust-arbitration --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
