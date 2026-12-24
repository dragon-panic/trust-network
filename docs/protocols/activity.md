# Private activity values

A phone can report two visits to the IDS after a lost reply. The signed revision digest can identify one accepted edit across both visits. There is a third question about the report itself. Did the activity provider accept it? Only its matching receipt answers that.

The [participant SDK](../../src/activity_sync.rs) offers this exchange to callers that opt into durable history. Session capture alone creates no queue, network traffic or dependency on an activity provider. Keep application recovery, signing audit and the result of the original save independent of recording failures.

## Who vouches for each fact?

Select one [contribution collection](../services/identity.md#contribute-an-ordered-batch) for the pinned network and persona. Use outer schema `tn/private/1`. Pass `route.pin(network)` to `Stream::new`, `ContributionSigner::new`, `Cache::new` and `Key::summary`. Take the network credential from the trusted attachment. Check it against the full credential in the signed [grant](authorization.md#signed-claims), even when two authorities use the same network GUID. Pin the owner credential, policy, device credential and owner-signed approval independently. Give each device its own producer identity, Append grant, stream and random sealing key. Keep the key with the trusted owner signer and authorized readers. An append-only device needs neither this key nor a reader grant.

| Evidence | What a reader can check |
| --- | --- |
| Producer signature | Which device reported these exact bytes under this grant, stream and sequence |
| Owner signatures on the record and batch | Which collection owner agreed to store that sealed report |
| IDS receipt | Which provider accepted that exact signed batch |
| Event fields | Which program, guest and recipient the device observed, with any references to separate evidence |

A signature on a report cannot independently establish what the reported program did. For instance, the `Accepted` detail refers to a revision and digest the reporting SDK checked. An independent audit still needs the underlying evidence. The provider sees the route, submitter, sizes and timing. It cannot interpret the sealed history.

## Encode one batch

Use exactly one member. Encode the [SDK snapshot](../../crates/trust-client/src/activity.rs) as compact UTF-8 JSON in declaration order, including null optionals. Use integer arrays for IDs and digests. The four fields are `started`, `gaps`, `truncated` and `events`. Each event uses `participant/activity/1`. Its identity within the writer's collection is source, random session ID and positive sequence. An action points to itself in `action`. An attempt points to the action in `parent` and itself in `attempt`. Subsequent observations refer to the particular attempt when known. Fragments may arrive out of order.

Require a nonempty snapshot with the pinned network and subject on every event. Keep unassigned events local. Exclude agent history and peer metadata, Observe activity and contribution traffic. Keep synchronization diagnostics in a separate account. The typed fields carry categories, IDs, amounts, outcomes and evidence references. There is no raw audit, payload, credential, key or local handle field. The activity signer and reader require the bytes to round-trip exactly through the typed codec.

1. Sign an [observation](../../src/contribution_signer.rs) under `ids-contributions/observation/1`. Bind the route, signed grant digest, stream, sequence, schema `tn/activity/1` and a one-element list containing the SHA-256 digest of the snapshot bytes.
2. Concatenate the compact signed observation, one LF byte and the original snapshot bytes. Use `ids-contributions/observation/1` as the encrypted member's inner schema. The producer statement inside carries the activity schema.
3. Use the [private envelope](private-collections.md) with key version one and expected revision zero. Sign the record at position zero and the batch as owner. The sealed member must fit in 32,768 bytes including evidence and encryption overhead. For larger captures prepare smaller fragments, keeping their original event IDs and links.

The [independent Python example](../../interop/activity.py) constructs a signed approval, observation, encrypted record, batch and receipt. The [SDK test](../../src/activity_sync/tests.rs) checks the [example bytes](../../interop/activity.json) and recovers the three events. The example uses fixed disposable keys and nonce. Reproduce it from the repository root.

~~~sh
python3 -B interop/activity.py | cmp - interop/activity.json
cargo test --locked --offline -p trust-network --lib activity_sync
~~~

## Survive a missing reply

Use a single writer per [outbox](../../src/activity_sync/outbox.rs). Under an exclusive lock, save `Outbox::encode` atomically to authenticated encrypted local storage after each change, including a block or expiry. Reload with the same approval via `Outbox::decode`. The [two-device example](../../tests/acceptance/contributions/devices.rs) uses an installation's private space. The encoding itself is sensitive plaintext. On storage failure stop transmission and recover the last durable copy.

- **Awaiting signature.** Enqueue assigned observations in order. The configured slot limit can be zero. A full queue refuses a new report and preserves pending work. Send `signing_request` over a protected, authenticated channel to the owner's `activity_sync::sign` adapter. The owner must persist every issued batch before release and restore them in sequence after restart. The producer relies on this one-batch-per-sequence rule because it cannot decrypt the reply.
- **Awaiting delivery.** Install the owner's response with `signed`. Persist the new state. The producer can now deliver while the owner signer is offline.
- **Outcome unknown.** Call `attempt` and persist the resulting state before dispatch. A crash here can leave even an unsent batch uncertain. Retry with the same signed batch. Each attempt increments a local preparation count. It makes no claim of a network visit.
- **Blocked or expired.** Record a missing key, quota refusal, unavailable receipt or withdrawal with `block`. Keep prior uncertainty visible via `attempts`. After a temporary problem clears, `resume` retains the same instruction. Expiry and withdrawal stop retries. Never move the instruction to another grant, provider or persona.
- **Confirmed.** Only `confirm` with a matching signed receipt removes the head. A late receipt can resolve uncertainty even after expiry. Save evidence separately if needed after confirmation.

## Build an offline copy

Read authorized pages through one fixed cutoff. Check each signed page against its request. On a stale cursor start a fresh authorized snapshot. A notice can prompt a refresh but cannot establish the contents. For each delivery select its independently pinned stream and key. `Cache::import` verifies receipt, owner envelopes and writer evidence before applying the host's event visibility rule. A hidden sibling stays hidden even when the action is visible. Change the visibility policy by rebuilding the copy.

To combine devices, derive a local session ID from the first 16 bytes of SHA-256 over compact JSON `["tn/activity/1",network,collection,producer_id,session]`, where `collection` contains subject and collection ID. Keep the device mapping in the review copy. Reimporting an identical delivery adds nothing. Conflicting entries at the same position or observation ID fail. The [review](../../crates/trust-client/src/activity/review.rs) counts dispatches separately and groups accepted edits by network, revision and signed digest.

After verifying all pages, call `Cache::review` with the confirmed opaque cutoff and unavailable device IDs. Atomically replace the protected local copy. If refresh fails, keep the previous cutoff and report missing coverage. The [offline reader](../../crates/trust-client/src/activity/offline.rs) works from these local observations without refreshing, opening a channel or signing. Withdrawal can stop further reads. Copies already delivered may remain.

## Keep daily totals

Suppose a laptop reports two submissions of the same edit on Tuesday. The owner's [retention client](../../src/activity_sync/retained.rs) can count two dispatches and one accepted revision. A phone reports another Tuesday visit on Friday. Its visit appears alongside Tuesday's totals, labelled with Friday's IDS acceptance date. Replacing the summary moves that visit into the new totals once.

The owner can read the full private history. A filtered reader must stay on its [authorized feed](../services/identity.md#follow-one-writer). Give the compactor a separate Append grant, stream and key. The owner's signing adapter uses the private outer policy and inner schema `tn/activity/daily/1`. The method name and input range are visible to the provider.

1. Use `History::read(route.pin(network)?, owner, |request| link.call(request))` on an owner circuit limited to History. Choose `Key::activity` and `Key::summary` from independently pinned credentials, original stream approvals and keys. The reader verifies each signed page, rejects mixed cutoffs and checks the eligible prefix against the IDS preview.
2. Choose a whole-batch prefix within that preview. Call `seal_through` with its last commit index, or `seal` for all visible entries. The [private value](../../src/activity_sync/retained/daily.rs) binds the method, policy revision, last input index, prior retirement and commitment to the ordered inputs. Save the signed batch and exact administrative instructions before sending. Restore issued batches in stream order after a restart.
3. Have the owner submit `Action::Prepare` naming the grant, batch digest and summary. Deliver the exact sealed batch on the compactor's Append circuit. Recover a lost reply by retrying that batch. Until retirement the original inputs remain authoritative.
4. Check the signed receipt against the batch and accepting IDS. The owner can now submit `Action::Retire` naming the same range and replacement digest. Refresh from the beginning. A concurrent append beyond that range survives even if the IDS accepted it before the summary arrived.

The encrypted value contains daily totals and a private index for matching retries and late answers. It retains UTC observation and acceptance days, device, resource, recipient, disclosure categories, scoped session tags, sequence and attempt references, content commitments and reduced outcomes. Exact event times, application details and original event bodies disappear from the replacement. The index grows with the observations. If the sealed replacement exceeds one batch, choose a smaller eligible prefix or keep the detail. There is no automatic fallback to discarding unsummarized inputs.

The reader checks the signatures, input claim and arithmetic. After retirement it depends on the compactor's account of the original events. Within the collection, count accepted submissions once per revision and signed digest. Count simulated credits once per desk and order. Conflicting amounts or observations stop the refresh. An unresolved submission can be settled by a later acceptance or inspection of the exact proposal.

## Inspect and clear a retained copy

Use `History::review` for the first copy. On a stale cursor or provider change, read fresh owner pages and call `History::refresh` with the previous copy. Keep the original provider and verification keys for retained batches after a move. The new view uses only the newly verified pages. If a key is unavailable or the head moves during pagination, retain the previous copy with its original refresh time and report the failed refresh.

Keep the serialized copy in authenticated encrypted storage scoped to the network and owner. The host checks access locally. `Copy::decode_for` checks the selected credential and collection. `Copy::day` and `Copy::select` take Unix seconds and group by UTC observation date. A day can have detail, totals, both or missing evidence. Gaps, truncation and ranges omitted without replacement flag incomplete coverage even when the dates of missing observations are unknown.

Use [`Copy::inventory`](../../src/activity_sync/retained/copies.rs) to show the last refresh, IDS terms, reporting devices, possible recipients and unresolved attempts for a resource or recipient. Supply separately checked holdings for other installations, pending uploads, backups and Archive agreements. Each has its own observation time. Absence of a report leaves possession unknown.

The [offline owner command](../../runtime/tn-app/src/retained.rs) reads an existing installation. The [handoff exercise](../../tests/acceptance/contributions/move_log.rs) saves the JSON bytes of the verified `Copy` as `Vec<u8>` under `copy` in the encrypted `host/activity` space. Only one such review fits this slot per installation, network pin and owner. The command never imports a report or refreshes the copy.

Set `dir` to that installation directory, such as the exercise's `phone/activity`. Use the original network and owner public credentials for `network` and `owner`. Each argument is the GUID, a colon and the 64 hex digits of the public key. Set `collection` to the activity collection GUID. These pins select the copy. Access depends on local account permissions and the installation key. Anyone who controls both can still read the saved history after a remote withdrawal.

~~~sh
tn-app retained "$dir" "$network" "$owner" "$collection" inventory
tn-app retained "$dir" "$network" "$owner" "$collection" select 1797292800
~~~

The inventory lists observation days in Unix seconds. The second command selects December 15, 2026 UTC. Look for the phone's original observation day and the day the IDS received its report. A replacement summary has its own acceptance time. Its accepting IDS can differ from the last IDS that supplied the copy. The age measures time since local refresh. Neither command verifies current grants, another device's holdings, pending uploads, backups or Archive commitments.

Copy the resource and recipient labels from the inventory into `resource` and `recipient`, including the prefixes such as `Item:` and `Ids:`. Either command accepts either filter or both together. Coverage describes matching rows. Missing evidence cannot establish that nothing happened. The retention terms and warnings about gaps apply to the whole collection.

~~~sh
tn-app retained "$dir" "$network" "$owner" "$collection" select 1797292800 --resource "$resource" --recipient "$recipient"
~~~

To remove the **entire local review**, run the unfiltered inventory again and set `token` to the value after **Clear token**. The command takes the same scope lock as the writer, authenticates the copy again and compares the digest of the encrypted file. Saving a fresh copy invalidates the token even when the contents agree. Clearing cannot erase earlier terminal output or establish physical erasure.

~~~sh
tn-app retained "$dir" "$network" "$owner" "$collection" clear "$token"
~~~

| Decision | What changes | What can remain |
| --- | --- | --- |
| Clear this installation | Under the installation lock, remove only the selected review copy and drop the in-memory view | Outbox, signing audit, pending writes, drafts, grants, obligations and other copies |
| Retire an IDS range | Future reads use the committed replacement or show a gap | Prior reader copies, provider retry evidence and external storage |
| End an Archive agreement | The supplier's retention obligation follows its own terms | The IDS and local copies, and possibly bytes still held by the supplier |

Run the [fixed month and replay checks](../../src/activity_sync/retained/tests.rs) without a network connection.

~~~sh
cargo test --locked --offline -p trust-network --lib activity_sync::retained
~~~
