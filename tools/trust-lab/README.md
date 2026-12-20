# trust-lab

Disposable single-machine networks, fixture wallets, bootstrap permissions and initial balances.

Call `Lab::initialize` with a fresh path. Pass `false` for the [calculator](../../applications/calculator) or `true` for the [file and media lab](../../applications/trust-share/README.md#run-a-transfer). The lab stores multiple owners’ wallets under one private home. [Independent operators](../../docs/applications/kerux-operators.md) use separate homes.

Run `cargo check -p trust-lab --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
