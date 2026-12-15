# Files · a personal share index for Trust Network

**Verified on local IPC · 14 December 2026** · [Local Wasm runner](../docs/applications/tn-app.md) · [Service boundaries](../docs/decisions/0031-stream-shares.md)

The Identity Data Service (IDS) is a network service that hosts collections of resources owned by personas. Files presents the selected persona's signed share items as **Shared by me**. The owner can delegate access to another persona. The trusted host maintains the local search index and cache behind the same resource interface on each installation.

Mira shares `orchard.pdf` with Jo under “Winter pruning”. Later she includes the same PDF and two recordings in “Orchard notes”. Her index has two entries pointing to three streams. Jo can open the collection link and choose one recording. That link gives him no right to browse the rest of Mira's index.

## First use on another installation

1. Mira creates both shares on her desktop. She closes Files and leaves the network services running.
2. On her laptop she attaches to the same network and authenticates as the same [persona](../docs/decisions/0014-personas.md). A [network invitation](../docs/decisions/0024-invitations.md) alone grants no collection access. The installation also needs the relevant keys for protected records.
3. Files [rediscovers her collections](../docs/decisions/0009-collection-discovery.md) and opens the existing share index. Both entries appear without copying a catalog, creating new shares, sending herself links or fetching CAS blocks.
4. Mira edits the title on the laptop. The desktop sees the same item's new revision on refresh. She chooses **Download** for the PDF. The laptop keeps an offline copy for Files. Removing the download leaves both shares alone.

Run this first with two clean participant homes on the supported local transport. Repeat on separate machines when a cross-device connection method is available. Verify that the same local persona name with a different identity confers no access. As Jo, verify that an item grant opens only the named item and leaves **Shared by me** unchanged.

## Scope

| Question | Where Files gets the answer |
| --- | --- |
| What have I shared, with whom and under what description? | The selected persona's signed IDS items and access decisions |
| What have I downloaded here? | Explicit offline saves in this persona's [Files workspace](sandbox-storage.md) |
| Which bytes make up this stream? | Its immutable [content-addressed storage (CAS) index](../capabilities/content-addressing/src/lib.rs) |
| Who might have a given block? | Known suppliers or signed advertisements from a [directory](../docs/decisions/0033-record-directory.md) queried by ciphertext hash |
| Who will store or serve it, and at what price? | Block providers offering storage or delivery through Archive |

Searching for “pruning” searches Mira's index. The SDK uses `identity-directory/1` for key recognition, collection assignments and [service endpoints](../docs/decisions/0035-irs-service-registration.md). Every fresh share request goes to the assigned IDS. The SDK verifies the signed metadata and opens the [item data](../docs/decisions/0032-ids-stream-references.md) as a reader, whether the IDS streams it or returns an Archive link. The **link** action writes the IDS share address and key material to an owner-only file. Keep titles, tags, audiences, share links and decryption keys out of Archive and `directory/1` requests.

This plan covers the local Wasm app and its trusted adapter. Independent indexes, curated lists across publishers and network-wide search are later work. The [IDS and Archive infrastructure plan](ids-archive.md) covers the item data interface, block purchases and swarm retrieval. Files consumes those client operations.

## What the user sees

The [walkthrough](../docs/applications/files.md) covers the line and keyboard controls. These example rows separate the published revision, locally saved copies and verification during the current session.

```text
Files / Shared by me
Winter pruning   r2 · 1 file · 1 named · Active · 0 saved · supply unknown
Orchard notes   r1 · 3 files · 1 named · Active · 1 saved · 1 verified this session

new  retry  search  refresh  reindex  history  details  edit  link  stop  download  check
```

**Shared by me** lists one row per share. Show publication status and last known block availability separately. Use **supply unknown** until checked. A share can be active while a provider is offline. Editing or stopping it requires no block provider. Show pending local operations separately from published revisions. Opening someone else's link never adds an entry to **Shared by me**.

**Local files** lists explicit downloads and any private work created in Files. The host keeps cache contents and synchronization details out of this view. A recording opened in another app appears here only if the user separately saves it in Files.

For another application or device to use a private result, choose **Save to IDS** or save to another network service. A private save leaves the audience unchanged. If a service already hosts the desired revision, the other app can open it directly under its own authority. No duplicate write or direct file handoff is needed.

For example, Jo saves a video to a private collection and closes Files. A [compatible player](sandbox-storage.md#3-give-files-and-a-player-independent-views) can open it as Jo. Save the selected video's bytes as the item data with a documented schema and media type so the player can interpret it without understanding the Files share index. No share link or audience change is required.

| Action | Effect |
| --- | --- |
| Download | Ask the host to retain the verified selection for offline use in Files. Leave the recipient's IDS untouched. |
| Save to IDS | Store the selected result as a private resource. Authorized clients can request the accepted revision. Each client determines how it can use the data. |
| Share | Create a signed item in the selected persona's IDS. Reuse a suitable stream and preserve author evidence. |
| Remove download | Remove this saved copy. Keep independent offline saves in other applications. |
| Stop sharing | Retire the owner's IDS share. Leave downloaded copies intact. |

## Work in order

### Import local files

Jo chooses **Import files** and selects a folder of videos. The [host picker](sandbox-storage.md#import-selected-files-or-a-directory-tree) shows the files in its subfolders. Jo excludes the outtakes, then chooses **Save to IDS** and a private collection. The originals stay where they are. Adding a new recording to the folder tomorrow does nothing until Jo imports it.

- [x] Request read-only access to selected files or one directory tree. Let the user review the batch, adjust item names and resolve duplicates. Keep absolute paths local. Show any relative folder names that will be saved before sending them.
- [x] Default to one private IDS item per selected file so another authorized application can open it independently. Confirm the batch once with its destination and any costs. Sign the exact item data for each accepted selection. Report successes, conflicts and failures separately. Retry only outstanding writes and avoid duplicate records after a lost reply.
- [x] Keep **Share** separate. Saving files to a private collection leaves **Shared by me** unchanged. To share several saved items together, select them in **New share** and choose the audience.

**Check** — import two videos with the same filename from different subfolders. Verify that neither overwrites the other. Close Files and play a supported item through the IDS on another installation. Neither the player nor the second installation receives access to the original directory.

### 1. Browse and search one persona's index

- [x] Resolve the selected persona's share collection on the pinned network. Load a verified [IDS snapshot](../docs/services/identity.md#follow-changes) across all pages and apply subsequent changes, including removals. Distinguish empty, partial, locked and unavailable results. Identify an explicitly opened offline revision.
- [x] Use one [signed item](../docs/decisions/0004-profile-resources.md) per share, with its own identity and revisions. Include title, description, tags, audience, expiry, encryption information and protected keys. Each entry describes one stream or an ordered collection of individually selectable streams with stable member IDs, labels, suggested filenames and exact CAS roots. A CAS composite is useful when the intended result is one concatenated stream.
- [x] Show the publisher alongside each stream's author, MIME type and logical length. Preserve attribution used for clearing. Identify the source of each field. Preview a correction to functional metadata as a new stream root and let the owner choose which entries to update. A corrected description needs one IDS revision.
- [x] Have the host index descriptions and verified stream metadata locally. Encrypt private caches, isolate personas and clear decrypted results on lock or switch. Reindex a selection or the full catalog from authorized records and verified facts. Show missing fields explicitly. Search and refresh spend nothing on block retrieval.

**Check** — rebuild after deleting the local search cache. Find both shares by title, tag and member name with block providers offline. Switching personas hides Mira's results.

### 2. Create a share and reuse existing streams

- [x] Offer **Choose existing stream**, **Local files** and **Import files**. For a known stream, use the verified root directly when its keys and encryption suit the new audience. For a file, hash a stable snapshot before encryption. Match SHA-256 and length against the persona's private stream catalog, including streams already used inside collections. Keep plaintext fingerprints local.
- [x] Check functional metadata and key availability before reuse. Surface conflicting authorship or MIME information. On a match, point at the existing root. On a confirmed miss, pack once. Save pending work before dispatch, reuse the same ciphertext on retry and serialize concurrent imports of identical bytes. Missing replicas call for restoring existing blocks where possible.
- [x] Show which streams will be reused. Obtain separate approval for any storage purchase. Keep provider choices, payments and receipts outside the share. Check the [IDS inline limit](../docs/services/identity.md#open-a-collection) after encoding and encryption.
- [x] Start with named readers. Approve [item access](../docs/decisions/0025-item-readers.md) and [key release](../docs/decisions/0018-private-readers.md) separately. Protect private descriptions and stream keys per share. Never hand a reader the owner's collection key. Show pending steps after interruption and reconcile before offering a working link.

**Check** — share the same PDF under two names after restarting the app. Expect two IDS items, one CAS root and no second upload. Repeat with an empty file. Changing one byte at the same length must break the match.

### 3. Edit and stop sharing

- [x] Preview additions, removals, reorderings and field changes. Save against the [expected revision](../docs/services/identity.md#competing-edits-and-lost-replies). Preserve unfamiliar fields or decline a lossy edit. Retry identical signed bytes after a lost reply. Show competing edits before preparing another revision.
- [x] Show changes to readers and key access separately. Protect future revisions and new content with fresh keys when excluding a reader. Keep unchanged stream references intact.
- [x] **Stop sharing** withdraws item access and any outstanding key release authority, then retires the IDS entry. Show pending confirmations. Leave other shares and storage contracts alone. Explain that anyone who saved the root and key can still retrieve available ciphertext and decrypt it.

**Check** — edit “Winter pruning” with the source file absent, then stop that share. Observe no `directory/1` or Archive calls. Jo can still open the PDF through “Orchard notes”.

### 4. Exchange links and download

- [x] Copy a private link or save it as an owner-only file. Support [exact and following links](../docs/decisions/0011-resource-links.md). Follow the current verified item or check the pinned revision and digest. If the IDS has moved on, use a matching verified copy or report the exact revision unavailable.
- [x] Resolve an imported share link at the assigned IDS. Verify the publisher's signature, audience and the assembled share document's length and digest before using its descriptions or links. Let the reader choose members to download. Let the host fulfill the read under its disclosure and spending approvals. Opening a saved download makes no claim about the current share.
- [x] Commit each [download](sandbox-storage.md#2-make-downloads-durable) after verifying block hashes, authentication, stream length and digest. Handle cancellation, retry and partial collection downloads. Treat suggested names as display data. For **Save to IDS**, confirm the collection and selected value. Never expose the private workspace or its handles to another application.
- [x] After named sharing works, add **Anyone with the link**. Explain forwarding and expiry. Keep link redemption separate from obtaining blocks. Show access and payment requirements before download. A link cannot authorize spending the publisher's funds.

**Check** — with Mira's app closed, Jo downloads one recording without fetching the other members. Verify zero IDS writes by Jo. A player with permission can independently read Mira's share. It cannot open Jo's private edits until Jo saves them to a service. Jo then shares the original download with Lee. Expect one new item owned by Jo, Mira's item unchanged and no second upload when the original blocks and keys are suitable. Deny a forwarded named link to a third reader. Exercise the same download flow with an account-free link, including expiry before first use.

### 5. Verify the signed Wasm app

- [x] Exercise each step in line mode and the keyboard UI. Run the signed Files component in the [restricted worker](../experiments/local-applications/README.md). Follow [host authority](../docs/decisions/0030-local-application-authority.md). The guest proposes views and actions. The host owns private input, file selection, confirmations, credentials and service calls.
- [x] Bind approvals to the persona, item revision and operation. Check denial, refresh, stale actions and worker loss. Restart without repeating a write or purchase. Keep keys, raw paths, link secrets and payloads out of Wasm and transcripts.
- [x] Add runnable scenarios under `features/applications/` and a walkthrough under `docs/applications/`. Run socket checks with the [offline launcher](../tests/sandbox/README.md) at `$HOME/.local/bin/tn-ipc-test` using `spec` for features and `experiment` for the unattended signed component.

## Verification

The [signed trial](../experiments/local-applications/files_trial.py) ran a restricted worker for every session, including both terminal modes. A second participant home edited a publication using the encrypted vault and network pin alone. Removing its download left revision 2 on both installations. With Archive stopped and the local workspace set aside, a fresh index found a collection by title, tag and member name for Mira and hid it from Jo. Jo downloaded one member, saved privately and issued an independent link using the retained stream. An unrelated reader failed with a forwarded named link. The visitor needed no vault. The trial also exercised expiry, keyboard approval, worker loss, audience rotation, withdrawal, queue replay and conflicting edits.

The [storage scenarios](../features/applications/personal_files.feature) check private drafts and independent holders. See [playback measurements](../docs/experiments/local-applications.md#files-and-viewer) for the separate Viewer process. Reproduce these checks from the repository root.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/applications/personal_files.feature features/applications/resource_actions.feature
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/files.py
```

## Integration limits

The host rebuilds the full share index from an authorized snapshot. A failed page prevents display of a partial catalog. Use `check` to verify one selected stream and remember a match for future imports. Plaintext match data stays local, so a new installation can choose a listed stream immediately but needs that check before matching a newly imported path to it. A media type correction uses a new sealed stream. Update the affected publications explicitly.

The signed example packages use the local transport. Named readers and transferable links exercise real IDS grants. A visitor uses an operator-admitted disposable identity. The supplier choices here accept zero-price terms. The paid custody tests use an explicit signing and spending policy separately. Cross-device transport remains separate work.
