# trust-file-inspection

The file inspection provider accepts bounded orders and signs results. Its operator role is `runner`. The journal remains under the signing identity’s `function` directory.

In the [`file-inspection/1` vocabulary](../../docs/protocols/authorization.md), `AcceptOrder` is a command scoped to a collection. The runner requires a signed purchase grant and checks its delegate credential, input restrictions, price ceiling and remaining budget. Withdrawal stops new purchases under that grant when recorded at the runner.

Use `Function::offer`, record a grant and accept the delegate’s signed request. `execute` checks the pinned input and signs its byte count, digest and eligible KiB rounded up. `collect` requires the named collector’s credential and an unexpired pickup term.

Run `cargo check -p trust-file-inspection --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/orders.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
