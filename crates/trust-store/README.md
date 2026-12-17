# trust-store

Locked event streams, atomic file installation and disposable projections.

Implement `Aggregate::apply` for deterministic replay. `Stream::decide` holds the write lock and appends at most one event. `project` folds the full journal under a shared lock. A gap in the numbered JSON files fails the read.

Payment and household custody opt into [projections](src/projection.rs). A missing or invalid cache falls back to the journal. Set `KERUX_REPLAY=1` to bypass the cache. `rebuild` checks current state against full replay and refreshes a nonempty stream’s cache. Preserve the numbered files.

For repeated stock checks, `snapshot` shares an in-memory view while the journal prefix stays identical. Each access checks the sequence and file identities under the stream lock. `stage` holds the exclusive lock for temporary uploads without appending an event. `KERUX_REPLAY=1` also bypasses this view.

Run `cargo check -p trust-store --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/event_history.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
