# trust-insurance

The insurer's decision on an assessment under a capped policy.

`assess_loss` verifies the insurer’s policy and the named assessor’s loss for the same reservation. It signs an indemnity for the smaller of the loss and the cap. The function leaves account balances unchanged.

Run `cargo check -p trust-insurance --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/cooperation.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
