# 0005. Keep the recognized signing key and collection assignments in the IRS

Accepted on 2026-12-12. [ADR 0097](0097-local-sponsorship.md) replaces the conflict rule for foreign assertions. Only local records enter resolution.

[ADR 0089](0089-network-grants.md) binds grants to the network credential and defines direct group membership checks.

[ADR 0086](0086-application-releases.md) adds an owner-only credential history for application publication and verification.

[ADR 0035](0035-irs-service-registration.md) extends the public resolution answer with signed service registrations. Private collection assignments still require their own lookup.

Mira uses one identity for two calendars. Her family cooperative keeps the household calendar. A studio keeps her production calendar alongside its booking records. Both accept the same event schema. When Mira leaves the studio she wants to move her own production calendar without changing her credentials or disturbing the household subscription.

The original [Identity Resolution Service (IRS)](../../services/directory/src/lib.rs) signed a binding between a subject GUID and one Identity Data Service (IDS). The credential in that locator belonged to the **provider**. The [IDS](../../services/identity/src/lib.rs) supplied the **subject's** credential. If three providers serve Mira's [signed resources](0004-profile-resources.md), all three need the same answer to the question of which public key this network recognizes for Mira.

## Decisions

### Have the IRS answer both questions

Replace the single-provider binding with one logical record per subject in the network. The IRS owns the decision to recognize a public signing key. It also records the IDS assignments for the subject's collections. The [reference implementation](../design/trust-network-design.md#identity-authority-and-continuity) implements this division of responsibility.

| Query | Signed IRS answer |
| --- | --- |
| `Resolve(subject)` | Network, subject, current public signing credential and credential revision |
| `ResolveCollection(subject, collection)` | The same credential information plus the requested collection ID, IDS locator and assignment revision from the same snapshot |

Use the network authority selected at [attachment](../design/trust-network-design.md#attachment-and-bootstrap) to verify the answer. For a fresh lookup bind the reply to the caller's request, as the [directory client](../../crates/trust-client/src/lib.rs) does. A caller verifying a signature needs no access to the subject's collection map. A caller opening a calendar needs only that calendar's assignment. Neither operation requires the IRS to hold Mira's private key.

Advance the revisions independently. Moving a calendar leaves Mira's signing key unchanged. Rotating her key changes the answer for every collection without rewriting the assignments. Replace `irs/binding/1` and its readers together under the [pre-release decision](0006-pre-release-compatibility.md). The IRS is the sole source of current key recognition in the network. If it cannot answer, a key supplied by a storage provider cannot authorize a new write or introduction.

### Distinguish key recognition from recovery

At registration the IRS checks the network's admission evidence and proof of control of the proposed key. For routine rotation, have the old and new keys sign the same change, following the [existing rotation example](../../services/service-host/src/directory_host.rs). Bind it to the network, subject, expected credential revision and replacement key. The IRS checks the current binding and commits the change once.

When the old key is lost, the network's published recovery agreement determines what evidence can replace its signature. An independent recovery service can supply that evidence. The IRS decides when the replacement becomes effective in that network. Moving storage supplies no recovery authority.

Require a fresh IRS answer for new circuit introductions and admission of new signed revisions. A lookup after the rotation commits returns the new key. Define the cutoff at the lookup snapshot, so an operation already checked can finish. Retain the earlier binding and evidence of acceptance for historical records. An old signature by itself cannot establish that the record existed before the rotation.

### Let schemas guide placement and give each collection one assignment

A collection is a stable, named set of records under an identity. Its definition declares which versioned schemas it accepts. The collection can cover one schema, the related records of a [bounded context](0002-ddd-cqrs-event-sourcing.md) or a broader domain. One provider can serve any number of collections.

| Collection for Mira in one network | Accepted data | Selected IDS |
| --- | --- | --- |
| Household calendar | Events and reminders | Family cooperative |
| Production calendar | Events, invitations and venue bookings | Studio |
| Watchlist | Watchlist entries | Village |

Offer placement by schema or group when configuring collections. For example, Mira can select all her scheduling collections for review together. Expand that choice into explicit collection assignments. Show the affected collections and any competing choices before applying it. A new schema version or a newly created calendar should never silently transfer existing records.

A schema describes a value. A bounded context defines whose decisions give that value meaning. Neither uniquely identifies which copy Mira wants. A query by schema can search the caller's authorized collections and return results with their source addresses. For a new record, use an explicitly chosen destination or a unique configured default. If the choice is ambiguous, ask the caller to select a collection before writing.

### Limit each assignment to its collection

The studio serves Mira's [signed calendar records](0004-profile-resources.md#verify-the-identitys-signature-on-every-resource). A reader verifies Mira's signature independently of the studio. The collection ID can be opaque. Protect the lookup itself because the provider's identity can reveal a relationship.

Mira proposes a provider under the [network's reassignment rules](../design/trust-network-design.md#identity-authority-and-continuity). The directory recognizes and signs the assignment. This names the provider for the collection. It grants no access to the data and obliges no provider to store it without agreement.

Require an explicit assignment for each hosted collection. Reject an unknown assignment. Conflicting recognized locators stop only the affected collection lookup. Conflicting recognized signing keys prevent fresh authentication of the subject across collections until the network resolves the conflict. An outage or conflict must never redirect a write to another provider.

### Resolve linked extensions independently

For a [linked extension](0004-profile-resources.md#extend-a-resource-without-changing-its-original-record), resolve the extension owner's collection just like any other collection. Mira's photo and adjustments can live at different providers. Jo's rating resolves under Jo's identity. Moving any one collection preserves the signed links. An inline extension travels with its base record.

A caller can open an extension by a shared address or query selected, authorized IDS collections by target address and extension schema. A subscription can follow the same filter with its own permission. Keep this index at the IDS. The IRS need only resolve the collection. Sending a photo's address to every provider would disclose what the caller is viewing.

Filter results, counts and change notices by permission. A photo viewer should learn nothing about Mira's private location record from the photo lookup. If an optional provider is offline, the viewer can still display the photo. Where a caller requested a search across several authorized collections, mark unavailable sources as incomplete.

### Move one collection at a time

Keep the record address `(subject, collection, key)` and the identity's signed revisions intact. Bind the submission request to the selected provider and assignment revision. An IRS change alone cannot stop an old provider from accepting writes on an open circuit.

For a cooperative transfer, have the old provider stop writes and close subscriptions at an agreed revision. Copy the complete signed history through that revision, verify it at the new provider and switch the directory binding conditionally on the previous assignment. Resume writes under the new binding. Clients resolve again, obtain [provider-specific authority](0003-authorization-intent.md) and start from a fresh snapshot and cursor. If the old host is unavailable, recovery from a backup must account for possible missing or competing writes before claiming continuity.

## Consequences

A small network can put every collection at one IDS. Competing providers can specialize in different retention, cost and privacy arrangements. Credential lookup can continue when all of Mira's data hosts are offline. The IRS now directly controls which key the network accepts for Mira. An incorrect replacement affects all her collections. Requiring fresh answers also puts directory availability on the critical path for new writes.

The directory has more bindings to maintain. A query spanning hosts may return partial results and subscriptions have independent cursors. Identify unavailable collections to authorized callers. Keep records that require one atomic decision together under the responsible authority. Hosting a studio calendar does not confer the power to reserve a venue.

### Adoption evidence

Adopt direct IRS recognition and independent assignment per named collection. In the [calendar trials](../../features/network/collection_resolution.feature), the IRS rotated Mira’s key with both storage providers offline. Both rejected her earlier key on restart. A studio assignment conflict left household updates available. A disputed key stopped fresh authentication across both. In the [network cases](../../features/network/networks.feature) moving the studio calendar preserved the signing credential and household assignment.

The [paired trials](../experiments/identity-resources.md) required twelve private lookups and twelve remote admissions to follow and edit two collections with either placement. The client addresses each collection independently even when both share a provider. The extra choice therefore added no directory calls in this workload. The directory remains a dependency on each operation. A single directory recovery decision can change access across providers.

Require [cooperative handoff](../services/identity.md#move-a-collection-and-reopen-it) even for one collection. The replacement verified the original signed records, including a link to a photo on another host. A move required ten lookups, a private history transfer, two attestations, a conditional assignment and fresh grants. That cost buys a specific cutoff for stale writers. The [backup trial](../../features/network/collection_exit.feature) missed a signed removal after revision 8. Keep an incomplete restore suspended, even if the original host is unavailable. This design relies on honest provider testimony and offers no automatic recovery from irreconcilable histories.
