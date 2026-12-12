# trust-metered-delivery

Portable terms, signed batches, delivery reports and lookup evidence.

`list_digest` commits to a salted, ordered list of private addresses. The selected host checks the disclosed list with `Batch::check_list` before dispatch. The [metering service](../../services/metering) matches reports by request and position without receiving the list.

Run `cargo check -p trust-metered-delivery --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/screening.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
