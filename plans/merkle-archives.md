# Publish and distribute Merkle archives

**Proposed · 16 December 2026** · [Publishing](../docs/trust-internet-publishing.md) · [Trust Internet design](../docs/trust-internet-design.md) · [Archive distribution](archive-distribution.md) · [Tracker measurements](../docs/experiments/archive-trackers.md)

Mira publishes a recording and pays for one durable copy. Jo watches a minute through Archive X. X can identify the parts it holds, offer that minute to Lee and quote a price for the rest without learning the title or receiving a decryption key. Years later, when every cache has evicted the recording, a new reader can still retrieve it from the contracted seed.

Make the archive the unit of discovery, inventory and commercial agreement. Keep independently verifiable blocks as the units of storage, reuse and transfer. Anyone with a manifest can follow its references. The publisher decides where to distribute it and who receives the keys.

**First working result** — publish 4,096 encrypted data blocks through the IDS. Give an independent SDK reader an authorized edition and one known, zero-price Archive. Withhold the first data branch. Seek to zero-based block 3,500 and verify the requested bytes after fetching exactly three distinct objects from a cold cache. A full read must identify the missing branch. Restore it and verify the complete signed payload. Start without a tracker, a second seller or a payment service.

## What each participant can establish

| Object | What it establishes | Who decides |
| --- | --- | --- |
| Signed publication | Publisher, stable item, revision, previous edition where applicable, logical byte commitment and pinned manifest root | The publisher signs. The assigned IDS accepts revisions and answers fresh reads. |
| Manifest | Ordered ciphertext membership, layout and child spans under a 32-byte root | Any holder can traverse and check it. A publisher can reuse an existing root. |
| Protected key material | Which ciphertext the recipient can open | The key holder authorizes release separately from discovery and delivery. |
| Supplier advertisement | Expiring claim about manifest and data availability under an offer | Each Archive advertises its own verified holdings in approved tracker contexts. |
| Delivery or retention order | What a buyer agrees to pay for, the limits and the evidence required | Each buyer and seller agrees independently, including on upstream purchases. |

## Work in order

### 1. Define what an edition pins

- [ ] Record the proposed boundaries in an ADR before changing contracts. Reconcile [share ownership](../docs/decisions/0031-stream-shares.md), [IDS delivery](../docs/decisions/0032-ids-stream-references.md), [group disclosure](../docs/decisions/0040-archive-group-disclosure.md) and [tracker scope](../docs/decisions/0042-archive-trackers.md). Link any superseded decisions on acceptance. Follow the [pre-release rule](../docs/decisions/0006-pre-release-compatibility.md) for changed formats.
- [ ] Specify a versioned publication that signs both the [logical payload length and SHA-256](../crates/trust-protocol/src/resources/data.rs) and the manifest format and root. Commit to the exact submitted bytes, including sealed bytes for a private item. Keep the supplier, endpoint, tracker, price and leases outside the signature. Preserve ordinary direct IDS streams and an opaque delivery option for private relationships.
- [ ] Make the consequence explicit. A new supplier can serve the same pinned root. Repacking or re-encrypting into a different root needs a new publisher commitment. A saved signed edition and its keys suffice to verify available bytes offline. Following a [stable name](../docs/decisions/0011-resource-links.md) for the current edition still requires fresh resolution and authorization.
- [ ] Separate manifest distribution, tracker disclosure, peer admission, key release and spending. A public format need not appear in a public directory. Explain that obtaining a root can disclose the entire graph, approximate size, ordering and reused ciphertext. A hash alone supplies no reverse lookup of every containing archive.

**Check** — move the publication to another IDS, change the tracker and replace the supplier without changing the edition. Substitute another root for the same logical bytes and require rejection. Verify that an admitted cache can serve ciphertext while lacking the means to open it.

### 2. Build the public tree and prove the seek

Start in the [CAS codec](../crates/trust-cas/src/lib.rs) with injected object I/O. The current codec can place small plaintext payloads inside encrypted roots and child keys inside encrypted composites. Define new public node encodings. Removing encryption from the existing pages would expose both.

- [ ] Specify canonical bytes, format and node tags, hash inputs, integer widths and order, child count, ordered references, subtree spans and block mode. Keep SHA-256 addresses over stored bytes. Make a manifest distinguishable from a ciphertext leaf. Keep titles, access rules, inline content, keys and protected metadata outside public nodes. Define how the authorized reader obtains the exact logical length and the key for each encrypted stream.
- [ ] Start with up to 64 children per node. Pack consecutive leaves from the left, fill each level in order and define the final short branch, minimal height, empty stream and one-block stream. Keep even a tiny payload encrypted. Support both existing stored block sizes. Derive offsets from usable payload capacity and authenticated spans, accounting for encryption overhead and the short final block.
- [ ] Stream construction with bounded memory. In the [range reader](../crates/trust-cas/src/read.rs), authenticate each fetched node against its parent before following references. Bound depth, fanout, decoded bytes, expanded positions, I/O and temporary storage. Check arithmetic, reject malformed spans and cycles, and allow repeated references at distinct positions.
- [ ] Publish independent byte and signature vectors. Cover 0, 1, 63, 64, 65, 4,095, 4,096 and 4,097 data positions, repeated hashes, boundary seeks, truncation, reordered children, wrong keys and corrupted branches. Run the first working result through the [outside consumer](../tests/architecture/consumer/src/main.rs).

For the 4,096-block fixture, the root names 64 pages of 64 hashes. Position 3,500 is page 54, entry 44. Fetch the root, page 54 and the ciphertext leaf. Verify the path and authenticated decryption. Keep whole-item verification false for a range. A full read must also match the publisher's length and digest.

### 3. Let Archives manage inventory by root

- [ ] Extend the [Archive contract](../crates/trust-archive-contracts/src/market.rs), [SDK pool](../crates/trust-archive-client/src/pool.rs) and [market](../services/archive/src/market.rs) to retrieve manifest nodes by hash, query coverage and request bounded ranges by root. An Archive can traverse the public path itself. The reader independently verifies it. Require no reader-supplied ordered address descriptions for this format.
- [ ] Build local membership from verified paths. Index the roots and positions a physical holding serves. A hash may satisfy several positions or editions. Reuse stored bytes and concurrent fills while keeping publication eligibility, terms and retention deadlines separate. Bound indexing work for unsolicited roots. A manifest request or stock inquiry cannot authorize a purchase.
- [ ] Distinguish possession of the root, possession of all manifest nodes and coverage of the encrypted data. Allow a supplier with only a verified branch to serve it. Let a buyer obtain missing manifest nodes from another supplier. Reserve a claim of complete archive availability for a locally verifiable traversal through every required node and leaf.
- [ ] Reconstruct coverage after restart. On corruption, eviction or expiry, clear all affected claims and propagate the change to ancestors. Protect shared objects while any paid obligation still requires them. Account for physical storage once and track each independent obligation.

**Check** — X buys only the opening. Z gets the remaining manifest path from Y and the opening from X. Stop Y and show exactly which ranges remain readable. Repeat with a missing intermediate node, intact data leaves and no cached path at Z. Never infer membership from an unauthenticated list.

### 4. Replace separate index advertisements with one root offer

- [ ] Derive a versioned, [tracker-scoped key](../docs/services/record-directory.md#local-tracking) from the archive root. Publish one signed, expiring record per supplier, root and active destination. Bind the coverage format, manifest availability flags, root masks and offer reference. Keep child hashes and detailed masks off the tracker. A supplier with all manifest nodes and no data can still help a cold reader.
- [ ] Start with two low-bit-first 64-bit masks per node. Bit `i` refers to actual child `i`. Presence means at least one verified data position below that child. Completeness requires every data position and the manifest path needed to serve it. At a data leaf the two bits agree. Clear unused bits. Reject impossible combinations. Unknown descendants cannot establish completeness. Define empty archives separately.
- [ ] On partial coverage, ask the supplier directly for a bounded child mask identified by root and authenticated path. Descend only into branches needed for the request. Check replies against the pinned layout and current offer. Prefer complete branches among equivalent offers. Recheck exact stock and terms before purchase. Try another supplier on a shortfall. Report the missing node or block if none remains.
- [ ] Reuse [coalesced discovery](../tools/tn-node/src/discovery.rs), [publisher journals](../tools/tn-node/src/listings.rs) and [circuit breakers](../tools/tn-node/src/breaker.rs). Coalesce local changes. Sign again when the advertised value changes or renewal is due. Withdraw the last useful claim. Keep known suppliers and individual hash retrieval available. Never expand disclosure after a denial.

**Check** — start Z with only the approved root, tracker context and no supplier preset. Stop the original seed and Jo. Overload the primary and first fallback. Begin with an empty second fallback. Show the gap, then recover the root, a distant branch and the exact signed bytes using X's renewal alone. Count every tracker request. Recover in both orders without a retry burst or idle mirror traffic. Lose an acknowledgment, restart X and evict a branch during failover. Repeat with identical ciphertext under two independent tracker policies.

### 5. Reuse subarchives across editions

- [ ] Extend the tree into a directed acyclic graph by allowing independently addressable subarchives. Specify ordered concatenation and distinguish it from a bundle of separately selectable dependencies. Keep a curator's references to other publications in the signed IDS document. Listing someone's film creates no obligation to retain it.
- [ ] Keep child keys and exact private boundaries in protected, root-bound reader material. Test separately authorized children, missing keys, repeated children and nested seeks. An application dependency confers no [execution authority](../docs/decisions/0030-local-application-authority.md).
- [ ] Publish two editions sharing a library and a recording with one fixed-size correction. Deliberately reuse unchanged ciphertext and authorized key material. Compare with fresh encryption and an insertion that shifts block boundaries. Record changed nodes, new physical bytes, transfer savings and linkability. Require fresh encryption where a former key holder must be excluded from new content.

**Check** — install two applications that pin the same library. Fetch its bytes once. Remove one application and verify the other's library and retention agreement survive. Keep both old and new recording editions readable by their respective authorized readers.

### 6. Sell delivery and durability separately

- [ ] Let the publishing IDS arrange one complete seed under an explicit retention agreement, locally or with an independent Archive. Show the publisher what is covered, until when and at what cost. Verify the retained graph before promising availability. Keep ordinary publication and observed availability distinct. Exercise expiry, renewal, loss, repair and provider replacement. Reconcile [offline operator recovery](../docs/decisions/0038-operator-payload-recovery.md) with restoring the exact pinned root.
- [ ] Compare existing per-block purchases with a bounded range order and a whole-archive order. Specify prices for manifest traffic, data, shared blocks and partial fulfillment. Bind quotes and evidence to the buyer, seller, root, requested positions, ceiling and deadline. Settle only verified delivery under agreed terms. Preserve [independent upstream budgets](../docs/decisions/0039-archive-intermediaries.md) and [idempotent payment evidence](../docs/decisions/0041-archive-payment-evidence.md). Record changes to settlement rules in an ADR before changing those contracts.
- [ ] Exercise a household offering verified cached ranges for free, a reseller buying on demand and a durable seed. Make serving, announcing, paid acquisition and speculative completion separate operator choices. Keep publisher compensation and access purchases independent of delivery fees.

**Check** — interrupt a paid range, retry through a restart and reconcile both parties' journals. Prove no duplicate charges and no spending from a lookup. Simulate seven quiet years with controlled time, agreed renewals and all opportunistic copies gone. A new reader must obtain the complete edition from the seed. Repeat after the retention term lapses and surface the loss of availability.

## Decide from measurements

Extend the [storage experiments](../experiments/storage/) and publish raw samples, repeatable commands and results by operator under [experiments](../docs/experiments/). Use identical encrypted leaves and request traces when comparing layouts. Separate deterministic replay from live IPC. Include failed reads and the cost of keeping an unread publication available.

| Question | Comparison and measurements |
| --- | --- |
| What does the tree cost? | Compare the encrypted sequential index, a flat public hash list and a 64-way tree. Measure construction, stored bytes, cold and warm first byte, seek, full read, cache use and peak memory. Include small and large block modes. |
| Which mask earns its bytes? | Compare exact groups, single 64, double 32, double 64 and recursive child masks. Count tracker and direct calls, false positives, stale leads, signatures, withdrawals, bytes per successful read and per idle hour. Include one dense seller, sparse sellers, a rare tail and progressive eviction. |
| Where does the tree waste bits? | Test 65 and 4,097 leaves as well as full levels. In a left-packed 64-way tree, 4,097 leaves put 4,096 under one root child and one under another. Compare the extra descent with balanced branches or the existing equal-range masks. |
| Does one advertisement improve recovery? | Compare the [individual index baseline](../docs/experiments/archive-trackers.md#recovery-on-local-ipc) with one root advertisement. Measure first offer, first usable path, every requested position and full verification separately. Vary 12- and 60-second leases, supplier count, missing manifest pages and one or two overloaded tiers. |
| Who benefits from larger orders? | Run 1, 10 and 100 simultaneous readers through shared and separate Archives. Report median and p95 playback and completion times, IDS and seed traffic, queue peaks, peer work, retries, evidence bytes, reserved credits, final charges and unpaid exposure. |

For 4,096 leaves, a 64-way tree needs 65 manifest nodes, compared with 33 encrypted index blocks in the small-block baseline. Count actual encoded and padded bytes. One advertisement saves recurring coordination work. It does not eliminate the cost of acquiring the manifest. Choose fanout, coverage format, lease and order size from the results. Keep broader replication and automatic purchasing outside the default until they earn their cost.

## Verification and completion

Keep the [SDK boundary](../docs/decisions/0001-workspace.md), service profiles, independent [Python implementation](../interop/archive.py), [signed vectors](../tests/integration/archive_vectors.rs), operator guides and executable scenarios in sync as each part lands. Use separate homes and processes through the [offline launcher](../tests/sandbox/README.md). Start with these existing checks. Add the Merkle scenarios and driver paths as they land.

```sh
cargo test --locked --offline -p trust-cas -p trust-archive-contracts
cargo test --locked --offline --test archive_range --test archive_vectors
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/services/item_data.feature features/services/archive_resources.feature features/services/archive_interop.feature
"$ipc" spec features/services/archive_trackers.feature features/services/archive_groups.feature features/services/archive_distribution.feature
"$ipc" spec features/services/block_market.feature features/services/archive_trade.feature features/services/record_directory.feature
"$ipc" experiment experiments/storage/archive-trackers.py
"$ipc" architecture
"$ipc" workspace
```

**Done when** — a publisher can pay for one durable copy, move hosts and publish a revision reusing unchanged subarchives. An independent reader can authenticate a distant seek, switch suppliers, survive two overloaded tracking tiers and verify the exact edition after all caches disappear. The report shows what each participant learned, stored, served and paid, including any interval when the bytes existed but discovery failed.
