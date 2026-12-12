# trust-collection

The owner's sequence of signed editions and attached inspection references.

Use `Collection::publish` to advance the sequence. A reader resumes with `since` and a last observed revision. Existing roots continue to name the original bytes.

Run `cargo check -p trust-collection --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/production.feature) · [Workspace guide](../../docs/architecture/workspace.md)
