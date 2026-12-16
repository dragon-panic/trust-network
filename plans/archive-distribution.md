# Archive distribution through use

**Verified on local IPC · 16 December 2026** · [Service identity and purchasing decision](../docs/decisions/0039-archive-intermediaries.md) · [Group disclosure](../docs/decisions/0040-archive-group-disclosure.md) · [Payment evidence](../docs/decisions/0041-archive-payment-evidence.md) · [Block market](ids-archive.md) · [Measurements](../docs/experiments/block-market.md#distribution-through-ordinary-reads)

Jo watches fifteen seconds of a recording through Archive X. X buys the missing ciphertext from Y and keeps it. Jo shuts down his computer. Lee asks Archive Z for the opening. Z finds X, buys those blocks and becomes another supplier. Neither Jo nor Lee runs a server or publishes an inventory.

**First working result** — two customers with empty local caches request the same block from X. One upstream transfer supplies both. Shut down Y and the first customer. A third customer can still buy the block from X. No operator runs a cache or advertisement command for that hash.

## Keep the resource model simple

An application, a library maintained by a group and a film are signed IDS resources. Each owner can publish a link identifying the network, identity and resource together with the key needed to open the encrypted content. A public posting makes that key widely available. IDS access rules still apply. A private posting limits who receives it. Archive handles the same ciphertext hashes in either case.

The [assigned IDS](../docs/services/identity.md) answers fresh item requests. The reader verifies the owner's signature, IDS acceptance and complete payload. For Archive delivery the reader can select X as its supplier. X handles acquisition and resale. Direct IDS streams, local drafts and the host's private storage stay outside this path. Two applications can reuse the same published library by referring to the same encrypted representation. Independent encryption of identical input can produce different hashes.

| Actor | Decision or evidence |
| --- | --- |
| Customer | Select X, approve disclosure and accept X's delivery terms |
| Archive X | Decide whether to buy, where to buy, what to keep, where to advertise and what to charge |
| Archive Y | Quote X and supply verified holdings under its own terms |
| Directory | Return signed, expiring availability records for a lookup key |
| IRS | Resolve the recognized service identity, registered profile and connection methods |

X can run on a personal machine, at a cooperative or at an ISP. Upstream orders, circuits, advertisements and payouts use X's service identity. Jo's order and identity stay between Jo and X. The reader keeps the IDS address and decryption keys local to the resource read. X receives only the information needed for block delivery.

## Starting point

The [operator commands](../docs/applications/tn-node.md#offer-a-cached-block) already combined concurrent fills for one hash, bought as the Archive, advertised holdings and withdrew listings on eviction. The [block market scenarios](../features/services/block_market.feature) exercise those commands. The operator named the hash and upstream, and the [market](../services/archive/src/market.rs) quoted only local stock. The [standing policy](../docs/applications/tn-node.md#buy-missing-blocks) lets customer demand trigger that work.

## Work in order

### 1. Serve a miss from a known supplier

- [x] Start separate X and Y operator homes with independent credentials and no IDS assignments. Give only X access to Y. Use the [outside SDK client](../tests/architecture/consumer/) and two admitted customers. Begin with zero-price terms, one known upstream and no record Directory. Keep the IRS running for service resolution.
- [x] Select X through the [SDK supplier pool](../crates/trust-archive-client/src/pool.rs) even when the IDS link names Y. Confirm the customer contacts only X for blocks. Leave direct purchases available by explicit choice. A failed request to X must never silently disclose the customer to Y.
- [x] Move the reusable work behind [the explicit cache command](../tools/tn-node/src/standalone.rs) into the Archive operator's request path. Keep storage decisions in the [market](../services/archive/src/market.rs), network calls outside journal locks and provider implementations outside the SDK.
- [x] Preserve the distinction between stock and a delivery offer. `Have` reports verified local inventory. A quote may cover a block X can obtain under policy. Only an accepted order can trigger demand-driven acquisition. An upstream request must select available stock only, including if the block disappears after quotation. Test X and Y configured to ask each other with neither holding the block.
- [x] Combine concurrent misses by ciphertext hash. Persist the selected quote and order before dispatch. Check length and hash before publishing or serving bytes. Keep each buyer's order separate. If one buyer cancels, finish the other buyer's delivery. Bound queued work, concurrency, bytes and deadlines.
- [x] Specify the quote and fetch behavior in the [contracts](../crates/trust-archive-contracts/src/market.rs) and [profile catalog](../crates/trust-protocol/src/profiles.rs). Version changed semantics under [ADR 0003](../docs/decisions/0003-authorization-intent.md). Update SDK, operators, Rust and Python hosts, signed vectors and guides together under [ADR 0006](../docs/decisions/0006-pre-release-compatibility.md).

**Check** — run the first working result. Confirm Y sees X alone. Refuse a quote, repeat a presence check, lose a reply and restart X. Inspect both journals for duplicate orders, unexpected traffic and charges. A corrupt reply must yield no usable holding.

### 2. Let inventory find its next buyer

- [x] Give X a standing operator policy for eligible acquisitions, upstreams, directories, storage quota, expiry, upload rate, transfer budget and disclosure. Start disabled. Make automatic participation a single operator choice. Keep application names, MIME types, persona keys and sandbox scans out of policy.
- [x] After a verified acquisition, retain and advertise eligible inventory using [per-hash records](../docs/services/archive.md#reading-encrypted-blocks). Renew while available. On eviction, expiry or corruption, stop offering unavailable bytes and withdraw listings. Persist failed updates for retry. Protect active reads and paid commitments independently.
- [x] Have Z discover X through [Directory](../docs/services/record-directory.md), resolve X through the IRS and check stock and terms directly. Prefer suppliers by coverage, delivered cost, observed latency and reliability within fixed lookup and spending limits. Recover from stale advertisements, incomplete results and disappearing suppliers. Allow known suppliers when Directory is unavailable.

**Check** — run Jo's fifteen-second example with Y offline after the first play. Give Z no preset route to X. Stop X after Z's purchase and repeat from Z. Confirm that the unrequested tail never entered either cache. Repeat with automatic participation disabled and with one block evicted. A missing block must identify the uncovered hash.

### 3. Compare groups of 32 and 64 blocks

One bit per position lets a supplier describe partial coverage. For 64 stored blocks of 256 KiB, eight mask bytes describe up to 16 MiB of ciphertext. With the 4 KiB layout the same mask covers 256 KiB. Prices, verification, retries and purchases remain per block.

For example, X holds positions 0–3 and Y holds 2–5. The buyer needs 1, 3 and 5. It can ask X for 1 and 3 and Y for 5. If X loses 3, Y can supply it. Neither Archive has to fetch the other 58 positions to participate.

- [x] Compare per-hash discovery with fixed groups of 32 and 64 consecutive data addresses in each authenticated CAS stream. Start at position zero, preserve repeated addresses and include the actual count of the last group. Use a versioned domain, group width, count and ordered raw hashes to derive the group ID. Specify byte order and bit numbering with independent vectors.
- [x] Retrieve the root and index pages by ordinary hash. The [CAS reader](../crates/trust-cas/src/read.rs) can derive group membership from authenticated addresses. Test passing an optional ordered hash list once to the selected Archive through the generic block interface. Never send the index key. Allow plain hash requests when disclosing neighboring hashes is undesirable.
- [x] Have X recompute the group ID and mark only verified positions it actually supplies. Limit accepted descriptions per customer and per hash. Test a caller submitting thousands of overlapping groups for one block. A description alone must trigger no purchases, inventory disclosures or unbounded publication work.
- [x] Publish one signed Directory value per supplier and group with its coverage mask and offer reference. Use the record's existing network, publisher, revision and expiry. Keep the hash list out of Directory. Sixty-four raw hashes alone consume its entire 2,048-byte value limit. Batch changes, bound staleness, expire by the earliest advertised holding and withdraw empty masks.
- [x] Intersect needed positions with available masks. Fetch only missing hashes, verify each and preserve logical order. Reject invalid lengths, out-of-range bits and mismatched group descriptions. Treat stale or dishonest masks as failed leads. Keep read-ahead bounded independently of group size.

**Check** — split a group across three suppliers with overlap. Include a page boundary, repeated hash, short last group and a seek into the middle. Remove the only copy of one position. Measure the cost of discovering the gap and resuming after its return. Compare a second mask with one bit per *complete group* and finer masks for partial groups only if the first measurements justify it.

### 4. Buy and sell on independent accounts

- [x] Connect [paid custody and delivery evidence](../docs/architecture/paid-cas-swarm.md) to the operator's purchase path. The current personal Archive client accepts zero-price quotes. Exercise paid orders separately before enabling automatic spending. Give X its own maximum price, durable aggregate budget, expiry and payout rules.
- [x] Reserve X's funds before concurrent dispatch. Reconcile an uncertain order before spending again. Verify dispatch, acknowledgment and posting separately on each leg. Apply [typed approvals](../docs/decisions/0037-custody-signing.md) to the correct payer. A customer never underwrites X's speculative purchases.

**Check** — X buys one block for 3 credits and sells it twice for 2 each. Expect one upstream charge, two independent downstream charges and a gross margin of 1 before operating costs. Repeat with one cancelled sale, exhausted funds, a lost posting reply and restart. Confirm the loss falls on X and no obligation settles twice.

### 5. Measure distribution through ordinary use

- [x] Publish an application package, a shared library referenced by two applications and a recording as ordinary encrypted IDS resources. Exercise public links and a restricted reader. Use the same block path for all three. Verify the signed artifacts without requiring a new execution or library-loading interface.
- [x] Compare a single origin, per-hash caches and grouped caches under identical demand. Use 1, 10 and 100 independent cold readers, distinguish shared from separate Archives and include simultaneous starts. Extend to 1,000 readers if practical. Repeat with the original Archive offline, the Directory unavailable and one partial supplier lost.
- [x] Record origin bytes, total bytes across all hops, upstream fills per hash, duplicate purchases, cache hits, time to first verified byte, completion time, peak storage, lookup and advertisement bytes, signatures, failed attempts and balances per operator. Count the cost of group descriptions and extra index reads. Test more than 64 suppliers for a popular key against the Directory's current slot limit.
- [x] Publish the driver and raw results under [experiments/storage](../experiments/storage/) and compare with the [existing measurements](../docs/experiments/block-market.md). Choose a grouping policy from measured savings, latency and disclosure. Keep single-hash discovery for workloads where grouping loses.

The [load comparison](../docs/experiments/block-market.md#distribution-through-ordinary-reads) covers 1, 10 and 100 readers, with a [separate slot trial](../docs/experiments/block-market.md#more-suppliers-than-directory-slots) and [signed resource recovery](../features/services/archive_resources.feature). The shared service admits at most 128 simultaneous circuits.

**Done when** — an independent reader obtains the original signed bytes through a newly participating Archive after the first supplier and first reader leave. A warm Archive serves another customer with zero upstream payload. The operator can account for every purchase, sale and retained obligation. Losing every supplier produces an explicit availability failure. Losing the assigned IDS still prevents a fresh item read.

## Verification and limits

Add executable scenarios under `features/services/` with each step. Cover independent implementations and the outside consumer. Run the [offline launcher](../tests/sandbox/README.md) from the repository root, adding the new feature and experiment paths as they land.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/agent-market.py experiments/storage/archive-groups.py experiments/storage/archive-popularity.py experiments/storage/archive-distribution.py
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_resources.feature features/services/archive_distribution.feature features/services/archive_popularity.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_groups.feature features/services/block_market.feature features/services/record_directory.feature features/services/item_data.feature
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_trade.feature features/services/archive_interop.feature features/services/cas_swarm.feature features/applications/paid_media.feature
"$HOME/.local/bin/tn-ipc-test" architecture
"$HOME/.local/bin/tn-ipc-test" workspace
```

Use separate processes and homes on [local IPC](../docs/architecture/transport.md). Inspect what each operator actually observes. X knows its customers. Timing, payment and hash correlations remain possible. Defer Tor, I2P and any mixing network to separate transport work. Keep app execution, dependency loading and personal IDS storage independent of this plan.
