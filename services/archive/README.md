# trust-archive

A host's ciphertext inventory, capacity, time limits and delivery debits.

Use `Archive::retain` for a provisioned owner. Dispatch checks the reader, purpose and allowance before returning bytes. The operator can recover signed dispatch reports from the journal.

Run `cargo check -p trust-archive --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Workspace guide](../../docs/architecture/workspace.md)
