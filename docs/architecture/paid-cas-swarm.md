# Paid CAS swarm implementation plan

These milestones record the design targets for the storage trial. For current commands and behavior, use the [swarm walkthrough](cas-swarm-walkthrough.md).

Mira publishes a 32 MiB file and funds a retention period. Three households offer disk at their own prices. Each accepts a different inventory, with overlapping copies of selected blocks. The publisher goes offline. Jo knows the private share and one reachable tracker peer. She discovers the participants, downloads different blocks from two of them concurrently, and verifies the reconstructed file. A fourth household later keeps a few ciphertext blocks and can serve them to the next reader. At settlement, a host that kept its storage commitment through a quiet period receives its installment, and hosts that served acknowledged bytes receive their delivery fees.

At the beginning of the trial, the original Rust archive packaged the entire file in memory, used one encrypted JSON manifest with 64 KiB chunks, and capped a file at 16 MiB. Kerux playback selects an archive named in its signed offer. The original media statement recorded an accrued fee. The new demonstration must end with credits posted to identified provider accounts and a receipt each provider can verify. Existing shares, signed offers and journals remain readable. [Archive implementation](../../services/archive/src/lib.rs) · [Current recovery and settlement boundaries](../applications/kerux-hardening.md) · [Custodian implementation](../../services/payment/src/lib.rs)

## Milestones and executable specifications

Implement each acceptance case in the Rust Cucumber suite through the same service commands used in the walkthrough. The numerical fixture sizes, peer counts and credit amounts below are proposed lab choices.

### 1. Stream large files through an authenticated index

Implement the Kerux v1 stored-object layout alongside the current archive format. A 4,096- or 262,144-byte stored block holds at most its size minus 45 bytes of payload. Hash the entire encrypted block. Use the inline root when the header, opaque metadata and file fit. Otherwise stream data blocks to storage, spool their ordered addresses, and build the encrypted index from tail to root. A kind 02 root and kind 03 continuations carry a byte stream in which even a 32-byte address can cross a page boundary. Only a holder of the share needs the key. Publish the root after the referenced inventory has been accepted. Support kind 04 composite roots so a publisher can concatenate existing shares without downloading their payloads. [Indexed file layout](../../capabilities/content-addressing/src/lib.rs) · [Block encoding and test vectors](../../capabilities/content-addressing/src/block.rs)

- **Given** the published empty-inline and repeated-child composite vectors, **when** Rust opens them, **then** stored addresses, plaintext and cross-child ranges match the vectors.
- **Given** a file above 16 MiB and a fixture forcing multiple index pages, **when** the client streams a full read and a cross-block range, **then** both match the source, and the range fetches only necessary index pages and intersecting data blocks. Check truncation, wrong hashes, inconsistent length, repeated index pages and resource bounds. Repeated *data* references retain their logical positions.
- **Given** 32 MiB and 256 MiB generated inputs, **when** publishing and reading into a sink, **then** record peak memory, temporary index storage and fetched block counts. Keep the payload out of whole-file buffers. Run the original file and media suites against their original format.

### 2. Let independent participants offer and accept custody

Introduce a participant command that can register a new operator with its own wallet, endpoint, provider journal, capacity, payout designation and prices after the lab has started. Use independently runnable provider processes. Let a provider accept or decline an exact subset of encrypted blocks under signed retention terms. Verify and persist each block before acknowledging it. Sign a receipt over the sorted distinct inventory, count and stored bytes. Count shared physical bytes once on disk and track live agreements separately so ending one agreement cannot delete another customer's retained block. [Storage agreements and inventory](../../capabilities/custody/src/lib.rs)

- **Given** three independently configured providers and no full replica, **when** Mira places redundant index pages and distributes the payload, **then** their signed receipts together cover the edition, each stays within capacity and none needs the file secret.
- **Given** a crash after a block is stored but before the receipt arrives, **when** the publisher retries or two publishers compete for the last space, **then** each accepted obligation appears once, available capacity stays nonnegative and a partial upload never appears as a ready release.

### 3. Form a DHT tracker and locate a particular block

Run tracker peers on participant nodes. Bootstrap through a known peer and route bounded lookups between neighbors using XOR distance between keys and node IDs. Keep peer routing state and lease journals local to each operator. Place signed, expiring release advertisements near the root key. Readers obtain a bounded shortlist and use authenticated, batched `Have` queries for exact block presence. Add an explicit opt-in block advertisement keyed by a domain-separated hash of the ciphertext address for caches that know only isolated blocks. Batch registration and measure the extra writes per useful discovery. A peer can restrict disclosure of its inventory. Neither lookup path publishes decryption keys. [Tracker service](../../services/tracking/src/lib.rs) · [Root and block lookups](../../capabilities/swarm/src/tracker.rs)

- **Given** a reader that knows only its share and one bootstrap peer, **when** it looks up a root and asks which nodes have a specified block, **then** a multi-hop trace reaches the responsible neighborhood and returns verifiable provider candidates. A block-only cache is discoverable by its ciphertext address without first knowing the release.
- **Given** renewal, withdrawal, a stale replica and an unavailable home peer, **when** the reader looks up the block, **then** bounded neighbor queries can return unexpired signed leases, preserve their original expiry and converge after recovery. A delayed older revision cannot resurrect a withdrawn lease. Track hops, announcements, cache misses and `Have` traffic.

### 4. Fetch in parallel and turn a reader into a provider

The reader schedules verified blocks across independent authenticated circuits. Check the selected provider, signed offer, local delivery grant and the viewer's remaining total fee ceiling before dispatch. Allocate disjoint portions of that ceiling to concurrent requests. Persist pending orders, verified blocks and receipts for restart. A participating reader may explicitly offer the ciphertext it retained and set its own price. Key issuance stays with the existing access service. [Household requests](../../capabilities/swarm/src/service.rs) · [Existing retry and cost semantics](../applications/kerux-hardening.md)

- **Given** partial inventories at different prices, **when** a provider disappears between `Have` and `Get`, **then** complete the same file from consenting peers within the authorized total, or stop with the verified ranges and unspent balance visible. A bad block produces no acknowledgment. An ambiguous paid retry requires an explicit spending decision.
- **Given** a reader that has verified a subset, **when** it opts in as a provider and receives a delivery grant, **then** a second reader discovers it and retrieves a verified block. A tracker listing by itself confers no delivery authority.

### 5. Pay for retained capacity and verified delivery

Use two funded obligations. The publisher reserves retention credits against an accepted inventory, term, installment schedule, audit allowance and named authority for findings. The viewer reserves delivery credits against bounded provider offers. The clearer verifies the signed evidence and calculates integer amounts. The custodian posts each eligible obligation once to its designated account. Use the existing reservation, hold, posting and refund primitives where their invariants fit. Retention installments need identities at the agreement/provider/period level. Delivery filings need identities at the order/provider/position level. Reserve the funds before incurring the obligation. [Prepaid retention](../../capabilities/swarm/src/retention.rs) · [Delivery evidence](../../capabilities/swarm/src/delivery.rs) · [Paid recovery trial](../../experiments/storage/cas-paid-swarm.feature)

- **Given** a quiet period with an accepted 12-credit installment and qualifying audit evidence, **when** the clearer settles it, **then** the household receives 12 posted lab credits with zero retrievals. Merely advertising spare capacity earns zero. A failed or inconclusive audit follows the agreed hold and resolution terms for that installment.
- **Given** two hosts delivering under separate prices, **when** clearing matches their dispatches with viewer acknowledgments, **then** only the matching positions earn delivery fees. Replaying evidence, losing a posting reply or restarting the custodian preserves the same posting and balances. Audit traffic earns no retrieval fee. Reconcile reserved, posted, held and released credits to the original funding.

### 6. Prove the complete swarm through the file-sharing application

Expose the workflow through the Rust CLI. Provision separate state directories and wallets, place shares, seed blocks, join tracker peers, fetch ranges, resume a transfer and print signed provider statements. Keep signed root/index compatibility and existing Kerux playback under regression. Record the reproducible commands, expected results and measured discovery, transfer and custody costs.

- **Given** the 32 MiB release, three partial providers, at least three tracker peers and a later reader-provider, **when** the publisher exits, a tracker goes offline and a provider drops out during download, **then** the remaining replicas cover the file, two providers serve distinct verified blocks, and the full output and a selected range match the source. Removing the final copy of a required block must identify the missing address and leave the verified prefix usable.
- **Given** the completed run, **when** the services restart from their journals, **then** discovery honors lease expiry, the reader recovers progress, and signed custodian receipts reconcile to the posted balances for each household. Compare the same read against one provider and report bytes, throughput, lookup fan-out, duplicate work and total paid.

## Authority and implementation order

The publisher owns the edition and chooses storage contracts. Each provider owns its capacity and delivery decisions. Each tracker decides which leases to admit and relay. The reader chooses offers and controls its spending cap. Clearing determines what the evidence earns under the agreement. The custodian controls funds. In CQRS terms, candidate lists, block availability, capacity and earnings are rebuildable read models. Commands that accept custody, expend delivery allowance or move funds enforce their own invariants under the owning event stream's lock.

Build the indexed object first so every later experiment uses the same stable addresses. Add partial custody before advertising it, then route real lookups before scheduling parallel transfers. Exercise funded settlement before calling a node paid. The final walkthrough must work with the publisher offline and with no shared provider database. The settlement unit for this reference goal is locally issued lab credit.

The six milestones now have a Rust implementation, executable service scenarios and a measured publisher-offline recovery trial. [Paid swarm walkthrough and verification commands](cas-swarm-walkthrough.md#paid-recovery-with-the-publisher-offline)
