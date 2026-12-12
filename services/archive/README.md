# trust-archive

A host's ciphertext inventory, capacity, time limits and delivery debits.

Use `Archive::provision` to set capacity for an owner and `retain` to store a ciphertext parcel. The owner grants retrieval and audit separately. A dispatch commits its debit before the reply, so a lost reply can exhaust the allowance. See the [archive read profile](../../docs/protocols/archive-read-profile.md).

Run `cargo check -p trust-archive --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
