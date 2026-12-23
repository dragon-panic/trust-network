# IDS collections for application grants, contributions and retained history

Proposed on 2026-12-22. [ADR 0073](../docs/decisions/0073-ids-contributions.md) · [Current IDS](../docs/services/identity.md) · [Master plan](permissions-master.md)

Use the [phase 0 CLI read](profile-capabilities.md#phase-0-limit-one-cli-operation) as the first item-scope check. Use ordinary private collections for the phase 3 grant trial. Run the same requests with restricted owner authority in phases 4–6. Return here for ordered contributions in phase 7, Observe reads in phase 8 and retention in phase 9.

Mira's laptop and phone contribute to her activity history. The phone loses the answer to a write and stays in a drawer for three months. While it's there Mira replaces a month of detail with daily totals, retires the originals and moves the collection. When the phone comes back, it mustn't recreate the month she deliberately forgot.

Build this for any collection that accepts contributions. Repeat the exercise with a weather station. The IDS should need no knowledge of a temperature, a permission decision or a daily total.

## Where the work belongs

| Owner | Responsibility |
| --- | --- |
| Collection owner | Select the model, contributors, retention terms, compactor and provider. Keep authority to change those choices separate from contributing. |
| Application Host and signing agent | Bind the admitted application to the approved caller. Keep signing handles and circuits in the host. The agent checks the executable, credential and purpose of each signature. |
| IDS and its profile | Enforce scope, admission order, limits, retries and retirement. Return verifiable evidence of what was accepted and what history remains available. |
| Participant SDK | Prepare and retry exact submissions, verify replies and checkpoints, recover cursors and expose gaps. |
| [Permissions work](permissions.md) | Define private activity values, redact observations, group actions, prepare summaries and present the participant's history. |
| [Archive](../docs/decisions/0032-ids-stream-references.md) | Retain selected bytes under a separate agreement when requested. |

**Starting point.** Today an [owner signs each resource](../docs/decisions/0004-profile-resources.md). Ordinary edits use conditional revisions. Removal retains history and counts toward the [limit of 1,024 revisions or a lower provider quota](../docs/services/identity.md#open-a-collection). Current [checkpoints](../crates/trust-protocol/src/resources/transfer.rs) commit to complete history. Preserve that behavior for ordinary collections.

## Phase 3. Compare owner and delegate access

### Scope a grant to an application

Mira runs Observe and Notes in the same desktop. She wants Observe to list her activity and follow changes. Notes should have neither right, even while Mira is editing a letter as the owner of both collections. She should be able to stop updates to Observe without closing Notes or withdrawing her phone's access.

Start with [existing IDS grants](../docs/protocols/authorization.md#delegate-access-to-identity-resources). A [grant](../crates/trust-protocol/src/authorization.rs#L208) names a subject GUID. The [IDS](../services/identity/src/collections/access.rs) accepts the owner or any live grant covering the caller, operation and scope. A second connection under the same subject carries the same rights. The host must control **which identity opens the circuit**.

Use the [phase 2 observations](permissions.md#phase-2-observe-a-save) and repeat the interrupted note save with an authorized writer. Keep the Observe reader separate. For the first comparison, use SDK clients and a host fixture with fixed caller bindings. A real application profile and simultaneous guest handles belong to phase 6.

### Try a dedicated delegate

- [x] Enroll a separate Observe identity for this installation and network. Give it only the necessary admission and private lookup permissions. Keep the association with the application local. A grant to this delegate tells the IDS which caller to accept. The participant trusts the host to reserve that caller for Observe.
- [x] Bind the verified application release, active persona, pinned network, assigned provider, profile and collection address to the approved delegate in host policy. The manifest requests operations. The participant selects the binding. Check it against the live instance before use. A guest cannot supply a credential, signing handle or service channel.
- [x] Use the delegate for both lookup and introduction through [`open_collection_at`](../crates/trust-client/src/routing.rs#L199). Keep the owner's subject in the collection address. Compare the caller seen by the [service](../services/service-host/src/endpoint.rs#L123) with the host's selection. Refuse a missing or mismatched credential without falling back to the owner, a shared circuit or another application. Keep existing connections isolated by binding.
- [x] Issue separate fixture grants for `List` and `CollectionChanged` on activity with independent issuance IDs and deadlines. Compare the [typed reader request](../src/agent/reader.rs#L25), which combines them. Record what the participant can withdraw in each case. Keep [key release](../docs/decisions/0018-private-readers.md) separate.

### Verify the boundary

Use two private collections with the same owner, IDS and outer schema. Run A with the owner, then B with the dedicated delegate. Use the shared delegate to diagnose accidental extra access. Exercise the following expectations for B, marking which denials rely on a local fixture. Verify those again in the real host in phase 6.

| Exercise | Expected result |
| --- | --- |
| List activity and follow changes | Observe gets the definition, pages and notices. Opening sealed values requires separate key authority. |
| Ask the IDS for Notes through the Observe delegate | The IDS refuses the private collection. A direct item read also needs its own `Read` grant. Check public queries separately. |
| Try the same request from the Observe guest | The host offers no Notes reference. Verify zero lookups and dispatches for that target. A service refusal alone would still disclose a request. |
| Repeat with owner and shared credentials in the fixture | Demonstrate the extra rights each obtains. Neither connection is available to Observe. |
| Submit an owner-signed edit as Observe | The IDS refuses it. A separate writer with item `Submit` can deliver that exact edit. A delegate-only signature fails. Collection `SubmitAny` also covers owner-signed replacements and removals. |
| Withdraw only the subscription on an open circuit | The next poll fails, listing survives and the phone remains authorized. Withdraw listing, restart and verify that replaying the old grant cannot restore access. |
| Block locally with a reply in flight | Stop delivery and close the affected circuits. Track [withdrawal at the IDS](../docs/decisions/0007-service-revocation.md) separately. Earlier copies remain readable to holders of the keys. |

- [x] Repeat across delegate key rotation, expiry, application replacement and uninstall. Grants follow the subject across key rotation. Review a replacement release before reusing the binding. Retire unused handles and track outstanding grants. Test reauthorization at the destination in phase 9.

**Exit check.** Record the caller the IDS authenticated for each request, the extra operations the owner could perform, the grants needed by the delegate and which data the host disclosed. Capture enrollment steps, contacts, messages, prompts and withdrawal behavior for [comparison with C](profile-capabilities.md#phase-4-limit-owner-authority-at-the-ids).

### Local comparison on 2026-12-22

The [two-note scenario](../features/services/resource_access.feature) uses two private collections under the same owner, provider and outer schema. The [comparison](../tests/acceptance/resource_access/trial.rs) uses disposable activity bytes. No decryption key is released. The [host fixture](../tests/acceptance/resource_access/binding.rs) verifies a signed test declaration and binds one instance. A real guest, agent prompts and destination reauthorization remain for phases 6 and 9.

| Actor | Setup and contacts | Result |
| --- | --- | --- |
| Owner A | Existing enrollment. In one isolated run the routed read took 46.897 ms. | Activity definition, list, snapshot and poll all succeeded. The same identity could also read Friday. |
| Dedicated reader B | One new key and registration with recovery signer, two admission permissions for network and provider, one private lookup permission and two IDS grants. Same workload took 47.648 ms. | The provider recorded that subject for each request. Reading an activity item directly, reading Friday, listing Notes and delivering Mira’s signed edit failed. The shared credential with an extra grant could read Friday. |
| Writer | Separate subject with lookup and item Submit. | A delegate signature failed. After a lost reply and restart, the same owner signature recovered one accepted edit and one notice. Withdrawal barred further recovery. SubmitAny then covered owner-signed replacement and removal. |

Both reads in IPC build `9b690b82dd39a37a` used seven SDK sends including two introductions, one private lookup and four IDS calls. Each used a fixture wallet with zero prompts. These timings include opening and closing. They exclude enrollment and do not count provider lookups or network admission traffic. The network and provider see the caller and the collection under Mira’s GUID. The application label stays local. The host delivered four results and withheld a fifth page after block. Invalid bindings and a Notes reference produced zero further SDK dispatches.

A new key under the same GUID kept both grants. The old key failed admission. Withdrawing changes stopped polling on an open circuit. The phone used its own cursor and kept receiving changes. Removing List stopped the remaining pages. Neither grant could be reinstalled after restart. Withdrawing the phone’s combined grant stopped both together. An item Read expired independently on an open circuit. Uninstall discarded the host wallet while an independent open circuit kept working until IDS withdrawal.

### Limit a circuit under the owner's identity

Carry A and B into the [capability trial](profile-capabilities.md#phase-4-limit-owner-authority-at-the-ids). For C, enforce the narrower list inside the IDS under Mira's owner identity. Compare both the reader and the writer, including recovery after a lost reply. The [phase 5 decision](profile-capabilities.md#phase-5-generalize-restricted-circuits) determines what the runtime implements. Keep those results with the [Observe review](permissions.md#try-observe-with-existing-ids-grants).

## Phase 7. Order and append contributions

Use the [phase 6 authorization model](profile-capabilities.md#phase-6-profile-the-runtime-and-signing-agent) for a new, explicitly selected collection model. Apply the [phase 1 retry contract](command-retries.md#phase-1-make-durable-commands-safe-to-retry) to each new mutation. Start with fixed capacity, complete history and no automatic disposal.

### Establish one order per collection

The [store](../crates/trust-store/src/lib.rs#L205) already serializes decisions. Its journal revision belongs to the provider. Today's [transfer checkpoint](../services/identity/src/collections/transfer.rs#L54) counts stored resource revisions. Withdrawing a grant leaves that count unchanged, and a destination can import many revisions in one journal entry.

- [x] Implement [the collection commit index](../docs/decisions/0073-ids-contributions.md#order-within-a-collection) in the collection aggregate. Under the same decision lock check authority, resolve retries, evaluate new preconditions and commit the next index with the effect and its evidence. Refuse overflow. During replay reject a duplicate, regression or unexplained gap. Rebuild from a verified checkpoint and its successors in the phase 9 compaction cases.
- [x] Specify which operations depend on the preceding collection index. Require it for a freeze of a reviewed snapshot. Bind policy edits to the reviewed policy revision. Allow independent appends against current authority without a collection read. Exclude transport staging, projection rebuilds and physical cleanup from the logical order.
- [x] Race two writers at index 41. Independent writes commit at 42 and 43 in either order. Drop the reply for 42 and retry after 43. Recover the original result and leave the head at 43. Repeat with two changes requiring 41. One commits at 42 and the other fails stale. Changing the expected index under the winning ID must conflict.
- [x] Race an append against withdrawal. If the append commits first it stays in history. If withdrawal wins, refuse the append even with an earlier signed timestamp. Reverse device clocks, restart, rebuild projections and compare the order seen by two authorized readers. Advance a second collection independently.

### Let a writer contribute one item

- [x] Specify a versioned IDS profile and collection definition for contributions. Separate the right to append from discovery, listing, reading, subscribing, revising, removing, managing grants, compacting and setting retention. Reject ordinary replacement and removal against a contribution. A correction is another contribution with its own provenance.
- [x] Bind an owner-issued [grant](../docs/protocols/authorization.md) to the actual submitter, service, profile, collection, allowed operation, expiry and limits. Require a separate owner signature on each exact IDS record, including a record containing an entire sealed batch. Retain a contributor's signature inside the value where source attribution matters. Check the current owner credential, record signature, assignment and submitter's authority independently, including during staging. Order withdrawal against the write under the [collection decision](../services/identity/src/collections.rs).
- [x] Let the owner approve a bounded signing path for contributions through a trusted signer. Verify the target, producer, operation identity, content commitment and limits before signing. Keep ordinary signing requirements in place until that path is explicitly supported. A disconnected thin client queues observations for the signer. An unsigned observation never enters the IDS as an accepted record.
- [x] Start with two independently authorized writers. Give each an opaque stream identifier and monotonically increasing batch sequence within a grant. Use a batch of one initially. The IDS assigns collection order. Neither writer needs to discover another writer's position. Prevent a contributor from spending the whole collection quota by bounding its bytes and rate.
- [x] Keep private values opaque. Validate visible scope, size and outer format at the IDS. Validate the inner schema after authorized opening. Exercise a trusted local writer with narrowly scoped sealing authority. For an independent device test separate writer key material and owner recovery before allowing private contributions. An append grant supplies neither the owner's signing key nor access to other writers' decryption keys.

**Exit check.** Both writers contribute simultaneously. Each gets evidence for its own submission. Neither can read, count, replace or retire the other's entries. Reject a delegate-only signature even with a live grant. Reject an owner-signed record delivered by an unauthorized caller. Accept the matching pair once. Repeat across rotation, withdrawal on an open circuit and an altered batch member.

### Batch and retry without duplicates

- [x] Set maximum encoded bytes and item count within verified transport limits. Admit a batch atomically. A malformed member, quota failure or authorization failure commits nothing. Larger uploads consist of independently acknowledged batches. Show which batches are confirmed, refused or unresolved.
- [x] Apply [stable command identities](../docs/decisions/0074-command-idempotency.md) to every mutation, including policy changes, compaction, retirement, freeze and import. For append use the collection, writer stream generation and sequence as the stable identity. Bind these fields and the ordered content to the owner signature. Persist the exact signed request before dispatch. A new connection, route lookup or retry attempt leaves the identity unchanged.
- [x] Give the entire batch one commit index. Use the signed member order within it, including after decryption by a reader. Bind the batch and accepting provider to the receipt. Keep the raw index out of limited writers' receipts. Within the retry window return the original acceptance for an identical authorized retry. Reject conflicting reuse and writer sequence gaps. Specify which refusals leave a sequence unused.
- [x] Persist each stream's accepted cutoff independently of payload retention. Keep enough evidence for retries within the promised window. Beyond that window reject a retired sequence without claiming to know which bytes were accepted. Close retired streams permanently and test that a fresh grant cannot reopen one. Bound the cost of tracking closed streams, for example by retiring whole generations at a checkpoint.

**Exit check.** Accept batch 7, drop the reply, restart and accept batch 8. Concurrent retries of 7 within the window yield its original receipt and no second notice. Changed bytes conflict. A malformed submission rejected before admission consumes no sequence. Exercise a closed writer generation now and repeat with expired evidence in phase 9. Losing contact across three batches leaves an explicit confirmed prefix.

- [x] Repeat the two-writer trial with weather station readings under an unrelated schema. Verify both clients can use the same grants, ordering and retry mechanisms without teaching the IDS what either value means.

**Phase 7 exit.** Replay after restart reproduces the committed order in both the activity and weather collections. A full collection refuses the next contribution explicitly. Continue with a bounded data set for phase 8.

### Evidence on 2026-12-22

The [four operator scenarios](../features/services/contributions.feature) ran on IPC build `0207e445e1a26567`. Two simultaneous deliveries with reversed producer times took positions 42 and 43. Both replies disappeared. Recovery after restart left the head at 43. Two reviewed freezes at 41 produced one change at 42 and a stale refusal. The other collection kept its own order. For each of activity and weather, two concurrent retries of the same writer's batch 7 after batch 8 recovered its original receipt. The owner saw nine distinct batches, then a full collection. [Rotation, withdrawal on an open circuit and stream reuse](../tests/acceptance/contributions/authority.rs) exercised the current authority checks. [Independent replay](../services/identity/src/collections/contributions/tests.rs) rejected duplicate, skipped and regressing indexes. The controlled clock covered quota, expiry and unresolved retries. The [signer test](../src/contribution_signer.rs) covered private envelope substitution, producer scope, backup and restart. The signer is a trusted SDK adapter with ordinary owner custody. A writer grant alone cannot sign. Durable outboxes in this exercise are test fixtures. The log has no automatic disposal, transfer or supported operator restore yet.

## Phase 8. Read and follow contributions

- [x] Offer bounded pages at a fixed snapshot in commit order. Keep event time inside private values. Recheck rights on every page and poll. Keep notice-only access separate from body access. Compare filtered pages and notices with the visible subset of a full replay. Use opaque cursors so hidden changes reveal no counts.
- [x] Specify change notices for appends and a fresh authorized snapshot when a cursor expires. Interrupt synchronization, repeat a page, deliver a late batch and resume. Test an independent reader against the same cutoff.
- [x] Run [Observe on two devices](permissions.md#phase-8-review-activity-across-devices) with a local IDS and a hosted IDS. Count actual visits and accepted batches separately. Rebuild the local view with the network disconnected.

**Exit check.** Authorized readers agree through the last confirmed cutoff. A late arrival appears once. Withdrawal ends the next dependent read or poll. The viewer identifies stale or missing sources. No summarization, retirement or move is needed to demonstrate the history.

See the [device trial](permissions.md#evidence-from-the-device-trial) and the [reader test](../tests/acceptance/contributions/readers.rs).

## Phase 9. Retain, compact and move history

### Enforce negotiated retention

- [x] Describe supported limits in the provider offer and pin the agreed policy revision. Start with age measured from IDS acceptance, retained batch count and stored bytes. Publish units, boundary behavior, minimum commitments, available space and the effect of changing terms on existing data. Keep producer clocks out of expiry decisions.
- [x] Decide at whole-batch boundaries. Preview the eligible range and the first batch's age boundary. Stage a summary when the active collection is full and protect its space once accepted. Refuse new contributions that would exceed the current or replacement quota. Where a summary is required, keep the detail until the owner commits retirement with an accepted summary. Test both orders of expiry and preparation.
- [x] Reserve physical space for the staged replacement and journal checkpoint. Exercise a full filesystem during compaction and recovery.
- [x] Distinguish removal from the active view, retirement of historic reads, physical space reclaimed, retained retry evidence and copies outside the provider. Account separately for payload, metadata, evidence and backing storage. Keep provider journals private. See [continuous use](#continuous-use-on-2026-12-23) and the [full filesystem and control cases](#retention-evidence-on-2026-12-22).
- [ ] Prove that steady use releases quota and bounds on-disk growth, including journals and recovery files, before advertising rolling retention. The fresh administrative ID test below rules out that offer under this profile.

**Exit check.** Fill a tiny collection, advance a controlled clock through an expiry boundary and accept another batch. Repeat over many windows and across a restart. Verify simultaneous limits, a protected minimum, a policy change, full storage and delayed cleanup. Report the oldest readable range and actual space used.

### Compact and move a collection

- [x] Separate lossless repacking from lossy summarization. Verify identical logical bytes and references after repacking. For private summaries an authorized client reads a fixed range, produces a signed replacement identifying the source cutoff and method, and verifies acceptance before requesting retirement. Limit the compactor to its granted work. A summary establishes what its author reported.
- [x] Commit a transition covering the exact input range, its verified checkpoint, policy revision and accepted replacements. Reject an overlapping retirement or changed policy. An append beyond the cutoff can proceed during summarization. Preserve its index and keep it outside the summary. A crash before commitment leaves the original range authoritative. After commitment readers count the replacement once. Resume cleanup independently. Avoid embedding private payloads in permanent journal entries. Rebuild the same state after interruption at every boundary.
- [x] Extend [transfer verification](../services/identity/src/collections/transfer.rs) for this model. Bind retained ranges, summaries, retired gaps, ordering, writer cutoffs, outstanding retry commitments, policy and backing references to a versioned checkpoint. Verify the retained data against it. Keep [full-history restore](../docs/decisions/0022-private-checkpoints.md) distinct. A compacted checkpoint cannot establish every discarded detail.
- [x] Bind the final freeze index and source assignment to the signed checkpoint. Stop writes on the source, including on open circuits. Verify and install the same index at the destination before switching the [IRS assignment](../docs/decisions/0005-collection-resolution.md). Importing or retrying the transfer consumes no collection position. Verify that only the destination can commit the successor after the switch, even if every original batch has been retired.
- [x] Keep old provider grants local. Reauthorize writers and readers explicitly. Resolve uncertain old batches against transferred evidence before creating new submissions. Never resubmit a stale batch under a fresh ID automatically.

**Exit check.** Interrupt summarization, cleanup and handoff independently. Refuse a missing retained batch, a skipped cutoff and a substituted summary. Compare the result with an independently saved checkpoint. Reconnect Mira's phone after the move. Recover its receipt where supported or show the unresolved range. No detail returns and no total doubles.

### Reconcile readers after retirement

- [x] Extend phase 8 pages and notices to cover authorized summaries, gaps and changes in coverage. A cursor that predates the available range, crosses an incompatible compaction or belongs to the old provider requires resynchronization. Never imply the missing interval was empty.
- [x] Run the [retained history review](permissions.md#phase-9-explain-retained-history) against two installations. Compare independent clients after offline contributions, retry, expiry, partial summaries and concurrent arrivals. Repeat the weather station case and reconcile expired receipts against the [command audit](command-retries.md#continue-the-audit-alongside-later-phases).

**Exit check.** A reader restarting from an old cursor can explain which days have detail, totals only or no evidence. An authorized late arrival appears once. Withdrawal ends the next dependent read and poll. A cached copy retains its own date and access conditions. Move on to [phase 10](permissions.md#phase-10-control-permissions-and-disclosures) when the viewer can show which evidence survived.

### Offer Archive retention separately

- [ ] Reuse [IDS streaming and Archive delivery](ids-archive.md) for sealed immutable segments. Keep storage supplier, price, duration, renewal, retrieval costs and release of keys separate. Obtain the required retention receipt before retiring local bytes. Test refusal and loss of that reply.
- [ ] Preserve exact references and verify recovered bytes. Show an unavailable or expired backing distinctly from a retired range. A handoff with an offline Archive can establish a reference before a full read verifies availability.

**Exit check.** Retrieve a historical segment after changing IDS, then repeat with the supplier offline and after expiry. The remaining collection still works. Archive backing is optional throughout.

## Checks and handoff

Start with the affected pure Rust tests. Add independent encoding vectors for new grants, contributions, receipts, checkpoints and notices beside [the existing vectors](../tests/README.md). Keep existing regression cases and add focused scenarios beside [resource access](../features/services/resource_access.feature), [identity resources](../features/services/identity_resources.feature) and [private collections](../features/applications/private_collections.feature).

~~~sh
cargo test --locked --offline -p trust-protocol --lib
cargo test --locked --offline -p trust-tests --test identity_resources
python3 -B tests/sandbox/build_spec.py
/home/dragon/.local/bin/tn-ipc-test spec features/services/resource_access.feature
/home/dragon/.local/bin/tn-ipc-test spec features/applications/personas.feature
/home/dragon/.local/bin/tn-ipc-test spec features/network/devices.feature
/home/dragon/.local/bin/tn-ipc-test spec features/services/identity_resources.feature
/home/dragon/.local/bin/tn-ipc-test spec features/applications/private_collections.feature
/home/dragon/.local/bin/tn-ipc-test architecture
~~~

Use the [installed launcher](../tests/sandbox/README.md) outside the parent socket filter. For desktop integration follow the [permissions checks](permissions.md#checks-and-handoff) with the application build. Record measured storage growth, recovery times, disclosure of metadata and the limits of each provider's offer. Update the [IDS guide](../docs/services/identity.md), [profile registry](../crates/trust-protocol/src/profiles.rs), SDK, independent client, agent policy and affected tests together as each capability lands. Keep the plan separate from current guarantees.

The [independent notice vector](../tests/README.md#follow-one-contribution-stream) covers the signed initial cutoff, two filtered pages and a quiet poll. The Rust verifier rejects changes to the stream, request cursor and limit. The vector uses synthetic batch digests. The live reader scenarios test authorization separately.

### Continuous use on 2026-12-23

The [continuous weather trial](../services/identity/src/collections/contributions/retention/tests.rs) submitted 48 two-byte readings at six-second intervals, reopening the journal for each operation. With one protected batch, six-second expiry and a 90-second retry interval, the oldest readable sequence at the end was 48. Receipts 33 through 47 remained after their values were reclaimed. The IDS returned the original receipt at 90 seconds and refused the retired sequence at 96 seconds. The writer spent 96 lifetime bytes. Only two counted toward active storage.

One run measured 2,059 bytes for the signed batch including its two value bytes, 18,392 bytes for retired entries, 2,424 bytes for four signed control decisions, and 4,086 bytes for remaining journal, bounds and metadata. The four files contained 26,961 bytes and occupied 36,864 allocated bytes. There was no external backing. Before and after maintenance, file contents peaked at 30,299 and 26,979 bytes respectively. These measurements include recovery files present at the sampling points. They exclude transient allocations inside maintenance, directory blocks and external copies.

On IPC build `1a08e3b659c5f0cb`, `--timings spec features/services/contributions.feature` passed eight scenarios. The phone’s [summary recovery and move](../features/services/contributions.feature#L52) took 2,313 ms. The [station’s expired receipt](../features/services/contributions.feature#L62) took 2,083 ms. Both times cover whole scenarios, including setup, independent checks and shutdown. The IDS sees the outer schema, byte counts, writer and timing. A reader limited to one stream sees its own opaque cutoff.

The [current contract](../docs/protocols/service-profiles.md#recover-a-durable-command) retains successful administrative decisions in the local journal without time expiry. Replaying the same policy change through the trial produced the same signed answer and no growth. Issuing distinct operations still grows the journal as measured below. Keep the rolling offer closed. A different contract would need a durable way to reject every retired administrative ID before deleting those decisions. Archive backing remains optional and unimplemented for this collection model.

### Retention evidence on 2026-12-22

[Weather](../services/identity/src/collections/contributions/retention/tests.rs) reached both limits with two readings totaling four bytes. At age 59 both still read. At age 60 the newest remained protected. With a required summary even the older reading stayed. The provider refused another reading. Changing the terms invalidated the earlier preview. Committing retirement freed quota before cleanup removed the payload. Exact retries succeeded through second 90 and reported uncertainty at 91.

The [controlled clock tests](../services/identity/src/collections/contributions/retention/tests.rs) exercised both orders under the collection lock at age 60. Expiry first invalidated the summary inputs. Preparation first kept both readings through maintenance before and after summary acceptance. Retirement then replaced just the first reading. In a second trial, a two-byte summary replaced one byte. A later two-byte append would have fit the active view but exceeded the four-byte limit after retirement. The IDS refused it and accepted one byte at the same sequence. The append kept its position through retirement.

Over 32 more windows the provider reopened and verified the journal after each cleanup. The oldest readable sequence at the end was 34. The measured peak after cleanup was four files totaling 9,316 bytes of contents and 16,384 allocated bytes on this filesystem, including two active value bytes. Signatures and filesystem allocation vary. This measures one unpriced inline weather stream and a fixed number of administrative decisions. The operator [repack](../crates/trust-store/src/journal.rs) needs temporary space. It preserves control receipts, grant limits and generation cutoffs. There is no unbounded rolling offer or Archive prerequisite.

The [handoff trial](../tests/acceptance/contributions/move_log.rs) froze the log with an open writer, retried transfer and switched the actual IRS assignment. The [independent checkpoint checks](../services/identity/src/collections/contributions/transfer/tests.rs) changed a summary, omitted a payload, skipped a writer sequence and repeated a transfer with no original batches. All eight contribution scenarios passed on IPC build `92d98058b28e6fcb`. The [daily review](../src/activity_sync/retained.rs) keeps source matching evidence inside the sealed summary. It can reach the single-batch limit. The authorized reader must then choose a smaller eligible prefix. A summary cannot attest to an unobserved recipient action.

The [full filesystem check](../tests/sandbox/README.md#exercise-a-full-filesystem) ran on a separate 256 KiB tmpfs. With no free blocks, the prepared summary failed before acceptance. Reopening showed the original index and both readings. After the operator freed space the summary and retirement committed. Filling the volume again prevented checkpoint reservation. The reopened IDS returned the same receipt even while full. After space returned, maintenance preserved the index and the single replacement. [Journal tests](../crates/trust-store/src/journal/tests.rs) also injected allocation failure independently for the replacement and bounds. Preallocation applies at each staging operation. There is no reservation for future operations or filesystem metadata.

The [administrative receipt test](../services/identity/src/collections/contributions/retention/tests.rs) held two value bytes constant in one signed file of 2,068 bytes. Sixteen fresh successful no-op requests left the index unchanged. After repacking each time, signed decisions grew from 1,825 to 11,570 encoded bytes and all four files together grew from 7,836 to 18,548 bytes, with allocated space rising from 16,384 to 28,672 bytes. This rules out advertising a fixed physical bound under continuing administration. Expiring those decisions would change recovery and requires an explicit retry contract.
