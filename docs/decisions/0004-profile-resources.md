# 0004. Give identities a common way to store, query and subscribe to typed resources

Accepted on 2026-12-12.

[ADR 0032](0032-ids-stream-references.md) revises the IDS record and delivery contract. [ADR 0031](0031-stream-shares.md) replaces the Archive operations used in the inventory example. The [profile guide](../protocols/service-profiles.md) lists the current versions.

Mira lets a film society app read her watchlist and follow changes. She lets a player open one entry. Neither needs her other records. If she switches players, the new player should understand the same entry. If she withdraws the society's subscription, its next poll should fail even on an open circuit.

The original [Identity Data Service (IDS)](../../services/identity/src/lib.rs) associated credentials and kept one current signed descriptor per identity. Publishing a [route](../../services/service-host/src/directory_host.rs) could replace a profile description. Applications arranged their own storage. Our [permission vocabularies](../protocols/service-profiles.md) identified the target of an operation but said little about the items applications can exchange.

## Decisions

### Use one IDS interface across providers

Give each identity a place for typed resources through the [IDS interface](../design/trust-network-design.md#infrastructure-service-profiles). This works for a person, a service or a cooperative. A service could keep several profile advertisements alongside its route. A cooperative could keep a calendar. Each application can work with the collections its caller is authorized to use.

Define common storage operations directly in the IDS profile. [Pre-release changes](0006-pre-release-compatibility.md) can replace the current `ids/1` contract in one step. Each provider decides which collections it will host and how much storage it will offer.

A single provider can serve every collection. The [IRS profile](0005-collection-resolution.md) lets Mira use multiple IDS providers while the network directory maintains her recognized public signing key. All providers implement the same resource profile. Sharing an interface alone gives Mira no confidentiality from the operator.

### Separate what an operation concerns from what it exchanges

A **resource** is what a service operation concerns. Within a [network's recognition context](../design/trust-network-design.md#identity-scope-federation-and-conflict), the service GUID, canonical profile name and exact [scope](../../crates/trust-protocol/src/authorization.rs) identify a permission target. A calculator can have service scope without storing anything. A collection GUID can name a target without registering the collection as an identity.

An **IDS record** is a claim signed by the identity under which the resource is stored. This uses the [existing claim model](../design/trust-network-design.md#minimal-ontology). A record can hold an application value, an original signed claim or a typed reference.

| Property | Rule |
| --- | --- |
| Address | Resolve the identity GUID in the chosen network, then select a collection and record key. Keep host and application names out of the key. |
| Schema | Each collection declares the versioned schemas it accepts. Each record identifies its schema. Define fields, encoding, constraints and reference rules independently of any one application. |
| Revision | A stable address selects the current value. Pin a particular value by digest when exact contents matter. A digest alone cannot ensure continued availability. |
| Authority | The identity signs each revision. The collection defines who may submit it, administer access and read or follow records. |

### Verify the identity's signature on every resource

For the resource profile, use a [signed statement](../../crates/trust-crypto/src/lib.rs) whose issuer identifies the owning identity. Bind the collection, record key, schema, revision and value or exact value digest in the signed body. Represent removal with a signed revision. Keep the host out of the statement so the same record can move between providers.

The IDS checks the signature at admission. Readers independently verify every record they use, including those obtained through queries and subscriptions. Check the requested identity and address against the signed statement and use a credential recognized under the network's [continuity rules](../design/trust-network-design.md#identity-authority-and-continuity). A change notification can prompt a fetch. A valid old signature alone cannot establish which revision is current.

If Mira saves an archive receipt, she signs the record containing or referencing the archive's original signed receipt. Mira's signature establishes which receipt she filed. The archive's signature establishes what it agreed to retain.

For example, a watchlist entry uses the schema `media/watchlist-entry/1`. Its value contains the schema and reference of a publisher-signed [Kerux edition](../../capabilities/media-delivery/src/lib.rs) and an optional note. Editing the note advances the entry's revision. The pinned edition stays the same. Playing it still requires the edition and a valid pass. A saved position is a viewer preference, distinct from the player's [local record of bytes written](../../capabilities/webm/src/progress.rs).

### Give every collection a permissioned query and change interface

Use the [existing interaction patterns](../protocols/authorization.md). Start private. Name the operations and exact item or collection scopes in the new profile. An item grant never implies a collection grant.

| Pattern | Behavior to standardize |
| --- | --- |
| Query | Read one addressed item. Separately authorize listing a collection, filtering by schema and using declared indexes. Bound pages. Apply access rules before disclosing names, counts or values. |
| Subscribe | Follow one item or an authorized collection. Return a cursor with the initial authorized view. For a caller allowed only notifications, start at the current cursor without returning records. Resume for ordered changes, including removals. Require a fresh start if the cursor has expired. |
| Command | Allow creation, conditional replacement and removal for ordinary records. Check the expected revision and reject stale updates, including delayed writes after removal. Reserve protected changes for the owning authority's commands. |

Declare the subscription event schema. A change notice can carry the address, revision and change kind. Reading the body requires its own authority. Check access against the same snapshot as each page or poll, as [Collection](../../services/collection/src/lib.rs) does. After withdrawal the next poll using only that grant fails. An earlier reply can still arrive. Keep [provider journals private](0002-ddd-cqrs-event-sourcing.md).

Give each app a distinct delegate identity under the [grant rules](0003-authorization-intent.md). A delegate can prepare an edit and submit it after Mira's signer approves the revision. A grant to submit records cannot substitute for Mira's signature. Giving both apps Mira's wallet would make them indistinguishable to the service.

### Extend a resource without changing its original record

Mira shares a photograph with Jo. He can display it using `media/photo/1`. Mira keeps its location private. Jo can save his own review without asking Mira to edit or sign her photograph.

By default, give each extension its own typed record. Its signed body includes a target address, the expected target schema and, for an exact revision, the digest of the signed target record. The extension schema specifies which form it accepts.

| Example extension | Target | Effect of a new photo revision |
| --- | --- | --- |
| `photography/development/1` | Exact signed revision | Apply crop and exposure settings only to the matching revision. |
| `reviews/rating/1` | Stable photo address | Keep the rating with the photograph while its schema remains compatible. |

Mira signs her adjustments. Jo signs his rating under his own identity. The rating expresses Jo's opinion alone. Verify the photo and each extension independently before combining them. A link confers no access in either direction. Each extension has its own permissions, revisions and subscriptions. Its collection determines [where it is stored](0005-collection-resolution.md#resolve-linked-extensions-independently). Removing the photo leaves independently held records intact. Never reuse a deleted address for an unrelated resource.

Allow **inline extensions** only where the base schema explicitly reserves a field for them and the signer, audience and lifetime are identical. Key entries by namespaced, versioned schema identifiers. Include them in the base signature. An editor that cannot preserve an unfamiliar entry must decline the rewrite. Optional extensions may add information but cannot change the meaning of the base schema or weaken its validation or permissions.

### Keep the decision with the authority that can make it

| Stored resource | What a successful change means |
| --- | --- |
| Watchlist entry | An authorized update changes Mira's watchlist. |
| Copy of a credential | The network's credential authority recognizes key changes. Saving a copy has no effect on authentication. |
| Service advertisement | A service can publish or withdraw an offer to implement a profile. This leaves existing agreements intact. [Discovery](../../services/discovery) separately handles searches across providers. |
| Signed grant or withdrawal | A stored copy is evidence. The relying service determines acceptance and the effective cutoff. Deleting a copy cannot revoke a grant. |
| [Archive receipt](../../crates/trust-archive-contracts/src/lib.rs) | Mira can authorize an auditor to retrieve the receipt. The archive still decides whether the auditor may spend an [audit allowance](../services/archive.md#authority-and-ordering). |

Keep credential bootstrap independent of the resource being verified. The [directory trial](../services/directory.md) tests direct key recognition at the IRS under [ADR 0005](0005-collection-resolution.md#distinguish-key-recognition-from-recovery).

### Let applications offer actions on typed items

Include resource definitions in the signed service profile. Specify how to derive each resource key and which schemas each operation accepts and returns. The [printer example](../../tests/integration/authorization.rs) shows why key derivation matters. Hashing the eleven bytes of `first proof` and hashing the quoted JSON string produce different, well-formed keys. The [printer profile](../protocols/service-profiles.md) specifies the input on the resource definition.

```json
{
  "resource": { "Reference": "Proof" },
  "key": { "sha256/raw-bytes/1": { "input_schema": "printer/proof-bytes/1" } }
}
```

For this example the schema denotes the original bytes without wrapping or re-encoding. For structured inputs specify the field order and whether the signature is included. Validate the definitions against the operations and declared subscription events. Use distinct profile versions for different meanings. A provider can implement just the current version.

The [profile catalog](../../crates/trust-protocol/src/profiles.rs) illustrates why an operation's scope alone cannot identify compatible actions.

| Operation | Scope kind | Selected input | Result |
| --- | --- | --- | --- |
| `content-archive/1` · `Inventory` | Root | Root address | Signed `cas/retention/1` |
| `audit/1` · `SampleInventory` | Inventory | Signed `cas/retention/1` | Signed `cas/audit-sample/1` |

Match compatible handlers locally before disclosing the item. The [file-sharing command](../../tools/trust-share/src/sharing.rs) loads a private ticket containing the decryption key. An independent [audit client](../../services/audit/src/lib.rs) can receive just the selected inventory. It still needs a recognized host, sample count, deadline and authorized access to ciphertext. An application can offer an action that coordinates several operations. Each service checks its own terms.

An app can declare required inputs, optional extensions and outputs alongside the permission vocabulary. For example, the photography profile declares this operation.

```json
{
  "permission": { "Command": "Develop" },
  "resource": { "Reference": "Photo" },
  "event_schema": null,
  "requires": ["media/photo/1"],
  "optional": ["photography/development/1"],
  "produces": ["photography/development/1"]
}
```

Offer the action for a compatible photo even when no adjustments are available. Pass only selected, authorized inputs. If several recipes match, let the user choose. Absent a usable recipe, start from the photo. If a required input is unavailable, the action cannot proceed. Saving the result still requires write authority and the identity's signature.

## Consequences

Applications can share data while competing on what they do with it. Apple's [App Entities](https://developer.apple.com/documentation/appintents/appentity) and Android's [intent filters](https://developer.android.com/guide/components/intents-filters) illustrate complementary pieces of that interaction. AT Protocol's [Lexicon](https://atproto.com/specs/lexicon) describes both operations and records. [Standard.site](https://standard.site/docs/introduction/) shows how [independent publishing tools](https://standard.site/docs/implementations/) can adopt a common vocabulary.

Apple's [PhotoKit](https://developer.apple.com/documentation/photokit/editing-asset-content) illustrates how a photo remains usable when an editor cannot interpret the last adjustments. Separate records also avoid the [risk of losing unfamiliar fields during a rewrite](https://atproto.com/specs/lexicon#usage-and-implementation-guidelines). The cost is an extra lookup and the possibility that the target or extension is unavailable.

The IDS operator gains visibility into more of a person's life. Indexes, retained changes and subscriptions also cost capacity. Providers should declare supported schemas, query limits, retention and prices. Credential lookups must still work when application storage is full.

Borrow the distinction between [record addresses and exact versions](https://atproto.com/specs/at-uri-scheme). As the [AT Protocol migration guide](https://atproto.com/guides/account-migration) illustrates, exporting records can leave media and preferences elsewhere. Specify export coverage. A restored watchlist can still point to an unavailable film. A grant bound to the former IDS cannot authorize the replacement.

### Adoption evidence

Adopt the common record, permission, query and change contracts and the rules for independent extensions. The [Rust and Python vectors](../../tests/integration/identity_resources.rs) agree on the signed bytes, references and scopes. A [separate client](../../features/services/resource_access.feature) could open one Kerux entry. It could neither enumerate the list nor sign for Mira. Withdrawal stopped a live subscription and preserved a separate read grant. Filing evidence as an ordinary value conferred no authority.

The [action tests](../../features/applications/resource_actions.feature) exercised both signatures on the inventory, a separate audit allowance, stable ratings, exact recipes and editors that preserve or decline unknown inline fields. The [handoff tests](../../features/network/collection_exit.feature) kept the original signatures and rejected an old grant and a removed pin. These checks justify a shared contract while leaving application semantics with the consumers.

In the [paired trials](../experiments/identity-resources.md), giving another player one read cost four private lookups and roughly 30 KB of framed traffic, with no copy of the collection. The price of this independence includes an explicit visibility decision, an item grant and fresh authorization on each use. Retaining signed history costs space and exposes earlier values to a replacement. Limit each collection’s size and export history only to the owner.
