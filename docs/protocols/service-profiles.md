# Service profiles in the Trust Protocol

Jo requests a block of a film. The host sends it, but the connection drops before the reply reaches Jo. Can he ask again? Will he spend his remaining allowance twice?

A **service profile** tells independent clients and providers what an operation means, what changes when it succeeds and how to tell what happened. The [Archive service](../services/archive.md) records the dispatch before sending bytes. Retrying the same order and quote recovers that evidence. The [payment service](../../services/payment) returns the original receipt when it receives the same posting instruction twice. A client needs to know which retry rule applies before it sends the first request.

The Trust Protocol gives profiles a common way to name permissions and scopes. Each profile specifies the behavior of its own operations. The [infrastructure profiles](../design/trust-network-design.md#infrastructure-service-profiles) cover identity resolution, identity data and circuits. Applications choose the additional services they use.

## Identify the service and the agreement

The [permission inventory](permission-inventory.md) identifies who enforces each registered profile. Two are local. `application-runtime/1` binds an admitted release and its live context to a view, selected resource, output or downstream request. `signing-agent/1` binds an authenticated local peer to typed custody requests. Neither can be opened through the network. See [runtime and signing tasks](../decisions/0078-runtime-tasks.md) and the [host interface](../architecture/host-interface.md).

A service identity tells the caller **who** will decide. A versioned profile name tells it **which rules** to expect. Several providers can implement one profile. One identity can offer several profiles. In the lab, the collection identity also serves the key desk.

1. Resolve the offering GUID through the pinned [IRS](../services/directory.md#look-up-a-key-or-a-route). Verify the current credential and registration for the exact profile. Check a separately pinned detailed descriptor at its assigned IDS.
2. Look up the vocabulary with `descriptor.body.permissions()` for a known descriptor or `profiles::find(name)` for a canonical name. The lab descriptor `collection` resolves to `collection/1`. Use the canonical name in grants.
3. For an independent profile, obtain its definition through an agreed channel. Check the signature on `Signed<ServiceProfile>` against a recognized authority and call `validate()`. A changed meaning requires a new version. An unknown name supplies no authority.
4. Check the terms for this operation. Two clearinghouses can implement the same profile, but a reservation names the one whose instructions the custodian will honor.

## Declare a permission vocabulary

The signed [`ServiceProfile` record](../../crates/trust-protocol/src/authorization.rs) carries the versioned name, accepted grant subject forms, resource definitions and operations. The accompanying service documentation specifies the evidence, ordering and recovery rules. Those rules matter even when two services have identical operation names.

Each operation declares a permission and the kind of resource it concerns. The permission combines the interaction pattern with a name local to this profile. A subscription also identifies the schema of the public event it delivers.

| Pattern | Example in `collection/1` | What a caller needs to know |
| --- | --- | --- |
| Command | `PublishEdition` | Whose signature is required, which revision can follow the current one and when the change takes effect. |
| Query | `GetEdition` | Which edition the answer describes and what an empty result means. |
| Subscribe | `EditionPublished` | Which releases follow the supplied revision, their order and how to resume after disconnection. |

For example, the following entry in `collection/1` permits a grant to name a subscription scoped to one collection GUID.

```json
{
  "permission": { "Subscribe": "EditionPublished" },
  "resource": { "Id": "Collection" },
  "event_schema": "collection/release/1",
  "requires": [],
  "optional": [],
  "produces": ["collection/release/1"]
}
```

The subscriber receives signed releases. Inspection attachments and permission changes stay in the provider's journal. Publishing a release requires separate authority. The [authorization specification](authorization.md) defines the signed representation, exact resource keys, role assignments and withdrawals.

For each grant withdrawal, identify the [relying services and signed receipt](authorization.md#deliver-a-withdrawal). The command's `produces` list gives the receipt schema. For example, `RevokeDelegation` under `membership/1` produces `authorization/revoked/1` at each recipient.

A profile may describe operator actions as well as remote requests. Say how each operation can be invoked and which evidence the service accepts. For example, Collection reserves grant administration for its owner even though the profile names the `Grant` command.

## Derive the resource key

A printer grants access to one proof. Here is the body of its [signed profile](../../interop/identity_resources.json).

```json
{
  "name": "printer/proofs/1",
  "subjects": ["Identity"],
  "resources": [{
    "resource": {"Reference": "Proof"},
    "key": {"sha256/raw-bytes/1": {"input_schema": "printer/proof-bytes/1"}}
  }],
  "operations": [{
    "permission": {"Query": "ViewProof"},
    "resource": {"Reference": "Proof"},
    "event_schema": null,
    "requires": [],
    "optional": [],
    "produces": ["printer/proof-bytes/1"]
  }]
}
```

For `printer/proof-bytes/1`, hash the original bytes. The eleven bytes of `first proof` give `66308d6157482135b85f0d25e32604a4e3407cdb9802980d5fc8a1ef7c133cf0` in hex. Including the JSON quotes gives a digest beginning with `ba268d20`. A grant for the first proof refuses the second request. [Run this example in Rust and Python](../../tests/README.md#reproduce-the-signed-resource-examples).

Each operation uses exactly one declared resource. Each definition has a unique resource and at least one operation. The simple key rules are `Service` for service scope, `Guid` for an ID and `Address` for an existing 32-byte reference. The rules `ids/item/1` and `ids/collection/1` derive [scopes from compound addresses](authorization.md#address-an-identity-resource).

Profile and schema names use up to 128 ASCII bytes. Each slash-separated component contains letters, digits, hyphens, dots or underscores. End with a positive decimal version fitting in an unsigned 64-bit integer, without leading zeros. Each schema list has distinct entries. Required inputs and optional extensions are disjoint. A subscription produces only its declared event schema. Empty arrays declare no corresponding exchange. Reject unknown fields in definitions and operations.

## Offer actions locally

Pass the selected schema names to [`profiles::actions`](../../crates/trust-protocol/src/profiles.rs). A handler with declared inputs matches when all required names are present. Missing optional data leaves it available. A profile with no declared inputs produces no menu entry. The catalog lookup reads no values, contacts no host and spends no allowance.

| Operation | Required input | Optional input | Output |
| --- | --- | --- | --- |
| `content-archive/3` · `Finish` | Customer command by agreement | None | Signed `archive/inventory/1` |
| `content-archive/3` · `StockQuote` or `DeliveryQuote` | Block hash | None | Signed `archive/delivery-quote/2` |
| `content-archive/3` · `Fetch` | Signed `archive/delivery-quote/2`, order and offset | None | Signed `archive/dispatched/1` and ciphertext fragment |
| `content-archive/3` · `FundedFetch` | Signed custody order, reservation and offset | None | Dispatch bound to the signed reservation and ciphertext fragment |
| `content-archive/3` · `Settle` | Funded order, dispatch and signed acknowledgment | None | Signed clearing instruction and payment posting |
| `audit/1` · `SampleInventory` | Signed `archive/inventory/1` | None | Signed `cas/audit-sample/1` |
| `photography/1` · `Develop` | `media/photo/1` | `photography/development/1` | `photography/development/1` |

Each row from `tn actions` includes `definition`, the SHA-256 of the compact JSON encoding of the recognized `ServiceProfile` in declaration order. The [local photo adapter](../applications/tn-app.md#choose-an-editor-and-share-a-result) checks this digest, the command permission and input and output schemas. A local installation cannot substitute a different definition under the same profile name. A separate signed profile still requires its own authority check.

The signed inventory can feed the audit operation. After selection the auditor needs the recognized archive credential, a count, a deadline and approval of delivery terms. [Try both sources](../../tools/trust-share/README.md#audit-without-the-private-ticket).

## Link an extension

In a [signed record](authorization.md#signed-bytes-and-references), `Content::Linked` encodes the target before the application value. The signer controls the extension's own collection and key. A link grants no access. The consumer verifies both signed records separately.

* Jo's `reviews/rating/1` encodes one through five stars as JSON. Its `{"Address":{"item":item,"schema":"media/photo/1"}}` follows the photo across compatible revisions.
* Mira's `photography/development/1` encodes a pixel crop as JSON with fields `left, top, width, height`. Its `{"Revision":exact}` pins the complete signed photo. An editor skips the crop after a new revision.
* The [photo example](../../tools/trust-share/src/photo.rs) encodes `width, height, pixels, inline` as JSON. Each row contains one grayscale byte per pixel. The reserved inline map associates namespaced, versioned schema names with byte arrays. The same signature, audience and removal cover the entire photo. A viewer can ignore the map. The crop editor declines to rewrite pixels when it cannot preserve the meaning of an inline mask.

The IDS indexes links by target within each authorized collection. Query the extension owner's selected collection with `linked_to: Some(item)` and the extension schema. `Target::links(collection, item, schema)` filters snapshots and notices under that collection's permissions. A filter cannot serve as a grant scope. The link stays fixed for the life of the extension key, including the feed that carries its removal. [Run the resource examples](../../features/applications/resource_actions.feature).

## Specify observable behavior

Use these questions when writing a profile. Where a rule depends on an offer or agreement, identify the record that fixes it for the caller.

| Question | What to specify |
| --- | --- |
| Who may act? | Identify the authenticated participant, recognized issuers, delegation limits and whether a permission follows an identity across credential changes. |
| What is in scope? | Explain how the handler derives the resource key. Distinguish a fixed edition from a changing collection head. Define units, ceilings and expiry where they apply. |
| Which decision wins? | Identify the authority that orders competing requests, the point at which a withdrawal applies, and what happens to pending work and replies already in transit. |
| What can a caller retry? | Give the request identifier, retry window and result of an identical or conflicting submission. Explain whether a retry consumes resources. |
| What can somebody else verify? | Identify the signer, the observation, the records it references and what an independent reviewer needs to establish the signer's authority at the time. |
| What survives replacement? | Name dependencies and recognition rules. Identify portable evidence, obligations that stay with the original provider and decisions a replacement must make afresh. |

Consider the cost of evidence. An auditor who samples 100 blocks of 256 KiB spends 25 MiB of transfer even when the host performs perfectly. A successful sample establishes that those blocks arrived intact by the deadline. A timeout leaves the cause open. If a provider earns a fee for audience delivery, the profile needs a way to account for audit traffic separately. Otherwise a routine audit could generate royalties for a screening nobody held.

## Recover a durable command

Choose the [command identity](../decisions/0074-command-idempotency.md) before sending. Save it with the instruction if recovery must survive a restart. Keep the network, provider and assignment pins with the request. Authenticate each attempt separately. A connection, challenge or observation ID can change between attempts.

The following providers check current authority on every attempt. They decide under the journal lock, retaining enough evidence in the same commit to return the original outcome. Reusing an identity with different terms conflicts. Refusals leave a new identity unused. A delayed success describes the earlier decision. Query again to learn what is in force now.

| Profile and command | Identity within this provider | Required evidence and result |
| --- | --- | --- |
| [`ids/2` Submit](../services/identity.md) | Item address and next revision | Check assignment, current write authority, owner signature, expected predecessor and exact record. A new write must follow the head and satisfy collection rules. A matching retry returns the original exact reference without a second notice. |
| `ids/2` Release or suspend | Item and previous public sequence at this placement | An owner with an active disclosed assignment recovers the original signed route, decision and any release record with their original deadlines. A current public query uses a fresh challenge and sees the latest decision. |
| `ids/2` Import | Destination collection and signed checkpoint reference | The receiving operator verifies the package, including its backing sources. Return the same signed handoff under current lookup access at the source assignment or its exact switched successor. Only the source assignment permits a new import. |
| [`ncs/1` Permit](../../services/circuit/src/lib.rs) | Operation UUID per network authority | The local authority decides actor, destination and admission. It returns a signed `ncs/permission/2` decision. Initial provisioning reuses one allow instruction per pair. |
| [`identity-directory/1` Enroll](../services/directory.md) | Subject at the local authority | Check the original signed registration or household offer, recovery signer and optional public locator. Recover the signed records while the original key remains current at revision 1. |
| Service registration or withdrawal | Subject and service counter | Require the exact signed change under the current credential and credential revision. Return the original digest without republishing a withdrawn route. |
| Assign | Subject, collection and expected revision zero | The operator supplies the original locator. Return the signed first assignment even after a move. |
| Switch | Subject, collection and source assignment revision | Verify the signed checkpoint and destination acceptance. Match the entire handoff to return the original signed successor. |
| [Peer authority](../applications/federation.md#check-or-replace-a-peer-authority) | Operator, peer GUID and expected revision | First approved use selects revision 1. The console compares both fingerprints on replacement. Keep every choice for the installation lifetime. An identical retry returns the last switch until another change. After that, reject stale revisions and inspect the current key. Refusals consume no revision. |
| [Local sponsorship](../applications/federation.md#sponsor-a-visit) | Source and destination pins, source subject, purpose and revision | A signed mandate binds the synchronizer, group, IDS and deadline. Keep the original application digest and local seat slot. Match exact inputs for retries of the current revision. Reject obsolete or expired requests. A local close prevents revival. |
| Scoped federation evidence acceptance or stop | Exact agreement digest and decision | The pinned authority can recover the signed decision after a stop. Check current reliance separately. The CLI refuses to replace its newer decision with an older receipt. |
| `community/1` Set | Club, member and seat revision | The club authority can recover its accepted record after removal. Status returns the current seat. |
| Unscoped peer recognition or withdrawal | Operation, issuer, subject, optional collection and source revision | The local operator pins the issuer. Match the signed import or withdraw the active revision. A retry acknowledges the old decision without changing current reliance. Scoped federation excludes both commands. |
| [`identity-directory/1` SetStatus](../../services/directory/src/status.rs) | Next status revision per authority and locally enrolled subject | The operator confirms the subject, status and next revision. The network retains each signed `irs/subject-status/1` receipt indefinitely. An identical retry returns it. Conflicting, skipped or invalid transitions consume no revision. |
| [`identity-directory/1` PermitLookup](../../services/directory/src/lib.rs) | Operation UUID per authority and subject | The local authority decides collection, reader and visibility. A new decision needs a known assignment. The signed result uses `irs/lookup-permission/2`. |
| [`ids-contributions/1` administration](../services/identity.md#contribute-an-ordered-batch) | Operation ID at the assigned provider for this collection | The owner signs route and change. Reuse must match the original instruction, including any policy revision or freeze index. The local journal retains successful decisions, including no-ops, across repacking without a time limit. The [handoff](contribution-transfer.md#verify-the-evidence) closes the old route. The new provider cannot replay the old administrative decisions. |
| `ids-contributions/1` Append | Collection, stream generation and sequence | Recheck current delivery authority. During the retry window return the original signed receipt for the same owner-signed batch. Never reuse a retired sequence. |
| [`channel/1` ReviseChannel](channels.md) | Workshop credential, channel and revision | The workshop signs each transition. The assigned control IDS checks the caller and the complete successor, including any secret commitments. An identical retry returns the original reference. |
| [`channel/1` StoreAttachment and Contribute](channels.md) | Network, channel, author and operation GUID | Replace staged frames until acceptance. Require the current audience, next source sequence and exact signed event. Retry the same event to recover its acceptance. A withdrawal blocks retrieval including historical export. |
| [`group/1` roster change](authorization.md#check-a-group-before-delivering-an-edition) | Network, group and next revision | The group signs the exact change and submitting actor. A currently authorized retry returns the original digest. Keep decisions indefinitely. |
| [`collection/1` SetReadAccess](../../services/collection/src/lib.rs) | Operation UUID per collection | The owner chooses the read policy. The authenticated reply gives owner, collection, operation, policy and revision. It has no independent signature. |
| `collection/1` PublishEdition and inspection attachment | Edition revision for publication, edition revision and signed completion reference for attachment | Require the caller's current command right. Check the owner's signed edition and preceding root, or the runner's signed completion for the current root. Exact retries return success even after a later edition. |
| [`payment/1` Issue](../../services/payment/src/lib.rs) | Issuance UUID per demonstration ledger | The local operator fixes account and amount. Check supply overflow for a new credit. Return success once credited. Opening credit derives its ID from the account. Each deliberate top-up needs another ID. |
| `payment/1` Hold | Hold UUID per ledger | Authenticate the payer or clearer and match the complete reservation terms. An open reservation may join its current dispute. Starting a dispute requires an unexpired claim. Recover the same dispute ID for the same actor even after resolution, expiry or posting. |
| [`content-archive/3` Provision](../../services/archive/src/lib.rs) | Customer and expected capacity revision | The local operator sets the byte limit. Return the accepted revision. |
| [`content-archive/3` Fetch](../services/archive.md#retry-a-zero-price-read) | Buyer and order UUID at the supplier | Match the exact signed zero-price quote. Check current admission, stock and terms before sending each fragment. Retry while the quote is live to recover the signed dispatch. Repeated transfers consume bandwidth. An on-demand order binds the quote before acquisition, even if the acquisition fails. |
| [`discovery/1` Publish](../../services/discovery/src/lib.rs) | Issuer and expected listing revision | Verify the exact signed descriptor against the authenticated publisher. Return the accepted revision. Search uses the latest listing. |

Admission, visibility and read policy revisions count changes for the affected pair or collection. Confirming the default records a successful decision at revision zero. Capacity and listing revisions count every accepted instruction, including a deliberately repeated value. Supply the previous revision, initially zero. Reject gaps.

These journals keep the decision for their full lifetime with no time-based retirement. Recovery requires the relevant history and current access to the provider. An unavailable journal or changed assignment can leave the outcome unknown. Avoid issuing a replacement instruction on that evidence alone. When changing pre-release journal or signed formats, use [matching programs and fresh homes](../decisions/0006-pre-release-compatibility.md).

### Recover local commands

[`tn channel create`](../applications/channels.md) persists an operation GUID under the selected persona and local name. The operator binds it to the exact proposed class, directory, title, administrator and term before issuing the roster, author placements, topic permissions and channel decision. A retry reuses the group signer, channel GUID and secrets. It can recover the original receipt after delivery failure. Refuse a different proposal under the same operation.

For [additional local networks](../decisions/0095-named-networks.md), the client records the network alias, private operator path, founder and set of invitation labels under one installation ID. The operator directory is reserved for that installation before initialization. Keep its service pins and setup records for the installation lifetime. The initial enrollment uses the local subject at the pinned authority and stable circuit bootstrap decisions. A completed retry reads the original result and cannot restore withdrawn circuit access.

A manager using `Create.fresh` saves a random subject GUID before asking the local agent to create an initial key. The enrollment scope includes the pinned issuer and the offer ID or founder role. The vault keeps the initial credential under the persona name. A repeat creation with the same name and GUID returns that public credential. Reusing the name with another GUID or the GUID with another name fails. A refused creation creates no key. Signing a registration or claim always requires fresh approval.

The [enrollment offer](../applications/invitations.md) uses the offer UUID at the pinned network. The inviting CLI saves the attachment fingerprint, requested lifetime and absolute expiry before dispatch. The operator confirms publication once. The operator stream retains the ID and expiry across reservation, enrollment and withdrawal. A retry must match the expiry. The client accepts the signed reference only while available and unexpired. Each enrollment requires separate approval.

For [password rotation](../applications/passwords.md), the issuer, subject, vault and expected key version identify one transition at the local agent. Check vault management permission, unlocked keys and console confirmation on every attempt. The encrypted keyring retains both versions. If the successor already exists, return its number without replacing any key. Missing versions prevent recovery. A refusal advances no version.

## Test compatibility

Give two implementations the same observable task. Compare outcomes at the client boundary. The [archive conformance scenarios](../../features/services/archive_interop.feature) run against Rust and Python/SQLite hosts.

- Open two circuits and compete for the last funded block. Exactly one dispatch succeeds.
- Hold a committed reply in transit, withdraw access and release the reply. The earlier reply arrives and the next read fails.
- Lose the reply and try again. Check the remaining allowance against the declared charging rule.

A separate [service composition walkthrough](../architecture/service-composition.md) follows an order through several providers. It shows why replacing an archive and replacing the custodian of a funded reservation have different consequences.

## Reference vocabularies

The SDK exposes the [catalog](../../crates/trust-protocol/src/profiles.rs) as `profiles::PROFILES`. The [contract tests](../../tests/integration/authorization.rs) also show how a provider can define a profile outside the catalog.

| Context | Canonical profiles |
| --- | --- |
| Network and lookup | [`identity-directory/1`](../services/directory.md), [`directory/1`](../services/record-directory.md), [`tracker/1`](../services/record-directory.md#local-tracking), [`ids/2`](../services/identity.md#read-signed-item-data) including [Merkle editions](merkle-archives.md), [`ids-contributions/1`](authorization.md#open-a-restricted-circuit), `ncs/1`, `discovery/1`, `relay/1` |
| Publication and work | [`channel/1`](channels.md), [`group/1`](authorization.md#check-a-group-before-delivering-an-edition), [`community/1`](authorization.md#authorize-a-community-program), `collection/1`, `file-inspection/1`, `standing/1`, `addition/1`, `photography/1` |
| Storage and delivery | [`content-archive/3`](../services/archive.md#check-local-merkle-stock) including [root selection](../services/archive.md#discover-a-pinned-root) and [graph orders](../services/archive.md#buy-a-range-a-whole-graph-or-a-seed-term), `audit/1`, `custody/2`, `keydesk/1`, `metering/1` |
| Accounts and evidence | `clearing/1`, `payment/1`, `arbitration/1`, `insurance/1`, `reputation/1` |
| Paid access | `membership/1` |

## Resource references and named links

Use `ids:OWNER/COLLECTION/KEY?schema=NAME` relative to a network or `ids://NETWORK/OWNER/COLLECTION/KEY?schema=NAME` to specify the network. Use lowercase hyphenated GUIDs, a 64-digit lowercase hexadecimal key and the literal versioned schema. Append `&rev=REVISION&digest=DIGEST` to require an exact positive decimal revision and SHA-256 digest of the signed envelope. Use canonical decimal spelling and the same hexadecimal format as the key. Reject extra parameters. The [parser](../../crates/trust-protocol/src/resources/address.rs) requires a canonical round trip. A network qualifier selects a trust context the caller must already accept.

`Content::Document` signs `definition, links, value` in order. Use a digest or null for the [schema definition](../services/identity.md#portable-value-schemas). Omit an empty links array. Each of up to eight entries contains `name, target`. Names are distinct and use 1–64 ASCII letters, digits, dots, underscores or hyphens. A target uses the same address or revision form as a fixed extension, relative to the record's network. When the schema has a portable definition, every link must match an entry in its `relations` map from name to expected target schema. A link names an expectation. Verify it against the target on use. A source can remain readable when a target is private or removed.

A new revision replaces the entire named link list. The IDS indexes each referring item once per target. A filtered subscription reports `Left` when an edit removes the last matching link and `Removed` for deletion of a matching item. Re-entry is a `Replaced` notice. Revisions outside the filter may produce gaps between those notices. Backlink queries match the target item address across revision pins. Check pins separately before applying a particular relationship.

The [recovery profile](recovery.md) uses a provider-specific agreement GUID. Its bootstrap endpoint accepts only that profile.
