# trust-collection

The owner's sequence of signed editions and attached inspection references.

The [`collection/1` profile](../../docs/protocols/authorization.md) accepts signed grants and withdrawals from the owner. The owner uses `set_read_access` with `ReadAccess::Granted` to require permission for each query and subscription. The default `Admitted` allows both for admitted callers. Only the owner can administer permissions. `Collection::revoke` commits the owner's withdrawal and returns the [service's signed receipt](../../docs/protocols/authorization.md#deliver-a-withdrawal).

A delegate may submit an owner-signed edition under `PublishEdition`. `Collection::publish` checks the next revision and previous root. `attach` requires both the expected head revision and a result for that root. A subscriber calls `since` with its last observed revision. The service checks permission on each call, including on an open circuit. [Delegation and withdrawal scenarios](../../features/services/authorization.feature)

Run `cargo check -p trust-collection --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/production.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
