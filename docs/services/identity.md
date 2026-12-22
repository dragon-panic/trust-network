# Identity Data Service

Mira keeps a film reference and a note in her watchlist. An edit to the note advances that entry by one revision. Her wallet signs the entry, the Identity Data Service (IDS) checks the signature and the [directory](directory.md) supplies the current key and placement. A reader can verify the saved edition reference without seeing Mira's pass, decryption key, media or playback checkpoint. The host sees the record contents. With [private values](../protocols/private-collections.md) it sees ciphertext and the outer signed fields. Clients validate the inner schema.

## Verify a published service profile

An exact `Descriptor` question names a subject and versioned profile at its publicly assigned IDS. The challenge-bound answer carries the stored signed record, original resolution and acceptance receipt or reports no matching record. `Authority::detailed_service` verifies these against the network and provider, then verifies the descriptor and route against the current credential. The [personal operator](../applications/tn-node.md) publishes its `ids/2` service statement separately from its route. A participant can [pin that statement](../applications/tn.md#remember-services-and-applications) without saving the endpoint.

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

## Public descriptors

The public collection uses the subject's own GUID as its collection GUID. A descriptor uses SHA-256 of the exact UTF-8 profile name as its key. Each record contains a signed `ids/descriptor/1` value. Publishing a new [IRS endpoint](directory.md#look-up-a-key-or-a-route) leaves all descriptor records and their digests intact. A service can omit this collection entirely. Discovery remains a separate opt-in service.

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
3. **Stage and verify.** The network operator runs `service-fixture operator permit-lookup HOME SUBJECT NAME READER`. The replacement runs `service-fixture operator import-collection IDS_HOME PACKAGE > HANDOFF`. It checks the source against the current directory and verifies the complete history before installing it in one event. The network operator withdraws temporary lookup permission with `service-fixture operator permit-lookup HOME SUBJECT NAME READER --withdraw`, including on failure. Confirm the signed import reports `ReadyForSwitch` at the exported revision.
4. **Switch one assignment.** The network operator runs `service-fixture operator switch HOME HANDOFF`. The IRS checks both provider signatures and the exact previous assignment, then advances that assignment alone. The new provider can now resolve it. If the reply is lost, resolve again before retrying. A stale handoff cannot advance it twice.
5. **Reopen.** Resolve the original collection with `Authority::open_collection` and use its `client()` to verify earlier acceptances. Compare the signed record with the saved reference. Mira must issue new grants naming the replacement. Check network admission and lookup visibility for each reader. Subscribers start with a fresh [snapshot and cursor](#follow-changes). Other collections keep their grants and cursors. The [photo example](../../tests/acceptance/collection_exit.rs) keeps both the photo and rating feeds running while moving the adjustments.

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

Use [tn put --stream](../applications/tn.md#submit-and-export-an-item-stream) or measure the source in the SDK with `trust_network::data::measure`. For large data, call `ResourceClient::submit_data` with the current assignment revision, a signed record and a reader. Stage frames carry the same signed submission and consecutive 128 KiB chunks. The local IDS accepts up to 1 GiB per streamed revision. The final Submit checks the complete byte count and digest, the current assignment, the caller's authority and the expected revision. A retry of the same signed revision recovers the original acceptance. An incomplete upload creates no readable item. The [operator](../applications/tn-node.md#optional-local-services) can arrange retention before committing the item.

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

A public query names one item and schema. The IDS signs the release sequence, exact edition and optional Merkle reader material or a suspension, assignment revision, network, observation time, deadline and challenge. It serves neither a listing nor private payload data. A fresh query and its route must share the caller's challenge. [Historical verification](../../crates/trust-client/src/public.rs) uses an exact pin and the credentials recorded at acceptance. A saved proof alone cannot supply missing Archive objects.
