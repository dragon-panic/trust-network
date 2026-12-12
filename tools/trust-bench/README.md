# trust-bench

The screening journal and signed-batch cost driver.

Run `cargo run --release --example screening_cost`. The CSV gives medians for five fresh journals per size. Preserve earlier measurements when comparing machines.

Run `cargo check -p trust-bench --all-targets` from the workspace root.

[Source](src/screening_cost.rs) · [Scenarios](../../features/services/screening.feature) · [Workspace guide](../../docs/architecture/workspace.md)
