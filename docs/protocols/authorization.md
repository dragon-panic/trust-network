# Authorization in the Trust Protocol

Mira wants Jo to publish an edition she signed and follow subsequent releases. She also gives him a separate right to look up the current edition. When Jo leaves the editing team, Mira withdraws the first grant. His next subscription request fails on the same circuit. He can still look up the edition.

[Run that scenario](../../features/services/authorization.feature) and the [SDK contract tests](../../tests/integration/authorization.rs) from the repository root after [setup](../../README.md#build-and-test-on-linux).

```sh
cargo test --locked --test authorization
cargo test --locked --test spec -- --input features/services/authorization.feature
```

## Who decides

The network admits a circuit between an actor and a service. Authentication establishes who is calling. A signed GRANT expresses what an issuer intends that actor to be free to do. The service decides whose grants it accepts for the resource, whether one is still effective and whether the requested action satisfies its own rules.

Every [service profile](service-profiles.md) declares a permission vocabulary. For example, the collection owner can grant Jo the right to follow releases while keeping the right to publish them.

| Permission in `collection/1` | Scope | Effect and evidence |
| --- | --- | --- |
| Command `PublishEdition` | Collection GUID | Submit the owner's signed edition at the next revision. |
| Command `AttachInspection` | Collection GUID | Attach a verified completion for the expected revision and root. |
| Query `GetEdition` | Collection GUID | Return the current signed edition, if any. |
| Subscribe `EditionPublished` | Collection GUID | Return signed `collection/release/1` records after the supplied revision, in order. |
| Commands `Grant`, `Revoke` and `SetReadAccess` | Collection GUID | Only the owner administers access. These permissions cannot be delegated here. |

The subscription delivers selected releases. The provider keeps its private journal, including inspection and permission decisions. The subscriber gains no authority to publish an event. A receiving service can define a command for submitting externally signed evidence.

Use the [profile catalog](service-profiles.md#reference-vocabularies) to find a canonical profile name. An attachment’s `roles` map locates credentials. A signed role definition groups permissions.

## Signed claims

The [SDK example](../../src/lib.rs) signs a subscription grant, checks it against the collection vocabulary and signs its withdrawal. Run it with `cargo test --locked -p trust-network --doc`.

Use the SDK's [`authorization` module](../../crates/trust-protocol/src/authorization.rs) and [`Signed<T>` envelope](../../crates/trust-crypto/src/lib.rs). The schema participates in the signature. Select the expected type before verifying. The compact JSON signing input is `["trust-internet-lab/1",schema,issuer,body]`. The envelope in field order is `{issuer,body,signature}`. The issuer is a credential `{id,key}`. The signature is Ed25519. A reference is SHA-256 of the compact signed envelope. Encode GUIDs, addresses, keys and signatures as arrays of unsigned bytes of length 16, 32, 32 and 64 respectively.

| Schema | Body fields in signing order |
| --- | --- |
| `authorization/profile/1` | `name, operations` |
| `authorization/role/1` | `profile, name, version, permissions` |
| `authorization/grant/1` | `issuance, subject, service, profile, scope, rights, through` |
| `authorization/revoke/1` | `grant`, the exact signed grant reference |

- A profile name ends with a slash and a positive integer version. Each operation has `permission, resource, event_schema` in that order. A permission is a single tagged value such as `{"Command":"PublishEdition"}`, `{"Query":"GetEdition"}` or `{"Subscribe":"EditionPublished"}`. Match names exactly. Only subscriptions have a nonempty event schema. Encode the other entries with `null`.
- A resource is `"Service"`, `{"Id":"Collection"}` or a typed reference such as `{"Reference":"Root"}`. A grant scope is `"Service"` or includes the exact key, as in `{"Id":["Collection",guid]}` or `{"Reference":["Root",address]}`, where the lowercase placeholders stand for byte arrays. Service scope matches only operations declared for the service itself. A root uses its content address. An order reference uses SHA-256 of the compact JSON `OrderId` with fields `production,reference`.
- `subject` and `service` are GUIDs. `through` is inclusive Unix time in seconds. Use a fresh `issuance` GUID for a new grant and retain the original signed value for retries.
- `rights` is `{"Direct":[permission,...]}` or `{"Role":signedRole}`. One grant has one scope. Its nonempty list must contain distinct permissions supported on that resource. The embedded role carries a positive version and the same issuer and profile as the grant. Changing the role later requires a new grant. Version 1 conveys no implicit right to delegate.

## Apply a grant or withdrawal

Derive the caller from the authenticated circuit, the permission from the selected handler and the resource from the operation. Choose the recognized issuer and vocabulary for that resource independently. `ServiceProfile::verify_grant` checks the signatures, profile, service, exact scope and vocabulary. For a grant accepted and still active in that scope, `Grant::covers` checks the subject, permission and deadline. The service must still decide revocation, ownership, capacity, payment and any other conditions.

[Collection](../../services/collection/src/lib.rs) accepts grants and revocations signed and submitted by its configured owner. A grant follows the subject GUID across accepted key changes. The owner may use `set_read_access` to select `ReadAccess::Granted` before publishing private editions. The default `Admitted` allows any admitted caller to query or subscribe. In either mode the owner retains access and other writers need a grant.

Collection serializes grants, withdrawals and writes in its collection stream. An unknown withdrawal fails. Repeating a recorded withdrawal succeeds without another event. Replaying a withdrawn grant fails. Another grant for the same permission survives. Each query and cursor poll uses the same snapshot for authorization and content. A withdrawal applies to subsequent snapshots, including requests on open circuits. An earlier reply can still arrive. Revocation cannot recover copies already delivered.

The [runner](../../services/runner) interprets `AcceptOrder` under a specialized signed purchase grant. It binds a delegate credential, verifies the offer and enforces per-order and cumulative limits when recording acceptance. Revocation leaves earlier accepted orders intact. The [archive](../services/archive.md) treats `ReadBlock` as a command because it debits bytes. It recognizes the inventory owner's delivery authorization for a particular reader, root and purpose. Both services retain their existing input formats. Sending a generic grant alone cannot spend credits or retrieve ciphertext.
