# trust-metrics

Opt-in experiment counters and the shared paced ciphertext queue.

Set `TN_COUNTERS` to a writable log path before starting the process. Each line contains a metric, a category and an integer value. The [purchase experiment](../../experiments/media/cost.py) reads these counters. The [operator launcher](../../tests/media/operators.py) supplies a shared rate and queue file via `TN_EXPERIMENT_LINK` for paced trials. Leave both unset for ordinary calls.

Run `cargo check -p trust-metrics --all-targets` from the workspace root.

[Source](src/lib.rs) · [Paced trial](../../experiments/media/exit.feature) · [Workspace guide](../../docs/architecture/workspace.md)
