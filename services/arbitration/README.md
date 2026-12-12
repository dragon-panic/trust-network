# trust-arbitration

The signed disposition for an individual disputed reservation.

The selected arbiter calls `decide` with the dispute ID and signed funding reference. Payment checks the issuer and the matching hold before resolving it. There is no separate arbitration journal in this profile.

Run `cargo check -p trust-arbitration --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/accounts.feature) · [Workspace guide](../../docs/architecture/workspace.md)
