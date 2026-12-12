# trust-bench

The screening journal and signed-batch cost driver.

Run `cargo run --locked --release -p trust-bench --example screening_cost` from the repository root. Standard output is CSV with medians for five fresh journals per block size and position count. Each batch includes an order and two signed reports. Compare with the [sample CSV](../../experiments/network/screening-cost.csv) and [measurement notes](../../docs/experiments/kerux-experiments.md#cost-of-signed-evidence).

Run `cargo check -p trust-bench --all-targets` from the workspace root.

[Source](src/screening_cost.rs) · [Scenarios](../../features/services/screening.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
