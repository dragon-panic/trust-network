# trust-client

Public role pins, challenge-bound directory answers and operator routing.

Decode either lab or operator role pins with `Attachment::from_json` using a trusted attachment. For an operator installation, `Authority::from_attachment` also checks the directory issuer against the network role. `Authority::resolve` verifies a fresh [directory answer](../../docs/services/directory.md) without contacting storage. `Authority::locate(id, profile)` selects the exact registration from that answer. `Authority::channel(actor, credential, profile)` checks the pin and opens a circuit to that endpoint. Use `Authority::detailed_service` for a separately pinned IDS descriptor.

Use `Authority::assignments` to [rediscover your collection IDs](../../docs/services/directory.md#rediscover-your-collections) from a wallet and attachment. For [private collections](../../docs/services/identity.md#choose-a-destination-and-combine-results), use `routing::Catalog` for local choices and `Authority::open_collection` to connect to the selected provider. `Authority::snapshots` preserves errors and cursors for each source.

For queued IDS change notices, start a [local subscription](src/launch/subscription.rs) with the approved client, target and snapshot cursor. Keep the reply in the host until `deliver` can run the final handoff. Serialize that handoff with `stop` and stop on context loss. A stop refuses queued replies and returns the last successfully handled cursor. It leaves the service grant intact. The [resource access scenarios](../../features/services/resource_access.feature) exercise both local stop and service withdrawal.

Run `cargo check -p trust-client --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/services/media_operators.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)

For a [personal network](../../docs/applications/tn-node.md), `local_operator::enroll` requests approval with the network as recovery signer. Use `local_operator::assign` for initial placement and open the assigned collection as owner before defining it.

`Authority::locate` checks a signed profile and current route by GUID. Pass the verified service credential to `Authority::open_collection_at` to enforce a pin before connecting to the assigned host.

[Local operator requests](src/local_operator.rs) reach a console over local IPC. A replacement needs its own registration, circuit admission and temporary private lookup during import. Verify the signed handoff and recheck assignment through `Authority::open_collection_at` before relying on a switch.

`Authority::bootstrap` combines an independently verified issuer with a [connection method](../../docs/architecture/transport.md). The runtime can install a pinned network’s local route table with `routed`. Service methods and IDS locators pass through the same selection rules. Unsupported and disallowed methods fail before dialing. Use `Authority::with_delivery` to narrow the operation deadline, required rate and spending limit.

The [invitation client](src/invitation.rs) parses text and links without dialing. Compare fingerprints separately before verification. For a [LAN installation](../../docs/applications/invitations.md#join-over-a-private-lan), use `Installation::attach` for the restricted challenge and save its signed result. `Installation::connect` rechecks the installed evidence and returns a usable authority.

Use [recovery](../../docs/protocols/recovery.md) with a pinned signed endpoint. Keep the exact signed command for retries.
