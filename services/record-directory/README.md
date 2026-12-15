# trust-record-directory

The [record directory](../../docs/services/record-directory.md) implements `directory/1` for local and peered providers. The operator runs `tn-node directory` with a separate home. Each key has a journal of signed versions. The provider resolves its own peer lookups. Callers use the [SDK](../../crates/trust-client/src/directory.rs) and need no routing table.

Use `cargo test -p trust-record-directory --locked --offline` for the storage checks.
