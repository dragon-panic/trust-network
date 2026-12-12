# trust-metrics

Opt-in experiment counters and the shared paced ciphertext queue.

Set `KERUX_COUNTERS` to an experiment log for counts and durations. `KERUX_EXPERIMENT_LINK` points at the trial's rate and queue file. Leave both unset for ordinary calls.

Run `cargo check -p trust-metrics --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/applications/kerux_operators.feature) · [Workspace guide](../../docs/architecture/workspace.md)
