# Authorization in the Trust Protocol

Mira wants Jo to publish an edition she signed and follow subsequent releases. She also gives him a separate right to look up the current edition. When Jo leaves the editing team, Mira withdraws the first grant. His next subscription request fails on the same circuit. He can still look up the edition.

[Run that scenario](../../features/services/authorization.feature) and the [SDK contract tests](../../tests/integration/authorization.rs) from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux).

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
| `authorization/profile/2` | `name, subjects, resources, operations` |
| `authorization/role/1` | `profile, name, version, permissions` |
| `authorization/grant/2` | `issuance, network, subject, service, profile, scope, rights, through` |
| `authorization/revoke/1` | `grant`, the exact signed grant or delegated offer reference |
| `authorization/revoked/1` | `profile, grant`, signed by the service that committed the withdrawal |

- A profile name ends with a slash and a positive integer version. Each operation has `permission, resource, event_schema, requires, optional, produces` in that order. A permission is a single tagged value such as `{"Command":"PublishEdition"}`, `{"Query":"GetEdition"}` or `{"Subscribe":"EditionPublished"}`. Match names exactly. Only subscriptions have a nonempty event schema. Encode the other entries with `null`.
- A resource is `"Service"`, `{"Id":"Collection"}` or a typed reference such as `{"Reference":"Root"}`. A grant scope is `"Service"` or includes the exact key, as in `{"Id":["Collection",guid]}` or `{"Reference":["Root",address]}`, where the lowercase placeholders stand for byte arrays. Service scope matches only operations declared for the service itself. A root uses its content address. An order reference uses SHA-256 of the compact JSON `OrderId` with fields `production,reference`.
- `network` is the full pinned authority credential. `service` is a GUID in that network. Encode the subject as `{"Identity":guid}` or `{"MembersOf":[guid,"Direct"]}`. An identity grant to Editors authorizes the group itself. The second form requires a fresh check of the actual caller's direct membership. Neither grants authority to impersonate another signer.
- The signed profile declares distinct subject forms in `subjects`. Collection supports `Identity` and `DirectMembers`. The other reference vocabularies describe identity permissions. A vocabulary alone never obliges a provider to accept a generic grant. `through` is inclusive Unix time in seconds. Use a fresh `issuance` GUID for a new grant and retain the original signed value for retries.
- `rights` is `{"Direct":[permission,...]}` or `{"Role":signedRole}`. One grant has one scope. Its nonempty list must contain distinct permissions supported on that resource. The embedded role carries a positive version and the same issuer and profile as the grant. Changing the role later requires a new grant. A role conveys no implicit right to delegate.

## Check a group before delivering an edition

The workshop has given Editors a local identity. Assign its `Collection::named(editors, "tn/group/1")` to a trusted IDS. Use an initial assignment at revision 1. The roster journal is separate from ordinary items. A move requires its own handoff and the service refuses a changed assignment. Permit the instructor, the Collection service and Jo to locate the assignment and open circuits independently.

The group signs each [change](../../crates/trust-protocol/src/group.rs) with schema `tn/group/1`. Encode `network, provider, group, actor, revision, action` in that order. The first two are full credentials. The next two are GUIDs. The submitting circuit must belong to the named actor. Start at revision 1 and advance once per accepted decision. A command has one of these forms.

| Action | Required authority |
| --- | --- |
| `{"SetAccess":{"actor":guid,"rights":[permission,...]}}` | The group replaces one actor's exact permissions. An empty list withdraws them. This command cannot be delegated. |
| `{"Nest":{"group":guid,"enabled":true}}` | Under SetAccess the group itself may include another local group for [opted-in channel readers](channels.md#include-a-local-group-of-readers). Use false to remove the link. Direct roster queries and grants ignore these links. |
| `{"Visit":{"member":guid,"slot":guid,"serial":n,"through":deadline}}` | The group itself uses Admit to set a [local visit](../applications/federation.md#sponsor-a-visit) or Remove with a null deadline to close its opaque slot. Require increasing serials and one member per slot. Expiry on fresh reads leaves direct membership intact. |
| `{"Admit":guid}` | The group or an administrator with Admit may add one recognized local subject. |
| `{"Remove":guid}` | The group or an administrator with Remove may remove a current member even after that subject leaves the network. |

The instructor submits the group-approved bytes. Possession of an administrator's credential alone cannot produce a signed change. A retry with the same signed bytes and current authority returns the original digest. A different action at that revision conflicts. Keep the history and the acceptance evidence across restarts. See the [independent encodings](../../interop/groups.py).

Call `Authority::group` with the actor, provider credential and a [request](../../crates/trust-protocol/src/group.rs). It resolves the private assignment for each requested group and opens one restricted `group/1` circuit at the local operator. Each operation needs its own permission on `Id("Group", group)`. The reader link excludes this profile. A caller may check their own eligibility. Checking another person requires CheckMember for one group or CheckGroups on every requested group for a batch. Supply 1 to 16 distinct groups at one provider. Answers follow request order, each from its own snapshot. ListRoster returns the revision and up to 1,024 sorted members. GroupChanged returns up to 32 signed decisions after a given revision, including changes in administration. Listing and following require separate rights. The SDK checks change pages with the current roster key, so a page spanning a key rotation requires separate historical verification.

To let editors publish, Mira grants `MembersOf` the signed editor role. She gives Jo a separate personal query grant. The [publisher](../../services/collection/src/lib.rs) checks the session ceiling first. It can satisfy an independent right without disclosing Jo's activity to the roster provider. Otherwise it filters current grants by operation and deadline and asks about Jo at most once per eligible group. A collection permits at most 16 distinct live groups. The provider sees Jo's GUID, the checking service and the timing of dependent operations.

The service releases the publication lock before consulting the roster. Each positive answer lasts for that request only. The service rechecks the exact grant reference and deadline against the snapshot used for reading or committing. Removal stops later checks. A check already completed can still authorize that operation. An unavailable roster supplies no authority. [Try removal, outage and replacement](../../features/services/authorization.feature) without closing Jo's sessions.

## Address an identity resource

The [SDK resource types](../../crates/trust-protocol/src/resources.rs) derive two distinct scopes. In the table, hash the compact UTF-8 JSON array with SHA-256. Substitute the actual GUID and key byte arrays. Use the result as the 32-byte address in `{"Reference":[kind,address]}`.

| SDK method | Kind | Hash input |
| --- | --- | --- |
| `Collection::scope()` | `IdsCollection` | `["ids/collection/1",subject,collection]` |
| `Item::scope()` | `IdsItem` | `["ids/item/1",subject,collection,key]` |

Changing the subject changes both scopes, even if two people choose identical keys and collection GUIDs. Editing a note preserves both scopes. A player with a grant for one item has no grant for listing the collection. A move preserves the address but the grant still names the original service.

### Open a restricted circuit

Use [`Opening::restricted`](../../crates/trust-protocol/src/lib.rs) to sign `ncs/connect/2` with profile `trust-internet/circuit-json-secretbox-restricted/1`. The remaining fields are the exact service profile, [network credential](../decisions/0092-network-introductions.md), service credential and fresh recipient key. Both ordinary and restricted openings bind the network GUID and public key. The agent approves this introduction under its Connect policy. Network admission sees these fields and the signing credential. Neither sees the capability list in this exchange. A network acting as the directory also receives the actual lookup on its directory circuit.

1. Check the provider signature and request reference in the welcome. The signed profile places the [service circuit](../../services/circuit/src/lib.rs) in a pending state. No application handler can run yet.
2. Send the [limit request](../../crates/trust-protocol/src/authorization/limits.rs) as the first encrypted Command. Its ordered fields are `schema` (`ncs/limit/1`), `service_profile` and `capabilities`. Each array entry is a triple of permission, concrete scope and public event schema. Use the exact profile schema for subscriptions and JSON null otherwise. Resolve selections and expand role permissions before sending. No wildcards, role objects, duplicates, unknown fields or mixed profiles are accepted.
3. Use at most 16 entries for IDS, Group or Collection and one for the IRS. An explicit empty array permits no service operations. The compact command body is at most 8,192 bytes. Both directions cap the complete encrypted frame at 8,704 bytes before allocation, excluding the four-byte length prefix.
4. Require a matching encrypted Ok reply with the same typed request in the same entry order on this session. A missing, unsupported or changed limit ends setup. The [transport](../../crates/trust-transport/src/lib.rs) returns a channel only after confirmation. No retry with an ordinary introduction is permitted. See [independent encodings](../../interop/identity_resources.py) and [opening checks](../../tests/integration/authorization/opening.rs).

The ceiling is fixed until close. For a broader request start another approved opening. Recheck admission, credentials, grants and service rules for each use. A new grant cannot add operations to an existing limit. Ordinary openings keep `trust-internet/circuit-json-secretbox/1` and skip negotiation.

For [Collection](../../services/collection/src/lib.rs) use [`Authority::limited_channel`](../../crates/trust-client/src/lib.rs) with the registered provider credential and `collection/1`. All seven operations use the selected Collection GUID. The publisher, admitted-reader policy and current grants are checked within this ceiling. The [withdrawal scenarios](../../features/services/authorization.feature) keep a separate query session open while publication and subscription lose their authority.

For [ordered contributions](../../features/services/contributions.feature), use `Authority::open_contributions` with the local operator. For example, `contributions::limit(collection, &["Append"])?` selects only the append command on that collection. The [SDK](../../crates/trust-client/src/routing.rs) checks the scope before lookup, resolves the assignment on a restricted IRS circuit and checks any provider pin. It requires a separate restricted introduction for `ids-contributions/1`. The local IDS refuses ordinary introductions for this profile. The reader link refuses the profile entirely.

Use `route()` on the resulting session to bind the network, provider, collection and assignment revision to a signed instruction. Preserve that instruction before dispatch. The session's `call` checks the route before sending and verifies the signed reply against the request. An append limit alone gives the caller no right to deliver a batch. The IDS also checks its stream grant and the owner's signatures.

### Limit a local read

[`Authority::open_item_read`](../../crates/trust-client/src/routing.rs) opens an IRS circuit for `ResolveCollection` on one `IdsCollection`, verifies the assignment against the request and network pin, and drops that channel. It then opens a restricted circuit to the assigned IDS for `Read` on one `IdsItem`. This works through local and routed connections. A reader endpoint retains its own narrower exposure.

For each subsequent request the [IRS](../../services/service-host/src/directory_host.rs) or [IDS](../../services/service-host/src/endpoint.rs) derives the operation and scope from the decoded message before applying the usual access rules. Even an owner cannot list, subscribe or submit on an item read circuit. An item scope follows the key across revisions. Ordinary introductions retain their existing behavior. The [two-note scenario](../../features/applications/tn.feature) exercises both paths.

Use [`Authority::open_limited_collection`](../../crates/trust-client/src/routing.rs) to pin the provider and request a specific set of IDS operations. The [collection handler](../../services/identity/src/collections/access.rs) checks requests before placement lookup and checks current authority when accessing the journal.

| Permission | Scope and effect |
| --- | --- |
| Read | One item, including its schema and parts. |
| List | One collection, including its definition and record bodies. |
| ItemChanged or CollectionChanged | A cursor and notices for the target. Snapshot bodies and continuations also need Read or List respectively. A filter narrows a collection subscription. |
| Submit or SubmitAny | Stage or deliver an owner-signed record for one item or any item in one ordinary collection. Circuit and current authority must agree on the same permission and scope. A removal also qualifies. |

A private query permission gives no access to public release queries on that circuit. Grant administration, publication and transfer also require separate authority. [Observe and an editor](../../features/services/resource_access.feature) can run concurrently under one credential with different limits. Closing one host session ends that use. The owner retains authority to open a new one. A delegate also depends on live grants at each use, including recovery of an accepted submission.

### Signed bytes and references

Use the signing and reference rules above. The following fields appear in order. Reject unknown fields on the envelope, credential and resource structures. Encode values as byte arrays so that reading a record never requires reordering the fields inside an application value.

| Type | Fields or representation |
| --- | --- |
| Collection | `subject, collection`, both GUIDs |
| Item | `collection, key`, the collection structure followed by a 32-byte key |
| `ids/record/2` | `item, schema, revision, content`, followed by `inline` for inline values |
| Content | `{"Value":bytes}`, [`{"Linked":{"target":link,"value":bytes}}`](service-profiles.md#link-an-extension), a [Document](service-profiles.md#resource-references-and-named-links), `{"Digest":address}` for the SHA-256 of the original value bytes, or the string `"Removed"` |
| `ids/exact/1` | `item, schema, revision, digest` where the digest covers the entire signed record |
| Submission | `provider, assignment_revision, expected_revision, record` where the last field holds the signed envelope |

For interoperability with the [current Rust clients and IDS](../services/identity.md#open-a-collection), keep the inline value of `Value`, `Linked` or `Document` within 32,768 bytes. Their shared validator rejects larger inline values. This bound does not apply to the content identified by a digest.

The `inline` commitment and the streamed `Data` variant each contain `length, sha256` for the exact bytes. For a private record those bytes include the entire sealed envelope.

Use a positive unsigned 64-bit revision. The first submission expects zero. Each edit or removal signs the next revision. A reader supplies the recognized owner credential, expected address and schema to `resources::Record::verify`. It checks the subject against the issuer and returns an exact reference. To bookmark that revision, sign a second record with schema `ids/exact/1` containing the compact JSON of the reference. Use `Exact::verify` when the target is retrieved. A different revision at the same address fails that check.

A `media/watchlist-entry/1` value is compact JSON with `edition_schema, edition, note`. The edition is the digest of a signed `media/archive-webm-av1-opus/1` or `media/indexed-webm-av1-opus/1` envelope. The note is null or up to 4,096 UTF-8 bytes. A `archive/inventory/1` filing contains the complete signed inventory. Verify the outer filing with the holder's credential and the inner receipt with the archive's credential. [Run the signed examples](../../tests/README.md#reproduce-the-signed-resource-examples).

### Directory evidence

The network signs each [operator participation decision](../services/directory.md#freshness-and-history) as `irs/subject-status/1` with fields `subject, revision, status`. Verify the issuer against the pinned network credential. Match the subject GUID and positive status revision to the request. The status is `Suspended`, `Active` or `Expelled`. An enrolled subject starts active at revision zero without a separate status receipt. Use fresh admission for present authority. See the [independent examples](../../interop/identity_resources.py).

[Owner enumeration](../services/directory.md#rediscover-your-collections) uses an authenticated private query with its own request and page format.

For a [lookup](../../crates/trust-protocol/src/resolution.rs), encode `nonce, subject, collection` with a fresh nonce GUID. Set collection to null for a key and its public registrations. A network signs `irs/resolution/1` with `request, credential, credential_revision, assignment, service_revision, services`. The request digest covers the compact lookup. The issuer identifies the pinned network and the credential identifies the requested subject.

The `identity-directory/1` service returns a subject-wide service counter starting at zero. Each entry in `services` is an `irs/service-registration/1` signed by the recognized key over `network, subject, credential_revision, profile, methods, revision`. A profile is an exact versioned name. Each method carries `method, endpoint`. Check [sizes and ordering](../services/directory.md#look-up-a-key-or-a-route) and the signature before using the endpoint. A collection lookup omits routes by returning zero and an empty list in those two fields.

An assignment is null for a key lookup. Otherwise it carries `collection, locator, revision` for just the selected collection. The locator contains `ids, access_point`, a provider credential and an access point of 1 to 1,024 UTF-8 bytes. Both revision counters are positive and advance independently. Verify the answer with `Lookup::verify` against the original lookup and the network credential. Replaying a signed answer against a fresh nonce fails.

An owner can request [key history](../../crates/trust-protocol/src/resolution/history.rs) on an authenticated IRS circuit. The query `KeyHistory` has scope `Id(Identity, subject)` and fields `challenge, subject`. Supply a fresh GUID. The IRS signs `irs/key-history/1` with fields `challenge, initial, registration, recovery, changes`. Check the challenge, the pinned network signature and the initial credential's subject. The registration digest covers the original signed `irs/registration/1`. The recovery field is null until the first recovery, then contains that signed registration. Check its digest, network and initial key signature before relying on the designated recovery signer.

Starting at revision 1, verify at most 16 ordered [changes](../services/directory.md#change-the-signing-key). Each contains `approval, possession` over the same network, previous key, next key and expected revision. Verify approval by the previous key or designated recovery signer and possession by the next key. Advance exactly one revision per change. Require the final credential to match the signer under review. A signed history can be replayed. Obtain a fresh [recognition](publications.md) to check the current key and revision.

## Apply a grant or withdrawal

Derive the caller from the authenticated circuit, the permission from the selected handler and the resource from the operation. Choose the recognized issuer and vocabulary for that resource independently. `ServiceProfile::verify_grant` checks the signatures, network pin, subject form, profile, service, exact scope and vocabulary. For a grant accepted and still active in that scope, `Grant::covers` checks an individual subject, permission and deadline. For group grants `Grant::permits` filters the operation and deadline before the membership check. The service must still decide revocation, ownership, capacity, payment and any other conditions.

### Deliver a withdrawal

Send the withdrawal as an authenticated command to **each service that relies on the grant**. A service checks the issuer, target and exact authority. It records the withdrawal alongside the state it uses to decide future operations. It returns signed evidence only after commit. The cutoff is local to that service. A request authorized earlier may finish later.

Track each recipient as pending until its receipt verifies. A lost reply can mean the withdrawal is already effective. Retry with the same terms. For the shared receipt call `RevocationReceipt::verify(&receipt, service, profile, grant)` with the expected credential from an independent attachment or signed agreement. A receipt for another service, profile or grant cannot settle the request. An IDS can retain the claim and receipt as ordinary values. That filing changes no service's permissions. No relying service needs to poll the issuer's IDS for withdrawals.

| Recipient | Receipt profile | Value of `grant` |
| --- | --- | --- |
| Collection or IDS | `collection/1` or `ids/2` | Reference of the signed grant |
| Key desk | `keydesk/1` | Reference of the signed membership |
| [Paid delegation recipients](../experiments/media-operators.md#withdraw-a-paid-delegation) | `membership/1` | Reference of the signed access offer |

The runner returns its own `function/revocation/1` with `grant, entry` for the purchase cutoff. The network signs a separate `ncs/permission/2` decision with `operation, actor, service, allowed, revision`. The revision counts changes to that pair, starting at zero for default denial. Check the signer, operation, pair and requested value. Retain the highest revision. A [retry](../../tests/integration/authorization/permits.rs) can return an earlier receipt after a withdrawal without changing access. A later permission change can reopen connectivity. The [IRS signs a separate decision](../services/directory.md#route-two-private-calendars) for permission to locate a private collection.

[Collection](../../services/collection/src/lib.rs) accepts grants and revocations signed and submitted by its configured owner. A grant follows the subject GUID across accepted key changes. The owner may use `set_read_access` to select `ReadAccess::Granted` before publishing private editions. The default `Admitted` allows any admitted caller to query or subscribe. In either mode the owner retains access and other writers need a grant.

Choose a fresh operation ID for each read-access decision. If Mira confirms `Admitted` and later requires grants, retrying that first operation still returns her original confirmation. Jo still needs a grant. The [collection receipt](../../services/collection/README.md) names the owner, collection, operation, mode and revision. Only a change of mode advances that revision. The service checks owner authority on every attempt.

Collection serializes grants, withdrawals and writes in its collection stream. An unknown withdrawal fails. Repeating a recorded withdrawal succeeds without another event. Replaying a withdrawn grant fails. Another grant for the same permission survives. Each query and cursor poll uses the same snapshot for authorization and content. A withdrawal applies to subsequent snapshots, including requests on open circuits. An earlier reply can still arrive. Revocation cannot recover copies already delivered.

The [runner](../../services/file-inspection) interprets `AcceptOrder` under a specialized signed purchase grant. It binds a delegate credential, verifies the offer and enforces per-order and cumulative limits when recording acceptance. Revocation leaves earlier accepted orders intact. The [Archive market](../services/archive.md) records a dispatch for `Fetch` under the supplier’s quote for a block hash. An admitted buyer needs no permission from the depositor. IDS item access, key release and [metered screening](../experiments/media-hardening.md) have their own authorities.

## Delegate access to identity resources

Under `ids/2`, a private collection starts with owner access alone. The IDS accepts `Grant` and `Withdraw` commands from the recognized owner on that owner's circuit. Each grant names the delegate GUID, IDS GUID, profile, exact [scope](#address-an-identity-resource), rights and inclusive Unix deadline. A fresh issuance has its own reference. The service checks the current caller credential on every dispatch. An accepted grant follows the delegate's GUID across key rotation.

| Permission | Scope | When the IDS checks it |
| --- | --- | --- |
| Query `Read` | Item | Before a single read, its pinned schema lookup or an item snapshot body |
| Query `List` | Collection | Before describing the collection or reading a current or snapshot page, including filtered queries |
| Command `Submit` or `SubmitAny` | Item or collection respectively | Under the write lock, even on a retry. The owner must sign the exact edit or removal. |
| Subscribe `ItemChanged` or `CollectionChanged` | Item or collection respectively | At the start of a snapshot, on every continuation and on every poll |

Grants, withdrawals and edits share a collection stream. Each request uses one view of that stream. Once withdrawal commits, subsequent requests relying on that grant fail even on an open circuit. An earlier reply can still arrive. Another valid grant survives. A withdrawn grant stays withdrawn after restart. Repeating its withdrawal succeeds. Only an accepted command changes authority. A grant or proposed credential filed as an ordinary signed value has no effect on either service.

An item grant conveys no collection access. `List` includes bodies on pages. Direct reads require `Read`. A subscription alone returns a cursor and change notices. Withdrawing the read right stops further bodies. Withdrawing the subscription stops both polls and snapshot continuations. A retained read right still permits ordinary reads or lists within its own scope. See the [snapshot protocol](../services/identity.md#follow-changes) and [executable cases](../../features/services/resource_access.feature).

## Authorize a community program

The [community/1 profile](../../crates/trust-protocol/src/community.rs) uses authenticated requests. All operations check the current credentials for caller, chair and desk. A club pins the network, chair and desk credentials in that order. Status returns these pins and the caller's signed seat or null. Only the chair can request another person's seat.

The `SetSeat` command carries `Set` with the chair's signed `Record` for schema `community/seat/1`. Derive its item in the chair's `tn-roster` collection by hashing compact JSON of the schema, club and person's GUID as an array. Use the compact JSON seat as the value. The chair replaces both roles with an inclusive Unix deadline or removes both with deadline zero. The first revision is one. Reject gaps and competing changes. Recover an exact retry. The desk stores decisions in a private journal.

`Publish` carries the exact share pin, policy and program key. Require the program signer to be the chair or a current editor. Read the signed share under the desk's own item grant. Check provider, assignment revision and exact pin. The encrypted `personal/share/1` value starts with four FF octets followed by the 32-byte SHA-256 of the compact JSON array of `community/issue/1`, policy and the SHA-256 address of the program key. The remaining bytes use the ordinary owner header and sealed description. Verify the commitment before accepting a key or opening the description. Replaying the same issue and key preserves release order.

`Inspect` requires an active reader seat and a matching exact or following link. It returns the eligible issue without a key. `SinceJoining` requires continuous membership since release. `IncludeEarlier` permits later admission. `Open` requires that same exact issue, a fresh read by the desk at the pinned placement and a second reader check before returning the stored record and key. The [client](../../src/community.rs) verifies the record and commitment. The desktop also checks the policy against the decrypted description. See [community access](../decisions/0069-community-access.md).

## Verify a collection handoff

The [transfer contract](../../crates/trust-protocol/src/resources/transfer.rs) covers one private collection. Only the owner can request a checkpoint or history pages. An item, list or submission grant cannot export the history. Use the same compact JSON and digest conventions as [signed records](#signed-bytes-and-references).

| Signed schema | Issuer | Body in field order |
| --- | --- | --- |
| `ids/checkpoint/1` | Current IDS | `network, collection, definition, source, destination, revision, history` |
| `ids/import/1` | Replacement IDS | `checkpoint, verified_revision, status` |

The source is the exact current assignment. A null destination marks a backup. An explicit locator freezes the source for transfer to that destination. Count accepted record revisions across the collection, including removals and excluding access decisions. Hash the ordered compact JSON array of `Stored` values with SHA-256. The checkpoint’s `definition` field is the SHA-256 digest of the complete compact collection definition. The private package contains `definition, checkpoint, records`. Verify its definition against the digest before importing. A directory switch discloses the digest and collection address to the IRS while the metadata and schema documents travel privately.

Verify the length and hash, the accepted schemas and the contiguous sequence per item. Verify every owner signature, request-bound network answer and provider acceptance. A different accepting host requires evidence of an earlier assignment revision for the same collection. A removed key cannot return. After `Package::verify`, use `require_live` to check a saved pin against the head at this cutoff. Earlier signatures remain independently verifiable. A dishonest host can withhold later history. The checkpoint attests to the host's account of the cutoff.

The import references the signed checkpoint by digest. Only `ReadyForSwitch` at the same revision with both signatures and a named destination can authorize the [conditional switch](../services/identity.md#move-a-collection-and-reopen-it). A backup yields `PendingReconciliation`. Neither transfers access decisions. Directory lookup, circuit admission and grants at the new service remain separate checks.
