# Kerux screening plan for organizer exit

This plan records the proposed sequence and acceptance criteria. See the [operator guide](kerux-operators.md) for current behavior and the [exit experiment](../experiments/kerux-exit.md) for reproduction commands and results.

Jo buys access to Mira’s film, starts watching through a film society and earns credits serving part of his cache. The studio closes, the first catalog goes offline and one household leaves. Jo rotates his credential, finds the same edition through the library and finishes the screening. Everyone can account for what they paid or earned without asking Mira or a network administrator for help.

The [review](kerux-review.md) identified the gap. At the start of the plan the player could switch between two named archives. The paid swarm could recover an indexed file and post credits. This plan connects those paths and then tests whether a second community can operate its part independently.

## Decisions for the first trial

These choices define a reproducible fixture. Individual operators can offer different terms.

| Decision | Proposed rule |
| --- | --- |
| Publication | Mira signs one indexed MPEG-TS edition. Both catalogs list the exact signed bytes. The publisher funds overlapping custody through the end of the trial. |
| Access | Jo pays Mira 100 cooperative credits once for membership covering this edition. The issuer binds activation to the signed offer, Jo’s identity and the original posting. Retrying a lost activation reply recovers the same membership. Creator compensation is covered for its term. |
| Continuity | Before closing, Mira deposits the indexed share at an independent key service and authorizes a narrowly scoped delegate to confirm an existing member’s eligibility through expiry. Neither can change the price, payee, edition or membership term. |
| Delivery | Each household decides whom it will serve and at what price. Jo approves a separate total delivery cap. The custodian enforces it across hosts, processes and credential changes. The clearer determines earnings from matching evidence. |
| Seeding | Jo opts in, selects cached ciphertext and names his price. A second member buys a range from him under a separate budget. Jo’s earnings never increase his delivery cap automatically. |
| Exit | The studio, Mira’s signing wallet, staging storage, first catalog and one household become unavailable. The two networks, independent identity and key services, delegate, surviving households, tracker peers, clearer, custodian and audit service remain available. Test their outages separately. |

Keep membership, delivery, retention and seed earnings as separate statement lines. Use cooperative credits throughout this trial. Preserve existing picodollar statements in their original units. Defer referrals, creator pools, adaptive streaming and a new player interface.

## Implementation sequence

Deliver each stage with passing acceptance scenarios before building the next. Introduce the public commands and their tests together. Keep the small cases in the ordinary suite and the paced trials in `experiments/`. Preserve the existing file, archive interoperability, media and paid swarm scenarios throughout.

### 1. Recover a screening when a service is down

**Start here.** Reproduce the [failed status query](kerux-review.md#two-checks-from-this-review) against the four-second fixture. Change [media metering](../../applications/kerux/src/media/meter.rs), [playback](../../applications/kerux/src/media/mod.rs) and the [reader transport](../../crates/trust-transport/src/lib.rs).

- Read and deduplicate local receipts first. Query archive and clearing independently with bounded deadlines. Return a source, observation time and outcome for each. Preserve the existing successful output or version the new response. Label stale, unavailable, refused and invalid evidence separately. Only a verified balance can establish zero.
- Record the edition reference and the next segment after a complete output write and flush. Keep that checkpoint separate from block verification, filing and payment. A pipe can establish output progress. Only a cooperating player can attest to actual viewing.
- On interruption, show the last complete segment, pending orders, verified bytes, receipts awaiting filing and the additional exposure of a retry. Status and reconciliation must never purchase another delivery.

**Pass when** the archive alone, clearer alone and both can go offline without hiding local evidence or hanging the command. Kill playback mid-segment and just after output but before checkpoint persistence. Repair a seekable output to its last committed boundary and compare it with the source. For a pipe, disclose the possible repeated segment and resume at a complete boundary. Replay filings without a second fee.

### 2. Play one indexed edition locally

Build a new signed edition profile alongside the current 16 MiB format. Connect the [playlist importer](../../applications/kerux/src/media/playlist.rs) to the [indexed writer](../../capabilities/content-addressing/src/lib.rs) and [range reader](../../capabilities/content-addressing/src/read.rs). Sign the format, root, total length, segment offsets, lengths and durations. Keep host choices outside the edition. Persist the prepared publication so a retry preserves its root.

Stream input one segment at a time. Give playback one interface for obtaining verified ciphertext. Start with a local block store, then plug in paid retrieval in stage 3. Reuse the manifest and shared boundary blocks across seeks and restart. Validate all ranges before purchase.

**Pass when** a film over 16 MiB decodes, a cold seek skips unrelated payload, a warm seek buys or fetches no cached block, and resumed output matches the source. Compare peak memory at 32 and 256 MiB with fixed segment and cache bounds. Reject inconsistent ranges and corrupt blocks. Keep the existing signed edition fixtures readable.

### 3. Let the player purchase delivery and sell cached blocks

Reuse [membership issuance](../../services/keydesk/src/lib.rs), [paid downloads](../../capabilities/swarm/src/download.rs), [delivery evidence](../../capabilities/swarm/src/delivery.rs) and [custodian postings](../../services/payment/src/lib.rs). Split this stage into three independently testable changes.

1. **Purchase and publication.** Check signed custody receipts against the full index before marking the release ready. Require every data block on two distinct households and every index page on all three. Bind a single membership purchase to the accepted offer. Test interruption between posting and activation. The player obtains the indexed share through membership without a publisher-side ticket.
2. **Budget and recovery.** Introduce a custodian-recognized screening budget tied to Jo’s identity and edition. Allocate each order atomically against it. Give each attempt its own reference so a replacement can coexist with an uncertain order for the same address. Persist verified ciphertext and evidence before filing. Recover saved evidence and posting replies without fetching again. Refresh discovery when a provider disappears. Permit automatic substitution within the cap only when the previous attempt is known to have incurred no liability.
3. **Household settlement.** Give each provider a configurable limit on bytes sent without acknowledgment. Relay signed acknowledgments or settlement confirmations back to that provider. Pause at the limit and test recovery. Support explicit cache sharing through the existing provider enrollment, inventory, lease and permit decisions. Attribute the next member’s payment to Jo’s payout account.

For a cap of 1,024 credits, 256 already posted and 512 still reserved leave 256 available. A 512-credit replacement must stop. If the original reservation expires and the custodian confirms a refund, 768 become available. Ask Jo before ordering a replacement for an uncertain dispatch. A hold remains part of reserved funds. A refund returns capacity once.

**Pass when** two competing workers cannot exceed the cap, an overpriced host dispatches zero bytes, an unmatched dispatch earns zero automatically, and a lost posting reply yields the same signed posting on retry. Show one membership charge, all host payments, pending liabilities, refunds and independent seed earnings. Replaying cached media incurs zero delivery cost. Remove the last copy of a required block and report the exact missing address and recoverable progress.

### 4. Repeat under independent operators

The first three stages can use the local lab. Now move the [catalog](../../applications/kerux/src/media/catalog.rs), [identity lookup](../../services/directory/src/lib.rs), [household endpoint](../../capabilities/swarm/src/service.rs), key service, delegate, clearer and custodian behind explicit service interfaces. Start with the existing stream transport. Publish versioned request and response examples for the new decisions.

- Give the society and library separate directories, admission policies and state. Resolve service identities and routes from network attachments. Test with isolated filesystems and independently launched services. A client receives its own wallet, attachment, film link and retained viewer state. Only the owning service opens its wallet and journal.
- Federate just the records needed for the screening. Move a provider and add a third catalog without recompiling the player or re-signing the edition. Conflicting authority must stop the affected lookup and leave unrelated services usable.
- Rotate Jo’s credential through his identity provider while Mira is offline. Have the delegate confirm continuing membership, the households independently issue replacement permits and Jo authorize future spending with the new credential. Carry forward the same budget, prior postings and unresolved reservations. Keep historical orders verifiable under their original credentials.
- Repeat with the delegation withheld, a household refusing permission and the key service unavailable. Show which decision is missing and what the cache still permits. A fresh client with no key must report unavailable issuance when the sole key service is down.

**Pass when** the library serves the original signed edition, the rotated viewer recovers access and resumes within the original cap, and all old receipts reconcile exactly once. No fixture administrator may copy wallets, rewrite grants or edit journals during recovery.

### 5. Measure and reduce the cost

Capture a baseline before optimizing. Repeat the [four-purchase experiment](kerux-review.md#two-checks-from-this-review) with short and long payment and custody histories varied independently. Record lock wait, events replayed, files written, evidence bytes, circuit openings and latency. Compare the [event store](../../crates/trust-store/src/lib.rs) with rebuildable snapshots first, then bounded batches. Keep a change only when it improves the targeted cost and preserves recovery, spending limits and the host’s agreed exposure. Delete projections, rebuild and compare balances and receipt references.

Run a paced ten-minute screening with a concurrent seeker. Compare one host and three households using identical content, tariffs and link conditions. Run both healthy and interrupted cases. Start with an 80 ms round trip, seeded jitter of up to 20 ms and aggregate throughput capped at twice the average encoded bitrate. Record the seed and fault schedule. Report first frame, seek latency, stalls, repeated bytes, unpaid dispatches, held credits, operator minutes and cost per completed screening. Report failed attempts in the denominator for completion rate and include their costs. Separate deliberate pauses from network stalls.

**Pass when** results are reproducible from a clean directory, the accounting checks hold in every run and the report shows what redundancy costs per additional completed screening. If the completion count is unchanged, report the cost difference directly. Keep machine-dependent timings outside the correctness suite.

## Final fitness test

Build one release-mode driver and a long-running Gherkin scenario following the [paid swarm trial](../../experiments/storage/cas-paid-swarm.py) and [paced screening](../../experiments/kerux/kerux-performance.feature). Run the following sequence against public commands. Use a short fixture over 16 MiB for fault injection and repeat with the paced film.

| Step | Action | Evidence required |
| --- | --- | --- |
| 1 | Mira publishes one cut. Alice, Bob and Carol accept overlapping custody. The society and library list it. | Identical signed edition references, complete redundancy map and funded retention terms. No household holds the whole film. |
| 2 | Jo buys membership through the society, accepts a delivery cap and plays the first third. A second member buys a cached range from Jo. | One creator posting, a playable prefix, Jo’s seed posting and an unchanged delivery cap. |
| 3 | Stop the studio, publisher, staging storage and society catalog. Remove the household selected for an upcoming uncached block. Drop a posting reply for a separate verified order. | The run records each outage. The remaining households cover the suffix. Local progress is visible and the lost posting is recovered once. |
| 4 | Rotate Jo’s credential. Restart his player with its receipt journal and checkpoint, clearing its cached decryption key. Open the edition through the library. | The same membership yields a fresh share. New permits cover the replacement credential. A fresh introduction with the former credential fails. The original budget survives. |
| 5 | Resume at the checkpoint, finish the film and reconcile twice across service restarts. Close the retention period and settle audit results. | Joined output matches the source digest and decodes both tracks. At least two households served verified blocks. Each provider can verify its own statement. Failed or inconclusive audits show their agreed disposition. |
| 6 | Rebuild read models and independently verify the evidence bundle. | Identical balances and posting references. No second membership charge, duplicate posting, unexplained debit or excess spending. |

The driver may provision the fixture and inject the scheduled faults. Recovery must use the same operations available to participants. Log viewer approvals separately from manual operator interventions. **The target is zero calls to Mira or an administrator after publication.** Record initial setup work too. Repeat with a human operator before drawing conclusions about labor savings.

For every run retain the fixture recipe, versions, clocks, fault log, public references, output hashes, signed statements, reconciliation totals and intervention log. Keep private playback material out of the report. Require these checks for each completed run.

- Delivery cap equals posted delivery plus outstanding reservations, including holds, plus unused capacity. Report unresolved local allocations separately until the custodian confirms their state.
- Jo’s delivery debits equal provider delivery credits. The second member’s payment to Jo balances separately. Mira’s membership income and retention spending each reconcile to their own counterparties.
- At each fault, verified output is recoverable and no new liability appears without authority. An unavailable source is never reported as a zero balance.

## Work queue and completion record

Start with the offline-status regression in [media hardening](../../tests/acceptance/media/hardening.rs). Add each subsequent scenario with its Rust step definitions. Keep the production suite free of unbound future steps. Run `cargo test --locked --offline` after each stage and repeat the existing paid swarm and paced experiments before final acceptance.

The final implementation should deliver `experiments/kerux/kerux-exit.py`, `experiments/kerux/kerux-exit.feature`, a sample measurements file and a walkthrough with reproduction commands. Record actual outcomes in [MILESTONES.md](../../MILESTONES.md) only after the corresponding checks pass.
