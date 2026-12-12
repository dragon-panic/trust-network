# trust-calculator

Checked addition, the smallest authorized service example.

Use `trust-share init HOME --calculator-only` then `trust-share calc HOME 19 23`. The `trust-calculator HOME` binary serves one session on standard streams and shares the local handler.

Run `cargo check -p trust-calculator --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Workspace guide](../../docs/architecture/workspace.md)
