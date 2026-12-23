# trust-store

Locked event streams, atomic file installation and disposable projections.

Implement `Aggregate::apply` for deterministic replay. `Stream::decide` holds the write lock and appends at most one event. `project` folds the committed journal under a shared lock. A gap in the committed sequence of numbered JSON files fails the read.

Payment and household custody opt into [projections](src/projection.rs). A missing or invalid cache falls back to the journal. Set `TN_REPLAY=1` to bypass the cache. `rebuild` checks current state against full replay and refreshes a nonempty stream’s cache. Preserve the numbered files.

For repeated stock checks, `snapshot` shares an in-memory view while the journal prefix stays identical. Each access checks the sequence and file identities under the stream lock. `stage` holds the exclusive lock for temporary uploads without appending an event. `TN_REPLAY=1` also bypasses this view.

## Replace a journal with a checkpoint

Use [`Stream::compact`](src/journal.rs) only when the domain permits discarding the entire previous journal and `Aggregate::PROJECT` is false. The callback sees current state under the decision lock. It supplies one event that must replay from the default state. The store serializes that event and checks replay before publishing it. The domain must verify the cutoff and preserve its logical position, retry evidence and any other facts it still needs. The next `decide` sees physical revision one. A `project` reader sees the checkpoint followed by subsequent events.

Back up the directory under the stream lock, including the hidden `.journal` file. This 48-byte record identifies the first and last committed files and checksums those bounds. Once compaction starts, the store syncs each new event and its directory before replacing `.journal` by atomic rename. It syncs the directory again before deleting the old files. The checkpoint skips one file number so that losing the bounds leaves a detectable gap. Recovery requires the entire committed range, including the last append. The store cannot detect rollback of a whole directory.

Allow room for the old journal, one new event, a pending bounds record and filesystem overhead. Reads ignore interrupted writes and retired files. The next `decide` or `compact` resumes cleanup before preparing another event. A late I/O error can follow publication, so read the state before retrying. To bound storage, limit the size of the checkpoint and the events between compactions. Unlinking files leaves existing in-memory views and external copies untouched.

Run `cargo check -p trust-store --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/event_history.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
