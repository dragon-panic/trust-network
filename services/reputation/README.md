# trust-reputation

The consumer's choice of witnesses for a portable reference.

Pass a pickup receipt and the consumer’s chosen witnesses to `reputation_reference`. An unlisted issuer yields `None`. For a listed issuer the signature must verify before the function returns the signed receipt.

Run `cargo check -p trust-reputation --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/cooperation.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
