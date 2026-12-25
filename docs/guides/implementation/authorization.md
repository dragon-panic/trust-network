# 7. Authorization

[Reference implementation](README.md) · [Protocol](../internals/authorization.md) · [Previous · Requests](requests.md) · [Next · Federation](federation.md)

In the [administrator’s exercise](../administration.md#try-it-with-two-personas), Jo can read Friday after Mira takes him off the irrigation roster. If you are writing a client, a single flag called `has_access` puts you in a bind. What should it say?

Start with a verb and an object. Jo can **read Friday**. He cannot **list Mira’s notes**. He used to be able to **open the class channel**. Each decision has its own evidence, and each service checks the evidence it needs when the request arrives.

## What Mira signs

The [`Grant`](../../../crates/trust-protocol/src/authorization.rs) for Friday has schema `authorization/grant/2`. Read its fields in signing order.

| Field | Mira’s decision |
| --- | --- |
| `issuance` | A fresh GUID distinguishing this grant from another with identical terms |
| `network` | Home’s full credential |
| `subject` | `Identity(jo)`, using Jo’s subject GUID on Home |
| `service` | The provider’s GUID |
| `profile` | `ids/2` |
| `scope` | The reference computed by [`Item::scope`](../../../crates/trust-protocol/src/resources.rs) for Friday |
| `rights` | `{"Direct":[{"Query":"Read"}]}` |
| `through` | Last valid Unix second, on the provider’s clock |

The item scope uses a reference of kind `IdsItem`. Its digest covers the compact JSON array `["ids/item/1",subject,collection,key]` with the three identifiers encoded as byte arrays. Monday has a different scope. A correction to Friday has the same scope, so Jo can read it while the grant lasts. The [network credential](../../decisions/0089-network-grants.md) keeps a provider serving two communities from mistaking one Jo for the other.

Mira delivers the signed grant to the IDS. Its [access check](../../../services/identity/src/collections/access.rs) requires the operation and scope to fit any circuit limit first. Even Mira can fail that test. Then it accepts the owner or a live grant matching the caller, scope and operation. A restricted circuit can keep Jo’s program from using rights he acquires while it runs.

## Delegate delivery of a signed edit

Mira wants an assistant to deliver a correction while she is offline. She grants `Submit` for Friday and signs the exact edit in advance. The assistant opens a circuit under their own key. In the [IDS submission handler](../../../services/identity/src/collections.rs), follow `Request::Submit` through two checks.

1. `Record::verify` compares the signer with the recognized owner and checks the proposed record. A replacement signed only by the assistant fails here.
2. Inside the collection decision, `state.access.submit` checks the caller’s authority. A genuine edit in the hands of an unauthorized courier fails here, even on a retry.

The assistant can deliver Mira’s words without gaining the power to write new ones. To see the distinction, run the [resource access scenarios](../../../features/services/resource_access.feature) and find “Permission to submit an edit cannot sign it for Mira”.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/resource_access.feature
```

## Give the job to whoever is on duty

Mira also runs a publication at the **Collection service**. This service supports group grants. She wants Jo to submit editions while he belongs to Editors. She wants him to keep reading after he leaves. She sets the publication to require reading grants and signs two grants under `collection/1`.

```text
MembersOf(Editors, Direct) ── Editor version 1 ──┬── Command    PublishEdition
                                                 └── Subscribe  EditionPublished

Identity(Jo) ─────────────────────────────────────── Query      GetEdition
```

The first grant embeds the signed [role definition](../../../tests/acceptance/authorization.rs). Editing a role named Editor next month leaves this grant unchanged. `Identity(Editors)` would authorize the group’s own credential. Here Jo acts under his own key and Mira still signs each edition.

Look at [`Collection::authorization`](../../../services/collection/src/lib.rs). It returns a function. Why defer the final decision?

1. A direct right can suffice. Jo’s query need never disclose his reading habits to the roster provider.
2. Otherwise the service takes a snapshot of matching grants, releases the publication lock and asks each relevant [group provider](../../../services/identity/src/group.rs) about Jo at most once. An unavailable roster supplies no authority. A positive answer qualifies specific grant digests for this request.
3. While the service was waiting, Mira might have withdrawn a grant. The returned function checks the qualifying digests and deadlines again against the state used to commit the edition or deliver the results.

This avoids holding a lock across an external call. It also leaves a boundary between two decisions. Removal stops subsequent membership checks. A request that already passed its check can finish. The roster provider learns who was checked and when.

## Withdraw one right

Mira signs `Revoke { grant }` with the digest of the signed grant. She must [deliver the withdrawal](../../decisions/0007-service-revocation.md) to the service that honors the grant. Filing a copy in her own IDS leaves the publication service unaware. Once the publication service records the withdrawal, submitting the old grant again cannot restore access. A fresh issuance has a different digest.

Run the [authorization scenarios](../../../features/services/authorization.feature) after [offline setup](README.md#follow-fridays-note).

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/authorization.feature
```

Watch the final scenario keep Jo connected through an outage, removal and readmission. His separate reading circuit keeps working. Readmission makes the existing editor grant useful again. Withdrawing that grant stops publication even while he belongs to Editors. The two changes answer different questions about tomorrow’s shift.
