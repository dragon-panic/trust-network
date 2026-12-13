# Keep selected records private

Start with [personal@home](../../README.md#start-a-personal-network) and the service preference named `desk`. An ordinary note is visible to the operator. Mira wants the IDS to verify revisions without reading her working preferences. Use the same agent, node and selected context. Approve the random collection identifier at the operator console. Check the agent prompts for creating the collection key, sealing the value and signing the record.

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
