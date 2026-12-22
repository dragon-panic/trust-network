# Local storage for sandboxed applications

**Verified on Linux · 14 December 2026** · [Storage decision](../docs/decisions/0034-sandbox-storage.md) · [Runtime trial](local-applications.md) · [Files](file-sharing.md) · [IDS and Archive](ids-archive.md)

**First working result** — Jo saves a video from Files to a private IDS collection and closes Files. A compatible player opens the accepted item as Jo and plays it. Repeat on a second installation with an empty cache. This demonstrates interoperability between the two tested applications. Each player chooses the schemas and media formats it supports.

## What an application sees

| Operation | Application result | Host responsibility |
| --- | --- | --- |
| Read a service resource | Authorized item and revision, or an explicit failure | Resolve through the service, verify signatures and data, reuse blocks when possible |
| Save to a service | Accepted revision, pending operation, conflict or failure | Preserve the proposed write across interruption and confirm acceptance |
| Open a saved copy | A specific revision available under the offline policy | Check prior authority, key access and completeness |
| Import local files | Temporary references to the reviewed selection | Provide the picker and read a stable snapshot of selected files |
| Use optional private storage | This application's own working data in the selected persona context | Isolate it from other apps, installations and personas |

A save to a private IDS collection makes a result portable without adding a reader or creating a public share. A download makes an existing resource available offline under its own terms. Neither action silently performs the other.

## Work in order

### 1. Prove local storage without a network

- [x] Implement host-owned storage behind the [restricted runner](../applications/tn-app/src/desktop.rs). Offer private file space only to applications that need it. Scope it to the installed app, network and persona. Protect private metadata at rest. Invalidate handles on lock, context change, worker loss or restart.
- [x] Keep private files outside the service cache. Block direct sandbox handoffs, shared paths, transferable handles, raw hash lookups and automatic uploads. A service write serializes a selected value under explicit authority. It never mounts or exposes the source workspace.
- [x] Deduplicate verified service blocks by stored hash inside the host. Reuse [CAS traversal](../crates/trust-cas/src/read.rs) through injected block I/O. Keep physical storage accounting, eviction and synchronization inside the host. Expose no inventory, hit flag or storage savings to a guest.

**Check** — put a draft in one sandbox. Fail to open it from another app under the same persona, another persona in the same app and a second installation. Reject a copied handle. Verify that a matching block hash gives no access.

### Import selected files or a directory tree

The [host](../applications/tn-app/src/desktop/files/actions.rs) offers a terminal picker for `import` and `folder`. The [picker](../crates/trust-local-storage/src/picker.rs) confines traversal and snapshots the approved subset.

- [x] Offer **Choose files** for one or more files and **Choose folder** for a recursive selection. The host shows which application and persona are asking. Only the user selects the source. The component cannot supply a path or open a filesystem mount.
- [x] For a folder, show the proposed tree, file count, byte total and skipped entries. Allow exclusions before confirming. Bound traversal and staging space. Read regular files only. Stay within the selected tree, skip links and special files, and exclude protected host and sandbox directories. Refuse a selection that cannot be confined safely.
- [x] Snapshot only the reviewed files. Detect replacement or changes during capture and report affected entries for reselection. Ignore files added after review. Give the guest temporary references and approved display labels. Keep paths and file bytes in the trusted adapter. Expire access on completion, cancellation, lock, context change or worker exit. No changes to the source and no background watching.
- [x] Let the host show the exact selection, destination persona and collection, privacy and any cost before a [batch save](file-sharing.md#import-local-files). Local selection alone causes no network write. Use the approved snapshots for the save. Never reopen arbitrary source paths on retry.

**Check** — select two files from a nested tree, exclude a third and add another after confirmation. Exercise a link outside the tree, a replaced entry, a protected subdirectory and a cancelled picker. Verify that only the approved snapshots can reach the selected collection. Refuse a stale handle after a persona switch. Decline the IDS save and observe zero writes.

### 2. Make downloads durable

- [x] Let the user request offline availability through the host. Reserve space, protect active reads and fetch only missing blocks through the authorized source. Verify the complete stream and record its exact revision. Keep the pin and block manifest internal. Never represent an incomplete transfer as a saved copy.
- [x] Preserve authorized key access separately where offline use is permitted. An offline open identifies the saved revision. A request for the current revision still requires the assigned IDS. An unavailable service, missing key or denied request must never silently select another copy.
- [x] Track retention separately for each authorized holder. Recover pending work and committed pins before eviction. Release only the requesting holder's pin. Reclaim unneeded blocks under pressure once all readers and retention commitments release them.

**Check** — interrupt before and after commit, exhaust a quota, cancel and retry. Detect damaged blocks. Verify that a repair cannot incur unapproved charges. Remove one saved copy during another authorized playback and verify that playback can finish.

### 3. Give Files and a player independent views

- [x] Save the trusted video fixture through Files as a private [IDS item](../docs/decisions/0032-ids-stream-references.md) using a schema and media format the test player supports. Close Files. In the player, select the saved item under the same persona, obtain independent host approval and key access, verify the revision and play the recording. Check actual audio and video output. Give the player no Files paths, handles or private catalog.
- [x] Repeat with a player that can read the item but lacks support for its schema or codec. Expect an unsupported-format result. Separately deny access to the compatible player with all blocks cached. Verify that neither case falls back to reading the Files sandbox or changes the audience.
- [x] Compare cold and warm playback with the same guest operations. With the same Archive link and all verified blocks present, expect no additional Archive payload on the warm read. Count service requests and bytes only in the host test harness.
- [x] Edit the recording in private storage. Confirm that the player and second installation still see the previous revision. Save the result privately to IDS. Interrupt before acceptance and verify that no other client sees an uncommitted edit. Reconcile a lost reply by checking the exact submitted revision. Surface a competing revision as a conflict.
- [x] Once accepted, open the saved result from both destinations through the service. Verify the owner's signature and payload digest. Require no new audience grant for the same authorized persona. Repeat with another network service using its own resource address and access rules.
- [x] Adapt the [Kerux cached source](../applications/kerux/examples/tn-source.rs) to use the host cache after its own viewer, edition, pass and expiry checks. An expired pass must fail even with all bytes present. Keep the [screening fixtures](../experiments/local-applications/README.md) and restricted worker policy.

**Check** — repeat the [Files flow](file-sharing.md#first-use-on-another-installation) with a second participant home. Only accepted service resources appear there. Downloading, evicting and reopening bytes must leave the IDS revision and audience unchanged.

### 4. Connect optional network services

- [x] Supply the [stream reader](ids-archive.md#5-open-a-stream-through-the-sdk-and-fetch-from-several-providers) with authorized local block reads. An Archive cache hit avoids block discovery and transfer. A miss follows the approved disclosure and spending policy. A co-hosted service uses the same access rules.
- [x] Keep Archive participation off by default. Require explicit operator selection of eligible service blocks for provider inventory. Never scan application-private files. Protect active storage contracts independently of offline downloads.

**Check** — run with no Archive provider installed, then enable one for selected service content. Verify that neither a draft nor an unrelated download produces an advertisement. Releasing an offline copy must preserve a live storage contract and vice versa.

## Verification

The [host tests](../crates/trust-local-storage/src/lib.rs) cover source replacement, exclusions, links, scope changes, interruption, corruption and quota pressure. Two holders retaining the same 4,096 bytes use one encrypted cache file of 4,136 bytes. Dropping one pin leaves the other readable. The [personal Files cases](../features/applications/personal_files.feature) repeat the isolation checks over real service circuits.

The [supplier test](../tests/acceptance/block_market.rs) reconstructs 36,000 logical bytes from nine data blocks and one index block of 4,096 bytes each. It fetches 40,960 bytes in total across the range and full read. After reopening the cache, a full read with no suppliers gets ten hits. The [signed playback measurements](../docs/experiments/local-applications.md#files-and-viewer) and [offline screening](../docs/experiments/local-applications.md#offline-screening) cover the two media paths. The [runner guide](../docs/applications/tn-app.md) links to the interactive controls.

```sh
cargo test --locked --offline -p trust-local-storage
cargo test --locked --offline -p kerux --example tn-source
"$HOME/.local/bin/tn-ipc-test" spec features/applications/personal_files.feature features/services/block_market.feature
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/files.py experiments/local-applications/offline.py
```
