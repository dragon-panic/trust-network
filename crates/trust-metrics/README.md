# trust-metrics

Opt-in experiment counters and the shared paced ciphertext queue.

Set `KERUX_COUNTERS` to a writable log path before starting the process. Each line contains a metric, a category and an integer value. The [purchase experiment](../../experiments/kerux/kerux-cost.py) reads these counters. The [operator launcher](../../experiments/kerux/kerux_operators.py) supplies a shared rate and queue file via `KERUX_EXPERIMENT_LINK` for paced trials. Leave both unset for ordinary calls.

Run `cargo check -p trust-metrics --all-targets` from the workspace root.

[Source](src/lib.rs) · [Paced trial](../../experiments/kerux/kerux-exit.feature) · [Workspace guide](../../docs/architecture/workspace.md)
