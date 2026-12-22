# trust-standing

A delegate's standing instruction to accept eligible work on publication.

Call `StandingInspection::on_release` with the owner’s signed edition, the runner’s offer and the current time. The delegate signs acceptance for a matching collection and root within its grant. The [runner](../file-inspection) decides whether the shared budget permits the order.

Run `cargo check -p trust-standing --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/orders.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
