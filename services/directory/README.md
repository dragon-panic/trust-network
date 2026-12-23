# trust-directory

The Identity Resolution Service (IRS) recognizes signing credentials, resolves [signed service registrations](../../features/network/service_registration.feature) and assigns collections to storage providers. It can resolve or rotate a key with every storage provider offline.

Attach with `Directory::attach` using the network credential. `register` accepts a signed application with optional descriptor placement, `register_service` records one signed profile change, `change` verifies the two signatures over a credential change and `answer` signs a fresh lookup. Each subject has one event stream. Peer recognition of a key and recognition of a collection assignment are independent. The [directory guide](../../docs/services/directory.md) covers enrollment, outages, recovery and historical evidence.

Use `answer_for` with the authenticated caller for private queries. [Two calendars](../../docs/services/directory.md#route-two-private-calendars) illustrate the separate effects of lookup access, placement conflict and key rotation.

Use `assign` only for the first placement. Use `switch` with [both providers’ signed evidence](../../docs/services/identity.md#move-a-collection-and-reopen-it) for a later move of an ordinary collection. Use [`switch_contributions`](../../docs/protocols/contribution-transfer.md) for a frozen contribution log.

Run `cargo check -p trust-directory --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/key_recognition.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

[Scoped recognition](../../docs/applications/federation.md) uses `preview_offer`, `offer` and `consider` to exchange one local decision and record the recipient's signed response.
