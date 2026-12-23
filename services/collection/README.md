# trust-collection

The owner's sequence of signed editions and attached inspection references.

The [`collection/1` profile](../../docs/protocols/authorization.md) accepts signed grants and withdrawals from the owner. Only the owner can administer permissions. `Collection::revoke` commits the owner's withdrawal and returns the [service's signed receipt](../../docs/protocols/authorization.md#deliver-a-withdrawal).

On a restricted circuit, each operation must also match a permission and the exact `Collection` ID in the accepted limit. This applies to owners, admitted readers and retries. For example, a subscription to `EditionPublished` returns signed editions under `collection/release/1`. A separate `GetEdition` grant cannot add that query to a subscription-only circuit.

The owner calls `set_read_access(caller, operation, ReadAccess::Granted)` to require permission for each query and subscription. The default `Admitted` allows both for admitted callers. Choose a fresh operation ID for each decision. Save it with the target and mode before dispatch if a retry must survive restart. Reuse it to recover the original `ReadAccessReceipt` over an authenticated circuit. The revision counts mode changes from zero. Confirming the current mode records a decision at the same revision. Reusing an ID for another mode conflicts.

A delegate may submit an owner-signed edition under `PublishEdition`. For a new edition, `Collection::publish` checks the next revision and previous root. A new `attach` requires the expected head revision and a runner-signed completion for that root. Repeating the same signed edition or the same revision and completion reference succeeds even after a later publication. Neither retry changes the head or adds an event.

A subscriber calls `since` with its last observed edition revision. The service checks permission on each call, including retries on an open circuit. Decisions remain available for the life of the collection journal. [Delegation, withdrawal and retry scenarios](../../features/services/authorization.feature)

Run `cargo check -p trust-collection --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/production.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
