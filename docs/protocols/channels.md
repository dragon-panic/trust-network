# Private channel records

Mira posts a picture. Jo replies from a different IDS. Mira withdraws the picture before Lee returns. Jo's reply still names the exact post. Lee can verify both signatures and the withdrawal without fetching the picture.

The [channel profile](permission-inventory.md) runs at an IDS. One workshop controls the [definition](../../crates/trust-protocol/src/channel.rs). Each author writes a separate ordered stream of [events](../../crates/trust-protocol/src/channel/event.rs). A [Directory watch](../services/record-directory.md#watch-a-private-topic) can indicate which stream changed. It gives no authority to read a post or acquire a key.

## Reproduce the bytes

The [independent writer](../../interop/channels.py) uses Python and libsodium. It produces direct and nested workshop decisions, a group inclusion, an encrypted post, binary attachment, reply, withdrawal, two authors' placement evidence and their providers' acceptance receipts. The [fixture](../../interop/channels.json) includes disposable secrets and fixed nonces. Use fresh random secrets and nonces in operation.

Run from the repository root after [setup](../../GETTING_STARTED.md#build-on-linux).

```sh
python3 -B interop/channels.py | cmp - interop/channels.json
cargo test --locked --offline -p trust-tests --test authorization channel_vectors
```

Expect no difference and five passing [tests](../../tests/integration/authorization/channel_vectors.rs). The reader recovers `Agua en la cocina.`, `¿Sigue lloviendo?`, an empty withdrawal message and seven attachment bytes. It rejects a different network key under the same GUID, a substituted receipt, misaddressed records and altered ciphertext. The fixture covers signed records and their encoding. Live membership checks run separately in the [workshop scenario](../../features/services/channels.feature).

## Derive the addresses

Use the [signed JSON convention](authorization.md#signed-claims). In the expressions below, `J(x)` is compact UTF-8 JSON in the indicated field order with null optionals, and `H(bytes)` is SHA-256. Substitute values for variables before encoding. Use arrays of unsigned bytes for GUIDs, credentials' keys, digests, signatures and ciphertext. A signed reference hashes the full envelope including the signature.

| Value | Derivation |
| --- | --- |
| Channel | Object with `network, id`. Pin the full workshop credential and allocate a fresh GUID. |
| Channel address | `H(J(["tn/channel/1",channel]))` |
| Workshop control collection | Subject is the network GUID. Take the first 16 bytes of `H(UTF8("tn/channel/1"))` for the collection GUID. |
| Author collection | Subject is the author GUID. Take the first 16 bytes of `H(J(["tn/channel-event/1",channel]))` for the collection GUID. |
| Event item | Object with `collection, key`. The collection contains `subject, collection` as above. The key is `H(J(["tn/channel-event/1",operation]))`. |
| Pin | Object with `author, operation, digest`. Use the author GUID, operation GUID and signed IDS record reference. |

Take the first 16 digest bytes unchanged. The control collection is shared by the workshop's channels. The channel address survives changes of title, administrator, topic and content key. Two authors share a collection GUID for this channel and have different full collection addresses. An author can choose a fresh work GUID before selecting a destination. A correction keeps the work GUID and advances the work revision in that source. A reply retains its original pin.

## Verify a workshop decision

Verify an Ed25519 envelope under `tn/channel/1` with the pinned workshop credential. Its body in order is `channel, provider, revision, actor, title, administrator, moderators, readers, writers, observers, discovery, history, order, retention_days, key, topic, status, hidden`.

- The provider and discovery service are credentials. The actor, administrator and moderators are local GUIDs. Check the named actor against the circuit. The workshop creates revision 1 as `Active` and signs each consecutive successor. The administrator may change policy. Only the workshop can appoint another administrator. Moderators may change the title and the list of hidden pins.
- A title starts with `#`, contains no control characters and occupies 2 to 128 UTF-8 bytes. Allow at most 32 moderators and 256 hidden pins. The order is `AuthorStreams`. Retention is a positive number of days. The signed term alone cannot establish when an operator erased a file.
- Each audience has `identities, groups`. Allow up to 128 distinct local GUIDs and 16 groups with distinct GUIDs. A direct group has `id, provider`. The provider is a credential. An explicit identity or one positive [membership check](authorization.md#check-a-group-before-delivering-an-edition) suffices. An unavailable group supplies no permission.
- The key and topic fields are separate SHA-256 commitments to independent 32-byte secrets. The [control IDS](../../services/identity/src/collections/channel/control.rs) holds the raw secrets. Readers request a key with `Open`. Observers request the current topic with `Observe`. Check the returned secret against its own commitment. Announcing or observing at the Directory still needs the corresponding Directory permission.
- History is fixed at creation. `IncludeEarlier` lets current readers request earlier keys by commitment. `FromAdmission` requires individual readers, a fresh key when the reader list changes and uninterrupted listing since the requested key generation. A retired key or topic cannot be reintroduced. `Rotating` suspends reads, follows and publication. `Retired` ends participation and precludes another revision. Earlier downloads remain usable by their holders.

## Include a local group of readers

The workshop can let Thursday Class include Visiting Students. First give the control IDS CheckMember on both local groups. Use original assignments at that same operator. Have Thursday Class itself sign a `tn/group/1` change under SetAccess with action `{"Nest":{"group":guid,"enabled":true}}`. The GUID identifies Visiting Students in the workshop. Use false to remove the edge. An ordinary admission of a group identity never creates an edge.

The workshop signs a successor definition in which the Thursday Class entry under `readers.groups` ends with `"nested":true` after the provider. Omit that field for direct membership. A writing or observing audience cannot opt in. An editor grant and an ordinary CheckMember query remain direct. Any group that can add a child along this path can affect who reads this channel.

For each opted-in root, the [reader check](../../services/identity/src/group/nested.rs) visits up to 16 groups breadth first, counting the root and skipping repeated GUIDs. A group has up to 16 children ordered by GUID. The operator checks each visited assignment through its own IRS and checks its permission against that roster. It accepts a direct seat or unexpired local visit and rechecks the path revisions. A missing grant, failed check or budget limit supplies no permission through that path. A personal grant remains independent. See the [cycle and removal trial](../experiments/nested-readers.md).

## Sign and encrypt an event

Choose a fresh operation GUID once. Preserve the exact signed event and encrypted attachment for retries. The [header](../../crates/trust-protocol/src/channel/event.rs) fields in order are `channel, author, operation, sequence, terms, key, kind, attachment`. Use the signed definition reference for `terms` and copy the content key commitment into `key`. Start each author's sequence at 1 and increment it for every event, including withdrawals.

1. Encode `kind` as `{"Post":{"work":guid,"revision":1,"reply":null}}` for a new work. A reply substitutes a complete pin for null. Each later revision of that work increments the number by one. A withdrawal uses `{"Withdraw":pin}` for a prior, still available post by the same author and carries no attachment.
2. Use [XChaCha20-Poly1305-IETF](../../crates/trust-crypto/src/aead.rs) in combined mode under the 32-byte content key. Prefix each ciphertext and its 16-byte tag with its own random 24-byte nonce. For a binary attachment use associated data `J(["tn/channel-attachment/1",channel,author,operation,kind])`. Put the resulting envelope's `length, sha256` in the header's attachment field. Use null for no attachment. The encrypted length must be 40 bytes to 64 MiB inclusive.
3. Encrypt up to 4,096 bytes of UTF-8 text with associated data `J(["tn/channel-event/1",header])`, including the completed attachment field. Encode the event as `J({"header":header,"ciphertext":bytes})`. The author and source provider can see header fields including reply links and attachment size. The workshop key holder can decrypt the content.
4. Sign an [IDS record](../../crates/trust-protocol/src/resources.rs) as the author under `ids/record/2` with `item, schema, revision, content, inline`. Use schema `tn/channel-event/1`, record revision 1 and `{"Value":eventBytes}` for content. The value is an array of at most 32,768 bytes. The inline commitment gives `length, sha256` of these exact bytes. Compute the pin only after signing.

## Check acceptance and resume

Resolve the private assignment and use a [restricted circuit](authorization.md#open-a-restricted-circuit) for `channel/1`. The [client](../../crates/trust-client/src/routing/channel.rs) uses a local IDS, one operation per circuit. Control operations use a `Channel` reference to the channel address and require the original control assignment at revision 1. Source operations use the author's [IdsCollection reference](authorization.md#address-an-identity-resource). The [source IDS](../../services/identity/src/collections/channel.rs) requests a current workshop check for each use. An operation that passed its check may finish. The source checks the current signed terms and key commitment before accepting a new event.

| Action | Permission | Result |
| --- | --- | --- |
| `Revise` | ReviseChannel | Reference of the accepted workshop decision |
| `Open` | OpenChannel | Signed definition and authorized content key |
| `Observe` | ObserveChannel | Signed definition and current topic |
| `Check` | CheckChannel | Current signed decision for an assigned source checking a caller |
| `Store` | StoreAttachment | Stage a signed event's encrypted attachment in 128 KiB ranges, with a shorter final range as needed |
| `Append` | Contribute | Accept the next event or return the prior evidence on an exact retry |
| `Page` | ReadChannel | Up to six accepted events after the supplied pin, or from the beginning for null |
| `Part` | ReadAttachment | A selected encrypted range subject to current access and withdrawal checks |
| `Follow` | SourceChanged | Latest pin after the supplied position, or null |

A stored event contains `record, lookup, resolution, receipt`. Verify the network's `irs/resolution/1` against the lookup, the author's `ids/record/2` against that credential and the expected item, and the accepting provider's `ids/accepted/1` against the signed record and resolution references. Use [Stored::verify_at](../../crates/trust-protocol/src/resources/transfer.rs) with the current assignment when reading after a move. The original receipt attests acceptance. It carries no roster snapshot. A channel handoff carries all inline events and the encrypted bytes of every live attachment. Use the verified withdrawal history to exclude withdrawn attachments.

Verify every record and the expected next sequence before saving an author's cursor. `Event::decode` checks the event's structure and address. Signature and assignment checks are separate. Verify the complete encrypted attachment's length and digest before authenticating and releasing its plaintext. A withdrawal stops new attachment reads. The inline event and the withdrawal remain in the signed history.

The [reader](../../src/channels.rs) merges up to 128 sources. It considers only the next event in each stream. A reply whose parent is still pending waits. Among the remaining candidates, choose the lowest sequence, then the lexicographically smallest pin. When every head is blocked, the same sequence and pin ordering breaks the tie. An unknown parent leaves a visible gap. Hiding a pin changes the moderated view. No preview needs to retrieve or copy the attachment. Keep the Directory cursor separate from each source position and refresh saved sources when discovery is incomplete.

## Retain one screening

The [screening agreement](../decisions/0099-workshop-screenings.md) lets the class keep Mira's video after her provider goes offline. Keep the [signed evidence](../../src/channels/screening.rs) separately from the reader material. Publishing a post, including a file with it or granting access to a group gives no such agreement.

1. Start from an accepted post without an attachment. Use the same work GUID and revision to identify a [WebM edition](../../src/publications/work.rs) signed by the post's author. The edition uses an IDS record, schema `tn/work/webm/1` and [MerkleV1 content](merkle-archives.md). Its collection is `Collection::named(author,"tn/channel-screening/1")`. Its item key is `H(J(["tn/channel-screening/1",work]))`. Keep the exact bytes of the private Merkle reader material.
2. The author signs `tn/channel-screening/1` over `channel, post, edition, archive, agreement, through, material` in that order. Include the complete channel, the post pin, an exact edition pin with `item, schema, revision, digest`, the Archive credential, a fresh deposit GUID, an exclusive Unix deadline and the SHA-256 digest of the reader material. The agreement authorizes this workshop to keep this edition at that Archive and offer it to eligible readers for that term. It conveys no authority to list it publicly, use a different supplier or publish a photo.
3. The workshop checks the post's original acceptance and both author signatures. Preserve the signed consent, stored post and signed edition as a `Release`. Call `retain` with the workshop signer, selected channel, private reader material and complete hash-to-object map. The SDK checks the [full graph](../../crates/trust-archive-contracts/src/graph.rs), decrypts the edition and checks its length and digest before depositing anything. One free Archive agreement covers up to 512 distinct objects and 32 MiB of stock. The plaintext edition must also fit 32 MiB. Retry with identical bytes. Keep the returned `Screening`, including the Archive's `archive/inventory/1` receipt.
4. Assign the workshop's key collection `Collection::named(network.id,"tn/channel-screening/1")` to a surviving IDS. Use the signed consent reference as the item key. Store one workshop-signed [private value](private-collections.md) at revision 1, key version 1, encrypted using the post's channel key. Use inner schema `tn/channel-screening/1` and the original reader material as the value. Allow eligible readers to locate the collection. Issue each a separate [item read grant](authorization.md#address-an-identity-resource) ending by `through - 1`, since grant deadlines are inclusive. A new class member needs this permission too.
5. Call `Screening::play` with the pinned authority, reader and selected channel. It checks current channel eligibility for the original key, reads the private item on a restricted circuit and verifies its commitment. It acquires only objects reachable from the signed root. The SDK checks the receipt against every distinct hash and size, workshop customer, deposit and deadline, and returns the complete verified bytes. Decode them in the selected player. An authorized saved copy can be checked separately with `verify_copy`. A saved receipt alone gives no evidence of present availability.

The [handoff exercise](../../tests/acceptance/channels/week/screening.rs) uses a 14-day term and a one-second silent WebM test pattern. It declines a substituted photograph, checks every block on the Archive drive and searches the transferred files, saved histories and decrypted messages for the photograph's marker. The source IDS can still have the withdrawn encrypted file. These checks cover the named copies and markers. They cannot establish erasure elsewhere.

Mira's outgoing circuits close after the handoff. Lee can check her withdrawal against the signed pin at event 49 and Jo's authority against the workshop decision. After the replacement source stops, a missing refresh leaves a gap. The restarted Archive and the workshop's key service can still supply the film. The test compares six decoded frames with the original. It simulates a late reader by retaining his cursor while other events arrive. The term boundary is checked with explicit verification times.

## Use the Directory without losing source history

[Delivery::send](../../src/channels.rs) persists the signed operation before dispatch and the source receipt after acceptance. A lost reply can leave a signed operation in the outbox. Resend it unchanged. For a publisher using discovery, an accepted operation with `announced == false` means **accepted, announcement pending**. Keep the separately signed marker until `announce` succeeds. A later renewal needs a new revision and deadline. Fetch the current opaque address with `Observe`. Never send a replacement key or address through the previous topic.

[Discovery::poll](../../src/channels/notices.rs) checks the current authority and reads one signed watch page. After a gap or a change of Directory or topic it takes a new snapshot, bounded by the Directory window. It follows up at most once per named source per call, checks the event digest against verified history and reports unknown publishers and unrelated hints separately. An unavailable source leaves the notification position unacknowledged. Save the discovery position and verified source histories together. Cancel the watch by forgetting its position. Membership is unchanged.

An expired announcement from an unknown author can leave no evidence in a fresh snapshot. A workshop promising complete coverage must supply a separate source list, update it on admissions and keep silent authors in it. The desktop uses the list chosen at [setup](../applications/channels.md) and explicit refresh. The Directory is optional for those reads. A configured list can be incomplete.
