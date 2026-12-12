# trust-share

The publisher outbox, recipient tickets, replica routing and receipt verification.

Call `sharing::publish` with a stable ticket path. The reader's `Collect` implementation verifies bytes before signing a pickup. The command-line wrapper lives in `tools/trust-cli`.

Run `cargo check -p trust-share --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/file_sharing.feature) · [Workspace guide](../../docs/architecture/workspace.md)
