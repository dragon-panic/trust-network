# IDS tracking and Archive discovery under load

**Implemented · 16 December 2026** · [Decision](../docs/decisions/0042-archive-trackers.md) · [Measurements and discovery gaps](../docs/experiments/archive-trackers.md) · [Archive distribution](archive-distribution.md) · [Block market measurements](../docs/experiments/block-market.md) · [Directory](../docs/services/record-directory.md)

Mira publishes a recording through IDS A. Jo opens it and buys the first minute through Archive X. X keeps those blocks and announces its coverage to A. When A gets busy, X sends its next announcement to the nearest eligible Directory tracker. Lee opens the same revision through A, chooses Archive Z and finds X through that tracker. If the tracker gets busy too, the same rule applies one step farther out.

The hosting arrangement covers ordinary coordination. A quiet publication should generate no fallback traffic. Additional operators accept load under their own terms. Let ordinary supplier announcements populate and replenish the mirrors. Start without proactive replication, tracker synchronization or a global supplier inventory.

**First working result** — stop the original supplier and Jo. Start with an empty fallback. Make A decline tracking while it continues serving items. Show the gap before X renews, then recover the exact signed bytes through Z using X's next announcements alone. Include the encrypted index. Count every request back to A.

## What travels where

| Participant | Responsibility |
| --- | --- |
| Assigned IDS | Authorize the fresh item read and identify its preferred tracker in the authenticated delivery information. Budget tracking separately so it can shed that work first. |
| Reader | Choose the serving Archive and approve disclosure of the tracker and, separately, neighboring ciphertext addresses. Retain the item link, grants and index key. |
| Archive | Buy and verify each block under its own identity. Look up and announce eligible holdings using the same ordered destinations. Keep lookup, publication and paid purchases independently configurable. |
| Tracker | Accept signed, expiring supplier records, answer from local knowledge, signal overload and limit probes to a busier predecessor. No authority to grant item access or promise delivery. |

The IDS that supplied the resource determines the first tracker for that interaction. A and B can track identical ciphertext independently. The same Archive can serve both from one verified holding. Scope discovery and publication by approved tracker context, even when the physical cache and in-flight acquisition are shared. A request through B cannot silently reveal an existing A holding to B.

Start with the existing [group description and coverage mask](../docs/services/archive.md#grouped-discovery) as the baseline. One supplier signs one value per group per update. Four or eight mask bytes describe up to 32 or 64 individual block positions. Compare this with one announcement covering the whole resource, where each bit represents a range and the buyer asks the supplier about specific blocks. Keep the ordered hashes out of the tracker. Roots and continuation pages use individual hashes throughout the comparison.

The [65-block trial](../docs/experiments/block-market.md#one-reader-and-65-consecutive-data-blocks) gives us a starting point. With one index block, a supplier published 66 individual records in 276,844 framed bytes, four records in 15,265 bytes at width 32, or three in 11,624 bytes at width 64. Those figures cover initial publication. A short lease can spend those savings many times over on an unread file. Compare complete renewal cycles before choosing a default.

## Work in order

### 1. Track one publication at its IDS

- [x] Give the IDS operator an optional tracker with separate admission, capacity and work queues. Reuse [signed Directory records](../crates/trust-protocol/src/directory.rs) and local storage rules. Keep tracking outside the item transaction and the persona's signature. A busy tracker must never prevent an otherwise valid item reply.
- [x] Carry an optional preferred tracker GUID from the authenticated item reply through the [supplier pool](../crates/trust-archive-client/src/pool.rs) to the chosen Archive. Scope the hint to the read, including the first root request. Resolve the service and profile through the IRS. A hint gives no permission to contact an arbitrary endpoint, publish stock or spend credits. Explain that a tracker GUID can reveal the hosting relationship.
- [x] Let an admitted original supplier announce its retained stock under an explicit policy. Give it the approved tracker and relevant group descriptions during provisioning. Let X opt in after acquisition. Coalesce mask changes, withdraw lost positions and cap contexts per holding. Keep known suppliers, ordinary Directory discovery and direct IDS streams usable independently.
- [x] Combine simultaneous identical discovery requests at one Archive within the same disclosure policy and tracker context. Reuse valid leads between quotation and acquisition, rechecking stock and terms. A lookup alone must never trigger a purchase.

**Check** — publish the same ciphertext through A and B. Use separate readers and tracker inventories. Verify both routes, a private reader's refusal to disclose the tracker, a denied item read and a collection move. Inspect what X, its seller and each tracker learned. Healthy A with sufficient stock should produce zero fallback calls.

### 2. Let renewals build the first mirror

- [x] Start with one approved fallback and two independent Archives. Send announcements and lookups to the primary first. On authenticated busy or bounded transport failure try the fallback. Keep permission denial, invalid evidence, full record slots, incomplete answers and an empty local view distinguishable. Never turn a denial into wider disclosure.
- [x] Give a busy tracker a bounded retry interval. Cache that indication across callers at each operator. Allow the IDS to include it with an item reply so new readers can skip a known busy tracker. Scope a local timeout to the observer. Do not let a caller declare a third party unavailable.
- [x] Adapt the [publisher journal](../tools/tn-node/src/listings.rs) to remember every destination that may hold a live record, including one whose reply was lost. Retry the same signed revision after uncertainty. Supersede changed coverage, withdraw from affected destinations and retain replay protection through expiry. Do not renew every old destination indefinitely.
- [x] Schedule staggered renewals before expiry and by the earliest holding deadline. Today's group lease is at most 60 seconds. Individual listings can live for 86,400 seconds. Test a common short renewal interval for tracker-managed roots, index pages and masks against reannouncing live holdings in bounded batches when the destination changes. Include the time to detect failure for an idle supplier with just one hash.

**Check** — run the first working result with no live source preset at Z. Force an outage just after renewal. Show when the first offer, the root and every requested position become available. Try a sole supplier, many copies of the opening with one rare tail, a lost acknowledgment, restart and eviction during failover. Until coverage arrives, report incomplete discovery or the missing hash. Never report a successful read from a mask alone.

### 3. Cascade under load and return gradually

- [x] For each availability key, rank eligible fallback providers by the [Directory's XOR distance](../services/record-directory/src/routing.rs) to their hashed GUIDs, breaking ties by GUID. Try A first regardless of distance, then D1, D2, D3 in order. Start with a shared configured provider set and fixed attempt, time and byte budgets. Use the same ranking for lookup and publication. Keep routing in operator code and referrals out of reader applications.
- [x] Make tracker operations local at each tier. The ordinary peered Directory can search up to 24 peers and replicate a write to three. Running that search on each fallback would send work straight back into the overload. Have the requesting operator advance on refusal due to load or timeout. Never cycle through a visited provider.
- [x] Apply a circuit breaker at each Archive and fallback tracker for each upstream service. Share it across keys for service-wide overload. Bound state, active work and queued requests. Limit per-key overload to that key. Separate tracker health from IDS item availability.

| State | Behavior |
| --- | --- |
| Closed | Use the preferred route. Open on explicit busy or repeated transport failures. |
| Open | Suppress normal traffic to that upstream. Mirrors answer and accept announcements locally. Wait for the retry deadline with jitter and capped backoff. |
| Half-open | Allow one probe in flight per operator and upstream while demand persists. A failure reopens the circuit. A success admits a small, increasing share of traffic. |

- [x] Allow an active mirror to probe only a configured predecessor under its own admission policy. Use a cheap health query independent of item reads. Relay a predecessor's busy signal only with verifiable issuer, scope and deadline. Count aggregate probes from independent operators. No probes from idle mirrors. Test simultaneous cooldown expiry and flapping under sustained load.
- [x] Expect buyers and sellers to disagree temporarily about which tier is healthy. On missing coverage, including an empty answer or a failed stock check, try the previous active destination and then the next eligible tier within the same budget. Skip open circuits. Keep a usable supplier while it remains eligible. Let renewals refill recovered tiers and old leases expire. Avoid a bulk copy on recovery.

**Check** — saturate A, then D1. Serve through D2 while both upstreams see only permitted probes from operators with open circuits. Recover in both orders. Partition one supplier from A while a buyer can reach it. Vary the eligible peer sets. Verify bounded attempts, no stale resurrection and no duplicate paid orders. Stop every tracker and repeat a warm delivery. Stop every supplier and require an explicit failure. Stop the assigned IDS and require a fresh item read to fail.

### 4. Compare one announcement per resource with exact group coverage

Give each supplier one signed data coverage record per encrypted stream at each active tracker. Divide the stream into 32 or 64 contiguous ranges. A **presence** bit means the supplier holds at least one verified block in that range. A **complete** bit means it holds every block in the range. In the two-mask variants, publish both masks together in the same revision.

| Variant | Presence bits | Complete bits | Raw mask bytes | Blocks per range for 4,096 data blocks |
| --- | ---: | ---: | ---: | ---: |
| Single 32 | 32 | — | 4 | 128 |
| Double 32 | 32 | 32 | 8 | 128 |
| Single 64 | 64 | — | 8 | 64 |
| Double 64 | 64 | 64 | 16 | 64 |

**The most revealing comparison is single 64 against double 32.** Both spend eight bytes. One locates stock twice as precisely. The other tells the buyer which ranges a supplier can serve in full.

- [x] Derive a versioned discovery key from the ciphertext root. Bind the layout, data block count, width and mask format to the signed announcement. For `N > 0` data positions and width `W`, map zero-based position `i` to `floor(i × min(N, W) / N)`. Use checked arithmetic and the existing low-bit-first convention. Clear unused bits. Reject completeness without presence. A stream with no separate data blocks needs only its index. Test short streams, uneven divisions, repeated hashes and page boundaries with independent vectors.
- [x] Let the reader opt in to linking requests across the stream. Supply bounded position and hash information from the authenticated index without disclosing the index key, share link or item permissions. Verify holdings before advertising. A supplier with unknown positions cannot claim a complete range. Measure the cost of learning and retaining the mapping. Keep ordinary hash discovery available.
- [x] Coalesce changes and publish when a bit changes, the offer changes or renewal is due. Clear completeness on the first lost position and presence on the last. Withdraw an empty record. Exercise progressive acquisition, eviction, corruption and restart. Verify that unchanged masks avoid extra updates when lease and offer terms allow.
- [x] Have the buyer prefer complete ranges among otherwise equivalent offers. For partial ranges, ask the Archive about the exact hashes needed. Start with existing stock queries. Compare a bounded, direct bitmap reply for a batch of 32 or 64 requested hashes if individual queries dominate. Keep this exchange out of the tracker. Verify each purchased block and try another supplier when coverage falls short.

**Check** — give one supplier all 4,096 blocks and another just one block in each of the 64 ranges. Both have identical presence masks at either width. Only the first can advertise complete ranges. Request positions the sparse supplier lacks, then evict a block from the complete supplier. Confirm the buyer finds any remaining copy or identifies the missing hash. Repeat through an initially empty fallback populated by renewals.

### 5. Find the cheapest useful operating point

- [x] Extend the [storage experiments](../experiments/storage/) with a reproducible driver and raw results. Replay identical holdings and requests against supplier discovery without coverage hints, all four resource masks, exact groups of 32 and 64 blocks and individual hashes. Use the same stock checks and purchase rules. Compare the current Directory path, IDS tracking alone and the cascade. Combine concurrent lookups on the Directory baseline too.
- [x] Use a stream large enough for many blocks per range. Compare complete copies, sequential playback, short seeks, scattered reads, a rare final block and progressive eviction. Count candidate suppliers contacted, exact inventory queries and bytes, and how often a positive bit leads to a supplier missing the requested block. Separate coarse coverage from stale records. Include advertising, index discovery, renewals and peer traffic in the cost per successful read.
- [x] Start with a quiet publication over multiple lease periods, a short seek and a 65-data-block stream. Run 1, 10 and 100 simultaneous readers through shared and separate Archives. Vary supplier count independently. Exercise the 65th supplier against the current 64-slot limit. Repeat with staggered and synchronized announcements, partial masks and a cold fallback.
- [x] Record per-operator and total bytes, calls, signatures, live records, queue peaks, refusals, retries, probes and time spent overloaded. Separate idle renewal cost per hour from cost per completed read. Count descriptions, framing, IRS work, failed calls and withdrawals. Track first verified byte, completion, missing-position duration and fresh IDS read latency under load. Report repeated runs and tail latency.
- [x] Compare the hosting operator's cost with the work shifted to Archives and Directory peers. Respect admission and paid budgets at every tier. Distance creates no obligation to subsidize another operator. Use metered work and explicit capacity agreements for the trial. Keep tracker billing outside the first implementation.

**Decision** — publish the cost and recovery curves by workload. Choose the simplest coverage format, width, renewal interval and fallback depth that meet the observed availability and disclosure needs. Report whether doubling the range count or adding completeness saved enough peer inquiries to justify its update cost. If sparse coverage recovers too slowly, compare selective replication of roots or rare positions before adding general synchronization. If one hot key still saturates each successive tracker, measure load sharing separately from failover.

## Verification and scope

Before changing contracts, record the proposed tracker role and disclosure rules in an ADR. Reconcile [Archive independence](../docs/decisions/0031-stream-shares.md), [IDS delivery](../docs/decisions/0032-ids-stream-references.md), [provider-owned routing](../docs/decisions/0033-record-directory.md) and [group disclosure](../docs/decisions/0040-archive-group-disclosure.md). Keep the tracker service distinct from IDS authority even when one operator runs both. Version changed semantics and update the SDK, operators, independent implementations, signed vectors, guides and executable scenarios together.

Use separate homes and processes through the [installed offline launcher](../tests/sandbox/README.md). Test breaker transitions with controlled time and confirm actual traffic with the outside SDK consumer over local IPC. Add the new scenario and driver paths to these checks as they land.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_trackers.feature features/services/archive_groups.feature features/services/archive_resources.feature features/services/block_market.feature features/services/record_directory.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_trade.feature features/services/archive_distribution.feature features/services/archive_popularity.feature features/services/archive_interop.feature
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/archive-groups.py experiments/storage/archive-distribution.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/archive-trackers.py
python3 -B experiments/storage/archive-masks.py
python3 -B experiments/storage/archive-tracker-report.py
"$HOME/.local/bin/tn-ipc-test" architecture
"$HOME/.local/bin/tn-ipc-test" workspace
```

**Done when** — an independent reader recovers the original signed bytes through two overloaded tracking tiers using only supplier renewals, normal service resumes without a burst of retries, idle fallback traffic ceases and measurements show who paid the coordination cost. Document any gap where supply existed but discovery failed.
