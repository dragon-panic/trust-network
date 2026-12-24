# Publish and follow field notes

Start with a [personal network](../../GETTING_STARTED.md#start-a-personal-network), the selected persona and both consoles running. The editor writes a signed IDS item. A reader needs permission to resolve its collection and read that item. A separate [item grant](private-collections.md) can let someone open a recording without giving them your journal. A journal can describe a notebook the visitor cannot open.

For the installed Publisher, Reader and Gazette packages, follow [Publish and read an edition](tn-app.md#publish-and-read-an-edition). To publish individual files and text from an existing feed, [add the works collection](tn-app.md#publish-a-post-and-a-recording-together). The CLI below uses the same [SDK operations](../../src/publications/operations.rs) independently.

To share posts and replies within a workshop, [open a private channel](channels.md). The host checks the workshop audience and asks for a separate signature.

## Prepare home

Create the collection once. Deriving its address works before the first edition exists.

```sh
tn collection create tn-publications --schema tn/publication/1
address=$(tn publication home)
printf '%s\n' '{"title":"Field notes","form":"feed","entries":[]}' > field.json
tn publication edit home field.json --expected 0
```

Read the preview. Check the address, descriptions and every target. Copy the displayed `approve` digest into `APPROVAL`. Signing binds the selection to this item and revision. A change to the previewed record or network pin requires another preview.

```sh
tn publication edit home field.json --expected 0 --approve "$APPROVAL"
tn publication open "$address"
tn private create reading --cache
tn publication follow reading "$address" --label gardening
```

Set `FOLLOW` to the private item key in the last reply. Use `tn publication refresh reading "$FOLLOW"` after each edit. With a cached private collection you can add `--offline` to follow and run `tn private sync reading` when connected. Saving the source contacts no publisher. Refreshing discloses a request to the selected network and provider. The client checks the assigned IDS directly. The stored maximum observation age is available to readers using cached observations.

## Announce a work

Use `tn address COLLECTION/KEY` for a stable target. Add an entry to the array, substituting the actual address for `LINK`. Preview and sign again with the current revision in `--expected`. For another publication, substitute its own collection GUID and slash-separated SHA-256 item key for `home`. Supply its stable address directly to visitors or include it in home.

```json
{"id":"ditch-1","title":"Where the water goes",
 "references":[{"name":"watch","address":"LINK"}]}
```

Keep the ID through spelling corrections and moves. Give a separate announcement a new ID. A new cut of the recording alone leaves this journal unchanged. To recommend one cut, get an exact link with `tn address COLLECTION/KEY --pin`. Run `tn -o json publication review "$EXACT" 'Watch the ditch at 2:35'` and put the returned `review` object alongside the reference's `name` and `address`. The review is a signed IDS record about the exact cut. The reference can remain stable. Opening the publication checks the embedded signature. Use an independently recognized reviewer credential with `Review::verify` before attributing the note. Save the cut separately if you want to play it later.

Opening a publication fetches no target and launches no application. Only canonical IDS addresses are accepted. Keep private material out of all free text. Anyone who sees an entry can learn the relationship. Removing the entry changes the selection alone. Removing the IDS item retires its address.

## Implement a reader

The [participant client](../../src/publications/operations.rs) opens an assigned IDS directly or requests a public observation. Choose the Directory and maximum age explicitly for a cached lookup. Call `Observation::accept` under the local history lock and persist the result before displaying it. A changed follow can record a withdrawal even when there is no new document. The [CLI](../../runtime/tn/src/publication.rs) shows the storage and locking steps.

The [SDK](../../src/publications.rs) derives home in the selected network with the subject GUID, the first 16 bytes of SHA-256 of the UTF-8 string `tn-publications` for the collection and SHA-256 of `home` for the key. The descriptor collection uses the subject GUID. No other publication address is implied. The [Python generator](../../interop/publications.py) produces [signed examples](../../interop/publications.json). See the [proof format](../protocols/publications.md) for signature domains, keys and validation.

The IDS schema is `tn/publication/1`. Encode a UTF-8 JSON object with a title, optional description and presentation string, form and entries array. Each entry needs an ID and at least one reference. IDs and reference names use 1–64 ASCII letters, digits, dots, underscores or hyphens. IDs are unique within the selection and names within an entry. Optional editorial fields are title, summary, tags (strings), date and attribution. All are publisher commentary. A qualified link must match the selected network.

Up to eight references and 32 KiB fit inline. Flatten references in array order as relations `r0`, `r1` and so on. Readers check the index against the body. Larger selections use the same complete JSON in an IDS stream. The SDK caps a document at 8 MiB. The command reads direct IDS streams and declines Archive disclosure.

| Form | On a newer verified edition |
| --- | --- |
| `single` | Show its one entry. |
| `set` | Show membership sorted by ID. |
| `ordered_list` | Use the supplied order. |
| `feed` | Surface unseen IDs in array order, including backdated entries. |

The [private value](../protocols/private-collections.md) named `tn/publication-follow/1` keeps the network, stable item, labels, notification and freshness preferences, last verified pin, public decision history for that source and seen IDs together. A suspension advances that history even when the latest readable edition stays the same. Restoring that edition produces no new feed alert. One follow must fit one private item. An unchanged pin skips stream retrieval. A failed read leaves the checkpoint intact. Keep read status separate. An entry added and removed between checks can escape notice.

Use the [reader API](../../src/publications/reader.rs) to group verified editions, retain introductions and deduplicate signed reviews. Its resolver needs access to saved editions for historical targets. Keep `Reading` in separate private storage. A pin contains no playable bytes. Approve any traversal explicitly and enforce its remaining byte limit in the transport.

Run the [personal node scenario](../../features/applications/publications.feature) with the [offline launcher](../../tests/sandbox/README.md).

## Release an inline selection

Use a collection whose provider and connection address you are willing to make public. Set `EXACT` to the exact URI returned by the editor. Inspect the placement first. The preview digest in `DISCLOSURE` approves disclosure of that particular assignment. Disclosure lasts for the assignment and cannot recall a locator. A later move requires separate approval.

```sh
tn publication disclose "$address"
tn publication disclose "$address" --approve "$DISCLOSURE"
tn publication release "$EXACT" --expected 0
tn publication public "$address"
tn publication suspend "$address" --expected 1
tn publication release "$EXACT" --expected 2
```

The release counter belongs to the item at this assignment. A new privately accepted edition leaves the public choice alone. Suspending and restoring the same cut advances only the release counter. Suspend before deleting an item. Copies already delivered can remain readable.

At the same placement, repeat a lost command with the same expected counter and edition. The reply identifies the original `decision`, `sequence` and `decided_at` time. After the suspension above, retrying the first release still reports sequence 1. A fresh public read shows the suspension at sequence 2. The CLI checks the inline edition against the private head before release. If that head has advanced, use the [SDK](../../crates/trust-client/src/public.rs) with the saved release to recover the earlier decision.

A visitor selects a pinned network and runs `tn publication home SUBJECT` to derive the address. Use `tn publication public "$address"` to require a fresh answer. To use an admitted Directory, add `--directory GUID --max-age 120` to allow observations up to two minutes old. The publisher can run `tn publication seed "$address" GUID` after release or suspension. The Directory needs permission to open a circuit to the origin IDS for a cold miss. Each CLI invocation needs a new circuit. A running SDK reader can reuse an open one.

Use `tn publication follow reading "$address" --max-age 120` and `tn publication refresh reading "$FOLLOW" --public --directory GUID` to check one public source. Omit the Directory for a fresh public check. These options are explicit on each refresh. A public lookup discloses interest to the chosen operator. A direct private read still requires its own permissions.

For a recording, the [SDK example](../../tests/acceptance/publications.rs) packs a Merkle tree, submits the signed item stream, deposits objects with a zero-price Archive and verifies an independent download before releasing the exact pin and root-bound material. Anyone with the release can decrypt those objects. Encrypt restricted editions separately. The CLI's ordinary streamed JSON has no public Merkle root. The [desktop](tn-app.md) can prepare [a separate public tree](../decisions/0067-publication-release-recovery.md) for a large selection when started with `--supplier ARCHIVE_GUID` before signing. Use that profile to release the edition. Public readers select a supplier independently.

## Send and receive change notices

Suppose Jo downloaded your public picture and wants to know when you revise its caption. A [private collection](private-collections.md#give-a-separate-reader-access-to-ciphertext) can carry revision notices for a separate caption record. Put only the intended records there. The grant covers every item in that collection. It reveals opaque item keys and revisions. It supplies neither captions nor pictures. Give Jo the owner and collection GUIDs and identify the key for that picture separately.

| Control | Action |
| --- | --- |
| **Start Sending Updates** | As owner, run `tn private grant photolog READER --access subscribe --through EXPIRY` with Jo's subject GUID and an inclusive Unix deadline. Keep the grant digest. The IDS can now answer authorized polls. |
| **Start Receiving Updates** | As Jo, run `tn watch OWNER/COLLECTION --limited -o json`. Keep the cursor from the initial snapshot or each processed batch. |
| **Stop Receiving Updates** | Stop that watch with Ctrl-C. Another installation can still poll. Resume here with the same command and `--cursor CURSOR` while the cursor and authority remain valid. |
| **Stop Sending Updates** | As owner, run `tn private withdraw photolog GRANT`. Check for the signed IDS receipt. Until it arrives, withdrawal is unconfirmed. An already dispatched batch can still arrive. Other grants and lookup permission remain separate. |

This mechanism uses polling. No push registration or remote cancellation acknowledgment exists. The publisher gets no receipt from the reader for a poll or a public download. Jo can verify his own downloaded file. A saved follow in Reader has only manual refresh. Suspending the picture and withdrawing the notice grant leave earlier downloads intact. These services offer no deletion request. A recipient's [statement about a specific copy](../../tests/application-runtime/disclosures.py) can be recorded separately from a promise to delete it.

## Keep a cut and move to another reader

For a released work, Jo can run the following with his own selected persona. Set `EXACT` to the full address of the cut he watched and `ARCHIVE` to the GUID of an approved supplier. Omit `--archive` for an inline selection.

```sh
tn publication save "$EXACT" --archive "$ARCHIVE"
tn publication review "$EXACT" 'Watch the ditch at 2:35' --public
tn publication offline "$EXACT"
tn publication offline "$EXACT" --extract cut.webm
```

Save obtains a fresh answer, accepts only zero-price delivery and checks the entire payload before committing the proof. Review with `--public` checks the released pin directly. The note is signed but still needs an editor to distribute it. Offline checks the saved receipt against the selected network pin and verifies every requested block without a service connection. Extraction writes plaintext to a new file. Keep the participant home private. The context's `copies` directory contains decryption material, encrypted blocks and any inline content. Back it up with the corresponding trusted network credential. Losing blocks leaves a verifiable pin and a missing-content error.

A seed command saves its pending bundle in the local context before contacting the Directory. After a lost reply, repeat the command. It checks the current decision and repeats the same bytes while they remain valid. A move, rotation, changed decision or expiry requires new evidence. Failure to seed leaves the release intact. Announcing a selection is another edit with its own approval and expected revision.

Use a separate [private collection](private-collections.md) for reading state and saved queries. A reader can store the JSON representation of SDK `Reading` and `View` values with `tn private put reading FILE --schema tn/publication-reading/1` and `tn private put reading FILE --schema tn/publication-view/1` respectively. Preserve each returned item key. Use one reading state per pinned network. Also preserve the network's verified public `History` when moving readers. A reader that loses this history can accept a still-valid observation from before a withdrawal.

The host can hand a player just a `Play` with the selected network and exact edition. Keep the view, family notes, payments and approval policy in the host. To stop following, remove the private follow using `tn private remove reading "$FOLLOW" --expected REVISION` at its current private revision. This leaves memberships, signed reviews and saved cuts alone. To end another device's future access, revoke its grant and [rotate the private collection key](private-collections.md#read-offline-and-reconcile-edits). A holder of old keys and ciphertext can still read old values.

## Run the stories

From the repository root with the [offline launcher](../../tests/sandbox/README.md) installed, run

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/applications/publications.feature features/network/public_placement.feature features/services/public_mirrors.feature
```

The [application scenario](../../features/applications/publications.feature) exercises private follows, signed edits and streams. The [network scenarios](../../features/network/public_placement.feature) exercise a public reader, independent curators and a provider move. The [mirror scenario](../../features/services/public_mirrors.feature) changes delivery providers, rotates the key and stops the origins. For timing and traffic see the [reader trials](../experiments/publications.md).
