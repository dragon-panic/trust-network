# Keep selected records private

Start with [personal@home](../../GETTING_STARTED.md#start-a-personal-network) and [save the provider as `desk`](../../GETTING_STARTED.md#remember-your-storage-service). An ordinary note is visible to the operator. Mira wants the IDS to verify revisions without reading her working preferences. Use the same agent, node and selected context. Approve the random collection identifier at the operator console. Check the agent prompts for creating the collection key, sealing the value and signing the record.

```sh
tn private create orchard --cache
tn private list
tn private publish orchard --include services,apps
tn private show orchard
```

The first command requests a single assignment from the selected network. In this example the authoritative IDS runs on the same host. No automatic export runs in the background. The alias `orchard` stays in the participant directory. Retry an interrupted creation with the same options. The public definition contains an empty name and the [opaque value type](../protocols/private-collections.md).

The publish command returns a random item address. Pass it as `ITEM` below. The preview opens exactly that record with agent approval. It checks the subject, pinned issuer, current service credentials and signed descriptors. It shows application availability and the old and proposed fields. An included category replaces that whole category. Excluded fields stay local. To apply, pass the `review` digest as `DIGEST`. A change to local choices, installed policy or proposed values requires a new review.

```sh
tn private import orchard ITEM
tn private import orchard ITEM --apply DIGEST
```

Restoring favorites neither installs applications nor changes bindings, network pins or signing policy. Only publish categories you intend to share. Bookmarks and groups can identify other people. A recipient who obtains a collection key and ciphertext can read **all** entries under that version. Separate material with different audiences.

## Read offline and reconcile edits

```sh
printf 'Friday harvest' > entry
tn private put orchard entry --schema personal/note/1
```

Use the new item address as `NOTE`. A private read needs consent to release the contents to the manager. Its output and the original input file are plaintext. Use disposable notes, never passwords or signing material.

```sh
tn private get orchard NOTE --schema personal/note/1 --offline
printf 'Sunday harvest' > entry
tn private put orchard entry --schema personal/note/1 --item NOTE --expected 1 --offline
tn private show orchard
tn private sync orchard
tn private get orchard NOTE --schema personal/note/1
tn private remove orchard NOTE --expected 2
```

Offline operations still require the local agent. The encrypted cache is opt-in. An offline answer names the last verified revision, marks itself cached and reports a pending edit separately. A disconnected client cannot tell whether a grant has ended or a newer revision exists. The CLI stores context and alias, assignment, version, addresses, revision numbers and digests in owner-only files even without caching. The [agent](signing-agent.md) stores the random collection keys under independent entries in its encrypted vault. Keep backups of both the vault and the IDS history.

Online reads and sync take fresh authorized snapshots through the directory, including all pages at one cursor. This costs a full collection scan and tolerates expired cursors or a changed assignment. The client checks signatures and receipts and refuses revisions older than its local evidence. Restoring every source of evidence to the same earlier time can hide a later edit.

The client saves a pending signed revision before submitting it. On a lost reply run `tn private sync orchard` again. The IDS recognizes an identical retry. If a different edit wins, inspect the current contents before using `tn private discard orchard NOTE` to abandon the local edit. Submit a deliberate replacement at the observed revision. A removal keeps history. To stage a separate signed edit, use `tn -o json private prepare` with the same arguments as `put`, save the result privately and run `tn private submit orchard FILE`. Submission retries the exact signed bytes. Sync to refresh a local cache.

Use `tn private rotate orchard` after reconciling pending edits. It generates a fresh key for subsequent writes. Old keys remain in the agent for earlier values. A reader holding a copy retains access to those values. A key change leaves site passwords unchanged.

## Move encrypted history to another IDS

A move transfers the full signed history, including earlier versions and removals. The previous provider can retain its copy. Review the destination's retention and capacity first. Use empty private directories and a fresh destination with no copy of this collection. The example stays on one machine. The storage operator receives the public network file and later the export package. Keep participant and operator directories private even in a shared account exercise.

In a separate terminal with the same environment, run an [independent storage operator](tn-node.md#host-a-collection-for-another-participant) and leave its input open.

```sh
tn-node --home "$HOME/.tn-barn" host --network "$TN_HOME/networks/home"
```

Check the registration at the network console. Use the returned storage GUID as `GUID`. Compare it and the credential with the storage operator before accepting the service pin. Reconcile pending work first.

```sh
tn service add barn GUID --profile ids/2
tn service show barn --refresh
tn private sync orchard
mkdir -m 700 "$HOME/tn-move"
tn private move orchard barn --export "$HOME/tn-move/history"
```

The owner requests circuit admission and checks the replacement's reachability. **Export then freezes the old collection.** There is no automatic rollback. If interrupted, repeat the export to a new file for the same provider. The network console must authorize the replacement to look up just this assignment during import and withdraw that permission afterward. In the storage operator's administrative terminal run the following.

```sh
umask 077
tn-node --home "$HOME/.tn-barn" import "$HOME/tn-move/history" > "$HOME/tn-move/handoff"
```

Confirm the signed cutoff and matching destination. If an import stops before withdrawal, use `close-lookup` in place of `import` with the same arguments and approve withdrawal. The default pair of lookup decisions belongs to this signed checkpoint. After withdrawal, repeating the import can recover an existing handoff only if the provider still has lookup access, for example after the switch. To request temporary access again before the switch, record a fresh UUID and append `--operation ID` to `import`. Keep that ID for retries and for `close-lookup`. Give the resulting handoff to the owner. In the participant terminal run the following.

```sh
tn private move orchard barn --handoff "$HOME/tn-move/handoff"
tn private show orchard
```

Check the switch on the network console. The directory receives the checkpoint and provider attestation. The participant verifies a fresh assignment and rebuilds the cached view. Item keys, acceptance receipts and collection keys remain unchanged. Reissue necessary grants for the new service. An unavailable replacement prevents new authoritative writes. It has no effect on the original home note.

## Give a separate reader access to ciphertext

Use a second private participant home and a fresh agent. Transfer the public operator attachment from `$TN_HOME/operator/network/attachment.json` as `home.json`. Verify it independently. In the second installation run the following.

```sh
tn network attach home home.json
tn persona create reader
tn network enroll reader --network home
tn persona use reader --network home
tn whoami
```

On the owner's installation use the reader's subject GUID as `READER`. Choose an expiry in inclusive Unix seconds. The example uses one day. Review the collection, service, grantee, rights and expiry in the agent terminal. The network console separately approves circuit admission and visibility of this assignment.

```sh
tn private grant orchard READER --access both --through "$(( $(date +%s) + 86400 ))"
tn private show orchard
```

Keep the returned grant digest. Retries with the same subject, provider, collection, rights and expiry reuse the issuance. Use the subject and collection GUIDs from the owner's view for `tn watch OWNER/COLLECTION --once` on the reader. The grant allows a collection list and change subscription. It provides neither item-scope requests nor signing keys. Only the ciphertext and public record metadata are available without a separate decryption key.

To withdraw the rights independently, issue two grants with `--access list` and `--access subscribe` in place of `--access both`. List permits `tn ls OWNER/COLLECTION`. Subscribe alone permits `tn watch OWNER/COLLECTION --once` with a cursor and no records. With both rights, the snapshot includes records. Private synchronization needs both rights. When pairing or backing up with separate grants, supply the digest for List.

On the owner's installation withdraw by digest. The IDS signs a receipt. The reader's next poll using only that grant fails. Use `hide` separately to request that the operator stop disclosing the locator, after checking whether that reader has other permissions.

```sh
tn private withdraw orchard GRANT
tn private hide orchard READER
```

Previously disclosed data may survive withdrawal. If the reader had a decryption key, rotate before writing future entries. Do not send that reader the new version.

## Pair a reader for one collection key

While the [reader grant](#give-a-separate-reader-access-to-ciphertext) is active, check which records the selected key can open. Each version covers **all** records encrypted with that version, including history. Withhold the key if that would disclose an excluded record. Give the reader an independent collection instead.

On the receiving installation, use a private directory. The agent creates an expiring request. Keep the agent's secret local.

```sh
tn persona receive "$TN_HOME/request"
```

Give the owner the request file. Verify the printed request fingerprint in person or through a separate trusted channel. On the owner's installation substitute the received file, grant digest and verified fingerprint below. Compare both **agent terminals** before approving. The recipient request is valid for ten minutes by default.

```sh
tn private share orchard REQUEST "$TN_HOME/parcel" --version 1 --grant GRANT --fingerprint REQUEST_DIGEST
```

Deliver the parcel to the reader. Compare the package fingerprint displayed on the sending agent with the one on the receiving agent before approving import. Use the recipient's existing reader context.

```sh
tn private accept fruit PARCEL --cache --fingerprint PACKAGE_DIGEST
tn private get fruit NOTE --schema personal/note/1
```

A retry of the same accepted parcel can complete local setup. The agent refuses a different parcel for an already consumed request. To cancel an outstanding request use `tn persona cancel TRANSACTION` at the receiving installation. Discard the files after use. The encrypted parcel carries a collection key, issuer, collection address, version and intended reader. It contains no signing authority. Losing this reader requires [withdrawing the grant](#give-a-separate-reader-access-to-ciphertext) and rotating any disclosed keys.

## Roll over a collection

Each accepted edit or removal consumes one of at most 1,024 revisions. A service can set a lower quota. A private value has [45 bytes plus the inner schema](../protocols/private-collections.md) of overhead within 32 KiB. Check the number of live entries as well as the signed cutoff. A new collection needs one revision per live entry. If all 1,024 entries are live, copying the whole set consumes the entire new quota. Keep room by starting another collection for new items early.

Pause writes on every installation and reconcile pending work. Choose a fresh destination with enough space. Substitute the verified number of accepted revisions for COUNT.

```sh
tn private cutoff orchard
tn private create spring --cache
tn private rollover orchard spring --cutoff COUNT
tn private show orchard
tn private show spring
```

Check the old and new collection IDs at the agent. It decrypts each live value, preserves its opaque item key and inner schema, and encrypts revision one under the new collection key. These matching item keys can associate the collections. The owner signs the new records. A private local journal alongside the destination alias keeps the encrypted submissions. Repeat the same command after an uncertain write. An unrelated target edit or a changed cutoff stops rollover. Keep the original active and inspect both assignments before trying another empty destination.

The client verifies both histories, moves the current context's collection defaults, groups and live bookmarks, then records `retired_to` on the old alias. Review `unchanged_bookmarks`, other installations, saved preference snapshots, links inside values and any published links separately. An exact reference still identifies its original signed revision. Issue new references explicitly as needed. The original history stays available. Local retirement cannot stop another writer or invalidate a copy of the old key. Recreate any intended reader grants and pair only the selected new keys. Retain the old keys as long as old records are needed. Retire an obsolete installation only after checking the new records and backups, including keys for every collection still using it.

[Disaster recovery](recovery.md) can seal the selected collection’s current key versions to an offline recipient. Record its GUID, reconcile pending edits and keep the independent data archive. A key package alone cannot establish the last accepted revision. Review the policy after a key change.
