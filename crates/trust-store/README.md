# trust-store

Locked event streams, atomic file installation and disposable projections.

Implement `Aggregate::apply` for replay. Decide under the stream lock and append one event. Projected aggregates retain a stable name for prefix checks. Preserve numbered event files when rebuilding.

Run `cargo check -p trust-store --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/event_history.feature) · [Workspace guide](../../docs/architecture/workspace.md)
