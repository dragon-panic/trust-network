# trust-archive

A host's ciphertext inventory, capacity, time limits and delivery debits.

Use `Archive::provision` to set capacity for an owner and `retain` to store a ciphertext parcel. The owner grants retrieval and audit separately. A dispatch commits its debit before the reply, so a lost reply can exhaust the allowance. The [inventory example](../../docs/services/archive.md#audit-a-selected-inventory) uses `AuditBlock` for a separate auditor. See the [Archive service](../../docs/services/archive.md).

Run `cargo check -p trust-archive --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/archive.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
