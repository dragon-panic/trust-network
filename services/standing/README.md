# trust-standing

A delegate's standing instruction to accept eligible work on publication.

Call `StandingInspection::on_release` with the signed edition and offer. The runner enforces the aggregate grant budget across accepted orders.

Run `cargo check -p trust-standing --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/production.feature) · [Workspace guide](../../docs/architecture/workspace.md)
