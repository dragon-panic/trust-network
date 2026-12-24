# Identity Data Service

Mira keeps a film reference and a note in her watchlist. An edit to the note advances that entry by one revision. Her wallet signs the entry, the Identity Data Service (IDS) checks the signature and the [directory](directory.md) supplies the current key and placement. A reader can verify the saved edition reference without seeing Mira's pass, decryption key, media or playback checkpoint. The host sees the record contents. With [private values](../protocols/private-collections.md) it sees ciphertext and the outer signed fields. Clients validate the inner schema.

## Verify a published service profile

An exact `Descriptor` question names a subject and versioned profile at its publicly assigned IDS. The challenge-bound answer carries the stored signed record, original resolution and acceptance receipt or reports no matching record. `Authority::detailed_service` verifies these against the network and provider, then verifies the descriptor and route against the current credential. The [personal operator](../applications/tn-node.md) publishes its `ids/2` service statement separately from its route. A participant can [pin that statement](../applications/tn.md#remember-services-and-programs) without saving the endpoint.

## Save and reopen a film

Follow [Linux setup](../../GETTING_STARTED.md#build-on-linux) and run from the repository root. The lab assigns Mira's watchlist to the local IDS. Each command opens a fresh session. Keep the temporary directory private.

```sh
cargo build --locked --offline -p trust-tests --features trust-tests/service-fixtures -p trust-cli
work=$(mktemp -d)
v="$work/village"
k=target/debug/service-fixture
target/debug/trust-share init "$v"
sh tests/media/short.sh "$work/source"
"$k" publish "$v" "$work/source/film.m3u8" 'Night screening' "$work/edition"
key=$("$k" watchlist "$v" save "$work/edition" --note 'Friday')
"$k" watchlist "$v" open "$key"
"$k" watchlist "$v" save "$work/edition" --expected 1 --note 'Sunday'
"$k" watchlist "$v" list --limit 1
"$k" watchlist "$v" remove "$key" --expected 2
"$k" watchlist "$v" list
```

The first read shows revision 1 and Friday. The schema query shows the same key at revision 2 and Sunday. Removal signs revision 3. The final list is empty. The archive still holds the film under its own agreement. [Playing the film](../experiments/media-streaming.md#run-a-screening) requires separate authority.

## What is signed

The watchlist uses `Collection::named(owner, "media/watchlist/1")`. Take the first 16 bytes of SHA-256 of the UTF-8 name for the collection GUID. Keep the owner's GUID in the address. The service fixture verifies the publisher's signature on the edition and uses the SHA-256 of its entire signed envelope as the 32-byte item key.

The [fixed example](../../interop/identity_resources.json) includes a publisher-signed `edition`, a holder-signed `entry`, an exact `pin` and a signed `removal`. The value inside the entry is compact UTF-8 JSON with the following fields in order.

| Field | Example |
| --- | --- |
| `edition_schema` | `media/archive-webm-av1-opus/1` |
| `edition` | The same 32 bytes as the item key |
| `note` | `"Watch on Sunday"` |

The value travels as bytes inside the [signed record](../protocols/authorization.md#signed-bytes-and-references). A provider signs an `ids/accepted/1` receipt containing `record, resolution`, the digests of the two signed envelopes. The [SDK client](../../crates/trust-client/src/resources.rs) verifies the receipt, directory evidence, owner signature, item address and schema before returning the value. The service fixture also checks the edition key inside the value. The lookup proves which key and provider the IRS recognized at admission. An older record can still verify after a rotation.

## Open a collection

Use `service-fixture serve-ids NETWORK_HOME` as a subprocess endpoint for `with_channel`. Select the IDS credential from the trusted lab attachment and pass the channel, network credential and provider credential to [`resource_channel`](../../crates/trust-client/src/resources.rs). The [Service Host](../../services/service-host/src/endpoint.rs) checks the authenticated caller, addressed provider and interaction pattern. The service obtains fresh recognition for the owner and the exact assignment. A stale provider or placement revision cannot redirect a submission.

| SDK call | Decision |
| --- | --- |
| `define(definition)` | The owner selects one to 32 distinct versioned schemas for this collection. An identical definition can be repeated. |
| `describe(collection)` | Use list authority to retrieve the definition, including optional name and description. The reserved descriptor collection and undefined assignments return no definition. |
| `submit(assignment_revision, record)` | The signed revision implies the expected revision immediately before it. The first value expects zero. A successful reply pins the accepted revision by digest. |
| `withdraw(collection, claim)` | Send the owner's signed withdrawal to this IDS. Return the [verified receipt](../protocols/authorization.md#deliver-a-withdrawal) for the exact grant. Retry the same claim after a lost reply. |
| `read(item, schema)` | Return a verified current item. An absent or removed key is unavailable. |
| `list(query)` | Filter the current entries by optional schema and [link target](../protocols/service-profiles.md#link-an-extension) and return up to six in bytewise key order. Pass the last returned key as `after` when `next` is present. |

Queries use independent read snapshots. Current pages can change between requests. The [Rust record validator](../../crates/trust-protocol/src/resources.rs) limits inline values to 32 KiB. A page of six such values including their signed receipts fits the [1 MiB transport frame](../../crates/trust-transport/src/lib.rs). A signed `Digest` can identify content of any practical size. Reading that record returns the digest alone. The current IDS client has no operation to stream the underlying bytes.

Each private collection has its own [event stream](../../services/identity/src/collections.rs) and a quota of up to 1,024 accepted revisions including removals. A provider can offer a lower limit. A full collection leaves the directory available. [Roll over private records](../applications/private-collections.md#roll-over-a-collection) at a verified cutoff.

## Follow changes

Use [separate grants](../protocols/authorization.md#delegate-access-to-identity-resources) for reading and subscribing. The [player example](../applications/first-application.md#open-one-film-in-another-application) gives one delegate access to a single item. A society following the list calls `snapshot(Target::Collection(list))`. The IDS returns one opaque cursor and, with list access, the first page as of that cursor. A notice-only subscriber gets no page. Use `continue_snapshot(target, cursor, after)` with each page's `next` key to complete the same view. A concurrent edit appears in the next poll.

Call `poll(target, cursor)` for up to six notices in commit order. Each `ids/change/1` notice contains the item address, revision and change kind (`Created`, `Replaced`, `Removed` or [`Left` for a link filter](../protocols/service-profiles.md#resource-references-and-named-links)). Fetch current values separately with read authority. A poll with no changes returns the same cursor. Retrying from an older cursor can repeat notices. Deduplicate by item and revision, and store the returned cursor after processing the batch.

A cursor belongs to the caller, network, host, assignment revision and target. Only changes to that target advance it. Resume across up to 64 matching changes, including removals. After expiry or a change of host, take a fresh authorized snapshot and reconcile local entries. The provider keeps older revisions for conditional retries. It exposes no journal positions or hidden counts in these replies.

## Competing edits and lost replies

When two signed edits both expect revision 3, the service checks each under the same collection lock. Exactly one becomes revision 4. Keep the signed record until the outcome is known. An identical retry returns its original exact reference without appending an event, even after a restart. Different contents at the same revision produce a conflict. Read the current entry before deciding whether to prepare another edit.

A removal keeps the signed history and retires the address. A delayed edit cannot restore the record. The provider prevents schema substitution at an existing key.

## Host a group roster

The local IDS serves [direct membership](../protocols/authorization.md#check-a-group-before-delivering-an-edition) under `group/1`. Keep the group's signing credential with its signer. Give the instructor permission to submit approved changes and the relying service permission to check eligibility. Grant roster listing and change history separately. The [service](../../services/identity/src/group.rs) checks the assignment and the signed change before committing it. Its operator can see the membership and the eligibility requests.

## Host a workshop channel

The [channel profile](../protocols/channels.md) separates the workshop’s control collection from each speaker’s stream. The assigned control provider holds the plaintext content keys and opaque discovery addresses. Its operator can read every message for which it has ciphertext and a key. A speaker’s provider receives a signed encrypted record and asks for a fresh decision on the local network. It learns the channel, author, sequence, reply links, sizes and timing. A control outage or a missing membership answer supplies no new authority.

Each author retains their original provider’s acceptance evidence across an [ordinary handoff](#move-a-collection-and-reopen-it). Channel messages use the restricted profile for contribution, follow, reading and attachment data. An owner export includes the ciphertext for each live attachment. A signed withdrawal closes every new range request and excludes the attachment from later transfers. Ordinary reader grants and public releases cannot turn the encrypted channel history into a public collection.

For setup, removal and rotation see [Change the workshop](../applications/channels.md#change-the-workshop). The [offline exercise](../experiments/channels.md) includes two author providers, an unavailable source and a separate workshop release.

## Contribute an ordered batch

Use [`ids-contributions/1`](../../crates/trust-protocol/src/contributions.rs) for a new collection on a local operator. A contribution is immutable. Send a correction as a later contribution. Ordinary `ids/2` collection creation, replacement, removal and transfer cannot operate on this model. There is no implicit conversion. [The SDK](../../crates/trust-client/src/routing.rs) requires a restricted opening for both the current placement and the contribution service. Reader links cannot open this profile.

The owner creates the log with a versioned outer schema, capacity in batches (1 to 1,024) and a retry interval (1 to 86,400 seconds). Use `contributions::limit(collection, &["DefineLog"])` and `Authority::open_contributions`. Check the returned route before signing the change. Bind each administrative instruction to this route and a fresh operation ID. Save the signed instruction before the call and check the provider's signed answer. The [two-writer example](../../tests/acceptance/contributions.rs) shows enrollment, outbox files and recovery.

Each writer needs a separate enrollment, permission to locate this collection and permission to open the service. The owner signs an Append grant for that caller, service and collection. The surrounding approval binds a fresh opaque stream ID, a lifetime allowance of up to 32 MiB of value bytes and a rolling limit of 1 to 1,024 batches per 60 seconds. At most 128 stream IDs can be issued including closed streams. Closing a stream ends future delivery and retry authority. A fresh approval needs a new stream and issuance. The IDS evaluates the grant through its inclusive expiry on the provider's clock.

For [private values](../protocols/private-collections.md) give each stream its own sealing key. The producer signs a statement covering the assignment, grant, stream, sequence, schema and ordered value digests. The [trusted owner signer](../../src/contribution_signer.rs) checks that statement against the selected producer and application schema before sealing and signing. The first sealed value carries the producer's signed evidence. The producer need not hold the owner signing or sealing keys. Restore issued batches in order before resuming a signer after restart. Keep the outbox and recovery keys protected. Applications interpret the inner bytes. The provider sees the outer schema, record addresses, sizes, caller and submission timing.

Start at sequence 1. A batch carries 1 to 16 inline records, up to 32 KiB of value bytes and 192 KiB of compact batch JSON. Each revision-one record has its own owner signature. The owner also signs the ordered batch. The IDS checks both signatures and the current submitter independently. A malformed member, sequence gap, lack of authority or quota refusal consumes no position. Split larger work into separate batches and track the confirmed prefix.

The [service](../../services/identity/src/collections/contributions.rs) checks retries before applying limits for a new batch. During the inclusive retry interval, the same authorized instruction receives the same signed digest receipt. A changed instruction at the same sequence conflicts. After the interval, the stream cutoff still prevents reuse. The service reports uncertainty about the old bytes. A receipt says nothing about another writer's position. If the assignment or signing key changed, check the old result separately before authorizing new work.

The owner can request `History` after a commit index, starting at zero, in pages of up to four signed batches. Each change to authority, policy, content or freeze state advances one collection index. A successful no-op can leave durable retry evidence without advancing it. A policy edit checks the reviewed policy revision. A freeze checks the complete reviewed head and stops writes. Independent appends need neither. A page can skip administrative positions. The signed page binds the request, policy, head and ordered entries. Each batch retains its own member order. The [race tests](../../features/services/contributions.feature) use the same operations for weather and activity observations.

### Follow one writer

The owner signs a `Share` change enclosing a reader grant and an optional stream ID. The service checks both the circuit limit and the live grant on every request. A stream-specific reader must name that stream. A grant for `Appended` permits polling for signed batch digests. A grant for `ReadBatches` permits retrieving signed bodies. Issue either right or both. Withdraw a grant with `Unshare` and its exact reference. Copies already delivered and the keys to open them remain separate concerns.

Start a [read](../../crates/trust-protocol/src/contributions/feed.rs) with no cursors and a limit of one to four batches. Keep the returned `through` fixed. Pass each `next` as `after` until the page has no continuation. Verify the provider signature and request digest, each receipt, the owner credential against an independent pin, and the stream order before installing the snapshot. Each receipt binds the exact signed batch. A provider signature on a page attests to order and coverage. It cannot establish the truth of a producer's observations.

Poll `Notices` from the last complete cutoff. Without an initial cursor the first poll establishes a starting point. Each subsequent poll advances over at most four visible digests. Follow `more` for further changes. Use the returned cutoff for a bounded read starting after the previous one. A [cursor](../../services/identity/src/collections/contributions/feed.rs) belongs to one caller, route and stream selection. Hidden activity leaves it unchanged. A poll or new read can resume after up to 64 later visible batches. A paged snapshot may enumerate older entries until its fixed cutoff itself ages past that boundary. On a stale cursor, mark coverage incomplete and start a fresh authorized snapshot. Keep the last verified cutoff visible during recovery.

### Retain or summarize a prefix

The [retention terms](../../crates/trust-protocol/src/contributions/retention.rs) are optional. With no agreement a full log refuses another batch. The owner sends `Retention` under SetRetention with the expected policy revision. The new terms apply to existing batches as well as new ones. The IDS refuses a byte ceiling below current use. A policy change invalidates an earlier retirement preview. Finish or cancel outstanding preparation before changing policy.

| Limit | How the local operator applies it |
| --- | --- |
| Capacity and bytes | Set 1 to 1,024 active batches and up to 32 MiB of inline value bytes including sealed envelopes. Provider installation limits also apply. The writer's separate lifetime allowance never refills. |
| Protected history | Keep at least `minimum_batches` of the newest batches, below the agreed capacity. Each eligible batch must also be at least `minimum_seconds` old in whole seconds since IDS acceptance. |
| Age | An optional `expire_seconds` must be positive and at least the protected age. At or after that age, a provider maintenance run can retire the eligible prefix. A pending replacement or required summary prevents automatic expiry. The owner's affirmative retirement can use the shorter protected age. |
| Replacement | Reserve one separately staged batch of up to 32 KiB even when the active log is full. The committed replacement must fit with all remaining batches. Allow at most 16 active summaries. |

Check `History.preview` for remaining quota, the first batch's age boundary and the eligible range. The minimum count still applies at that time. Each page includes the IDS acceptance times, active summary references and an epoch identifying the latest retirement. A missing prefix with no acknowledged summary sets `omitted`. Keep a gap visible even after later summaries arrive. An authorized reader can see only its own coverage change. A retirement in another stream leaves a filtered cursor alone.

1. Read the same owner history through a fixed head. Restart if the signed head changes between pages. Choose a nonempty eligible prefix. [Range](../../crates/trust-protocol/src/contributions/retention.rs) binds policy revision, previous epoch, last input position and a digest of every input index, acceptance time and signed batch reference in commit order.
2. Use a separate summary writer. Have the trusted client check the inputs and obtain the owner's signatures on the sealed result. With PrepareSummary the owner signs `Prepare` naming the range, versioned method, stream grant and exact batch digest. A later append outside that prefix can still succeed. The writer can deliver just the prepared digest on this stream. The owner can use CancelReplacement before acceptance.
3. Submit the prepared batch and verify its receipt. It stays out of the active view during recovery. The owner signs `Retire` under RetireBatches with the identical range and replacement digest. Only that decision makes the summary visible and ends historical reads of its inputs. Without a summary, explicitly select no replacement. The IDS refuses that choice when a summary is required. See the [private activity example](../protocols/activity.md).
4. The local operator runs [`Collections::maintain_contributions`](../../services/identity/src/collections/contributions/retention.rs) to evaluate age, verify retained payloads, repack the private journal and collect unused files. There is no timer. Retry maintenance after an interruption. The provider needs filesystem support for `fallocate`. It reserves the encoded summary file at submission and reserves both the new journal checkpoint and bounds file before writing the replacement. The previous durable journal stays authoritative until the bounds change. A [full filesystem](../../tests/sandbox/README.md#exercise-a-full-filesystem) can prevent staging or delay cleanup. Leave room for the old and new files, directory metadata and recovery. Check actual disk usage separately from value quota.

The journal checkpoint keeps authority decisions, writer cutoffs, active references and retry evidence while needed for receipts or rate limits. The append retry deadline does not expire administrative decisions. Even a successful change that leaves the policy untouched retains its signed answer in the local journal. Retry that same instruction to recover it. A fresh operation ID uses more space. A move closes the old route and does not migrate the administrative retry service. The provider offers no fixed physical size guarantee. Reclamation here cannot erase a device copy, a backup or an independent Archive term. For relocation use the [frozen contribution handoff](../protocols/contribution-transfer.md). At the replacement IDS, maintenance waits for the first authorized post-switch change.

## Public descriptors

The public collection uses the subject's own GUID as its collection GUID. A descriptor uses SHA-256 of the exact UTF-8 profile name as its key. Each record contains a signed `ids/descriptor/1` value. Publishing a new [IRS endpoint](directory.md#look-up-a-key-or-a-route) leaves all descriptor records and their digests intact. A service can omit this collection entirely. Discovery remains a separate opt-in service.

One provider can host [the same descriptor address for two networks](../../features/network/key_recognition.feature). It selects a history by the pinned network credential, including its public key. The same rule separates [private records, cursors and grants](../../tests/integration/identity_resources/collision.rs). An open circuit from Home cannot act at Workshop even if both networks use the same GUIDs. Each provider endpoint selects its own network at setup.

## Choose a destination and combine results

A collection definition lists the schemas that host accepts. The application keeps a local [`routing::Catalog`](../../crates/trust-client/src/routing.rs) of known definitions and their groups. This lets Mira choose a calendar before sending an event anywhere.

* Register both calendars with `catalog.add(definition, "scheduling")`. Preview the group with `catalog.select(mira.id(), Some("scheduling"), None)`. For a schema group use `catalog.select(mira.id(), None, Some("calendar/event/1"))`. Each result is a concrete collection under Mira’s identity. Review each proposed placement separately. Adding a definition cannot change an existing assignment.
* For an owner edit call `edit.save(&catalog, &authority, &mira, None)`. One eligible destination or a configured default selects the collection. Otherwise `Save::Choose` returns the candidates without a network call. An explicit selection such as `Some(studio)` takes precedence over a household default. An incompatible choice fails locally.
* To follow both calendars, pass `[household, studio].map(|c| Target::schema(c, "calendar/event/1"))` to `authority.snapshots(&mira, targets)`. Each source retains its target and either a snapshot or an error. Mark a failed source incomplete. A notice-only snapshot carries no bodies. Keep each successful cursor with its own target and use it with [the same filter](#follow-changes) for subsequent pages and polls.
* To read Jo's rating, select **Jo’s** ratings collection and use a [link filter](../protocols/service-profiles.md#link-an-extension). The photo provider learns nothing about that request. A photo viewer that needs no ratings can skip the lookup.

Each snapshot has its own cutoff. No transaction spans the hosts. See the [routed calendar scenarios](directory.md#route-two-private-calendars).

## Move a collection and reopen it

Run this example from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux). It creates a network and two IDS processes with separate homes. The [three scenarios](../../features/network/collection_exit.feature) run 19 steps. The first keeps a writer connected during a move and then rotates Mira’s key. The second moves only a photo recipe. The third restores a stale backup and reconciles it when the original host returns.

```sh
cargo test --locked --offline --test spec -- --input features/network/collection_exit.feature
```

The [operator fixture](../../tests/acceptance/resource_operators.rs) runs the commands below. In an existing installation use the exact collection name, such as `media/watchlist/1`. Mira needs her own attachment directory (`NETWORK`) and private wallet (`WALLET`). The network operator uses its own `HOME` and public credential files for Mira (`SUBJECT`) and the new IDS (`READER`). The replacement operator uses its own `IDS_HOME`. Share the package privately. It includes earlier values and signed removals, even for entries absent from the current list.

1. **Check the destination first.** Agree on schemas, quota for all revisions and access terms. Enroll the replacement, authorize its circuits and verify its endpoint. The destination file is a JSON [locator](../protocols/authorization.md#directory-evidence) with the new IDS credential and absolute access point. Choose a provider with no previous copy of this collection or a compatible pending backup. A final export freezes the source even if the file transfer later fails. There is no automatic timeout or command to undo that choice.
2. **Close the source.** Mira runs `service-fixture operator export-collection NETWORK WALLET NAME PACKAGE --destination LOCATOR`. The source orders the freeze against competing edits under the collection lock. A preceding edit enters the signed checkpoint. Later edits, normal reads and polls stop there, including requests on open circuits. The owner can repeat the export to the same destination while the assignment is current. The SDK's `export` reads history in pages of up to six records and verifies the [checkpoint](../protocols/authorization.md#verify-a-collection-handoff) before returning the package.
3. **Stage and verify.** The network operator runs `service-fixture operator permit-lookup HOME SUBJECT NAME READER --operation ALLOW_ID`. Keep a distinct UUID for each lookup decision and reuse it for retries. The replacement runs `service-fixture operator import-collection IDS_HOME PACKAGE > HANDOFF`. It checks the source against the current directory and verifies the complete history before installing it in one event. The network operator withdraws temporary lookup permission with `service-fixture operator permit-lookup HOME SUBJECT NAME READER --operation DENY_ID --withdraw`, including on failure. Confirm the signed import reports `ReadyForSwitch` at the exported revision.
4. **Switch one assignment.** The network operator runs `service-fixture operator switch HOME HANDOFF`. The IRS checks both provider signatures and the exact previous assignment, then advances that assignment alone. The new provider can now resolve it. If the reply is lost, resolve again before retrying. A stale handoff cannot advance it twice.
5. **Reopen.** Resolve the original collection with `Authority::open_collection` and use its `client()` to verify earlier acceptances. Compare the signed record with the saved reference. Mira must issue new grants naming the replacement. Check network admission and lookup visibility for each reader. Subscribers start with a fresh [snapshot and cursor](#follow-changes). Other collections keep their grants and cursors. The [photo example](../../tests/acceptance/collection_exit.rs) keeps both the photo and rating feeds running while moving the adjustments.

If the import reply goes missing, [repeat the import](../../tests/integration/identity_resources/import.rs) with the same package. The replacement verifies the signed checkpoint, definition, history and payloads, and compares the backing sources with those accepted for that checkpoint. It must still be able to resolve the assignment. Before the switch this can require new temporary lookup permission. After the switch the replacement can resolve its own assignment. Only the original source assignment or the exact next assignment to this replacement qualifies. A matching receipt returns without reinstalling bytes or changing newer records. A pending backup retains its original receipt after a final import supersedes it.

The service fixture reports each live external edition reference on standard error during export. A saved entry identifies the edition. It carries no film, pass, decryption key, archive contract or output checkpoint. An unavailable archive can leave the film unplayable after a successful move. The provider signs custody evidence for the records alone.

## Recover from a backup

Omit `--destination` to create a backup while edits continue. A replacement can check this package with the same temporary lookup permission and import command. Read `import.body.verified_revision` and `import.body.status` in the output. A checkpoint through revision 8 proves the eight accepted record changes attested by the provider. In the [recovery case](../../tests/acceptance/collection_exit.rs), revision 9 removed an entry. The backup alone gives no warning that it happened.

The replacement reports `PendingReconciliation` and suspends ordinary reads and writes. The IRS refuses a switch. Recover the source, obtain a final export to this provider and repeat the import. The definition must agree and the earlier records must be an exact prefix. If a final cutoff cannot be established or histories diverge, the operators must resolve the gap outside this procedure. No automatic merge or forced promotion is available. [Compare transfer and player costs](../experiments/identity-resources.md).

## Run the checks

```sh
cargo test --locked --offline --test spec -- --input features/services/identity_resources.feature
cargo test --locked --offline --test spec -- --input features/network/event_history.feature
cargo test --locked --offline --test spec -- --input features/services/resource_access.feature
cargo test --locked --offline --test identity_resources
```

The [resource cases](../../features/services/identity_resources.feature) exercise the schema filter, racing edits, restart, removal, independent advertisements, rotation on an open circuit, provider quota and a full page over a subprocess channel. The [history cases](../../features/network/event_history.feature) also cover partial event files and a missing revision.

## Portable value schemas

An owner can include signed [schema documents](../../crates/trust-protocol/src/resources/schema.rs) in a definition. Each `ids/schema/1` statement has a versioned `name`, an `encoding` and a sorted `relations` map. The signature identifies the issuer. The owner chooses the document and pins its exact signed envelope with SHA-256 in `Content::Document.definition`. A client with a separate issuer policy should check that credential too. An ordinary application-defined schema name can still be used without a document.

The built-in schema parser bootstraps these statements. `Bytes` denotes opaque data. `{"Json":shape}` uses a closed JSON Schema vocabulary. In signed field order each shape has a required `type`, optional `description`, sorted `properties`, `required`, `additionalProperties` and `items`. Omit empty descriptions, maps and lists. Object fields follow their declared types. Required names must be unique and declared. Extra fields are allowed unless explicitly forbidden. Arrays require one item shape. Primitive types are string, number, integer (signed or unsigned 64-bit integer syntax), boolean and null. Unsupported keywords including remote references fail. Depth is bounded to 12 levels below the root, a statement body to 16 KiB and a complete collection definition to 96 KiB.

The IDS checks the schema at submission and import. The SDK's `client.schema(&stored)` uses the item's read authority and checks the stored evidence, document signature, name, digest and value. Collection list authority is required for a full description. A name conflict requires choosing the intended collection. [Define and inspect a collection](../applications/tn.md#define-a-collection).

## Recover the operator and its local collections

An [offline final cutoff](../applications/recovery.md#planned-retirement-and-continuity) signs the complete file sequence and archive commitment with both operator credentials. The operator checks the exact histories before publishing the restored installation. The IDS suspends inherited grants, including those for missing readers. An unfenced earlier copy remains isolated even if its records verify. For a surviving remote collection, check its provider, current assignment, lookup permission and service grant again. Recovery supplies no right to change another provider's state.

## Read signed item data

Use `ids/2`. The [owner's record](../../crates/trust-protocol/src/resources.rs) signs the item, schema, revision and content. For `Content::Data(Payload)` the payload fields are the complete length and SHA-256. Inline values, documents and linked values sign the same two fields in `inline` alongside the actual value. Hash the exact byte sequence submitted, including the entire envelope of a sealed value. A bare digest is a reference without a byte reader.

Use [tn put --stream](../applications/tn.md#submit-and-export-an-item-stream) or measure the source in the SDK with `trust_network::data::measure`. For large data, call `ResourceClient::submit_data` with the current assignment revision, a signed record and a reader. Stage frames carry the same signed submission and consecutive 128 KiB chunks. The local IDS accepts up to 1 GiB per streamed revision.

Only the complete payload has a signed digest. Before assembly, the same caller can [replace a staged frame](../../services/identity/src/collections/data.rs) at its offset for that signed record. If the last frame is wrong, Submit fails and the caller can correct it. Staging creates no readable item or change notice. Submit checks the complete byte count and digest, the current assignment, the caller's authority and the expected revision. The [operator](../applications/tn-node.md#optional-local-services) can arrange retention before committing the item. A retry of an accepted signed revision recovers the original reference without repeating placement.

A fresh `Read` returns `Item { metadata, data }`. The metadata carries the signed record, the lookup and IRS decision at acceptance and the IDS receipt. The authenticated reply selects a byte stream or a supplier GUID and encrypted index root. Only the latter contains the key for decoding that transport layout. Application encryption remains independent. For ordinary `Content::Data`, a new layout changes neither the signed record digest used in an exact link nor the payload digest. Lists and change notifications contain no streamed data or delivery link.

Call `open_item` on a client for the assigned collection. Inspect `metadata()`, `pin()` and `data()` before approving a disclosure. Pass `&()` to `copy` to permit only direct IDS frames. For a link, construct an [Archive pool](../../crates/trust-archive-client/src/pool.rs) with the selected supplier GUIDs. The reader accepts an output sink for either path. Keep output provisional until `copy` succeeds. A write error cancels the read. A partial `range` can verify individual CAS blocks but leaves `verified()` false. A changed revision cannot be spliced into an open read. [Outside client](../../tests/architecture/consumer/src/main.rs) · [Delivery scenarios](../../features/services/item_data.feature)

An export contains the history and one backing per streamed revision in history order. For direct data it includes verified bytes. For linked data it includes the delivery link, allowing a move with the supplier offline. The new host checks the signed history and direct bytes. Treat a linked revision as untested until its complete data verifies. Access grants remain local to the previous provider. Reissue selected grants at the new one.

## Pin a Merkle edition

The operator can [buy an explicit seed term](../applications/tn-node.md#buy-a-seed-term-from-the-publishing-ids) for an accepted edition. Acceptance alone gives no retention deadline.

Use [MerkleV1](../protocols/merkle-archives.md) when a reader needs a publisher-authenticated range. Pack the submitted bytes with `cas::merkle::pack`. Keep the returned share private. Deliver its `data::reader_material` only to authorized recipients. Sign `Content::MerkleV1 { payload, root: share.root, previous }` and use `submit_data`. The host keeps the submitted bytes for direct reads and transfer. Its automatic encrypted-index placement policy applies only to ordinary streams. Arrange [Archive storage](archive.md#authority-and-ordering) for the exact objects separately.

On a fresh authorized read use `reader.edition(&material)` with the selected [supplier](archive.md#read-a-pinned-manifest). The IDS provides the record and its own stream. Anyone with access to the record can see the root. For a private item submit sealed bytes. An export carries the signed commitment and the submitted stream. Keep the exact stored objects and reader material independently to restore the pinned tree. A fresh encryption would change the root.

For an offline copy keep the exact pin, signed record and independently recognized publisher credential. Call `data::Edition::open(&pin, &record, owner, &material)` and supply local objects by hash. Use a fresh lookup and authorized read to resolve the current IDS head. A [public release](#release-an-exact-public-edition) can select an earlier accepted edition. See the [provider move](../../features/services/merkle_editions.feature).

## Preferred tracker on an item read

An authorized `Item` reply with Archive backing or a signed Merkle root can carry an optional `tracker_v1` field. It names one preferred tracker GUID and can relay a signed service overload notice. The [local operator](../applications/tn-node.md#run-a-local-tracker) supplies this field after authorization. No tracker request runs in the item transaction. Ordinary direct byte streams omit it. The hint stays out of the signed revision, stored backing and export package. After a move the next authorized reply uses the destination's policy. The [reader decides](archive.md#read-through-a-preferred-tracker) whether to reveal the hint to an Archive.

## Release an exact public edition

The [public commands](../applications/publications.md#release-an-inline-selection) use a named collection. The owner first clears the exact assignment for disclosure at the IRS. The IDS compares the signed public route with its fresh placement check. It releases only the specified accepted head, with its original IRS request, signed answer and provider receipt. An acceptance under another placement cannot be released on this path. After a move accept a new edition at the new provider. The release sequence begins at one for the new placement.

The [decision history](../../services/identity/src/collections/public.rs) records each release and suspension under its item and expected sequence. The recognized owner can recover the original signed proof while this collection and placement remain active. Supply the same schema and exact release, including reader material, or the same suspension. Changing the choice for that sequence conflicts. A refused change consumes no sequence. Recovery preserves the original challenge and expiry even when a later decision has changed what readers see.

A public query names one item and schema. The IDS signs the release sequence, exact edition and optional Merkle reader material or a suspension, assignment revision, network, observation time, deadline and challenge. It serves neither a listing nor private payload data. A fresh query and its route must share the caller's challenge. [Historical verification](../../crates/trust-client/src/public.rs) uses an exact pin and the credentials recorded at acceptance. A saved proof alone cannot supply missing Archive objects.
