# Publish and distribute Merkle archives

**Verified locally · Independent checks pending · 16 December 2026** · [Publishing](../docs/trust-internet-publishing.md) · [Trust Internet design](../docs/trust-internet-design.md) · [Archive distribution](archive-distribution.md) · [Tracker measurements](../docs/experiments/archive-trackers.md)

Mira publishes a recording and pays for one durable copy. Jo watches a minute through Archive X. X can identify the parts it holds, offer that minute to Lee and quote a price for the rest without learning the title or receiving a decryption key. Years later, when every cache has evicted the recording, a new reader can still retrieve it from the contracted seed.

Make the archive the unit of discovery, inventory and commercial agreement. Keep independently verifiable blocks as the units of storage, reuse and transfer. Anyone with a manifest can follow its references. The publisher decides where to distribute it and who receives the keys.

**First working result** — publish 4,096 encrypted data blocks through the IDS. Give an independent SDK reader an authorized edition and one known, zero-price Archive. Withhold the first data branch. Seek to zero-based block 3,500 and verify the requested bytes after fetching exactly three distinct objects from a cold cache. A full read must identify the missing branch. Restore it and verify the complete signed payload. Start without a tracker, a second seller or a payment service.

**Final trial** — [publish an application and change providers](#10-measure-the-cost-of-exit). Measure what it costs one developer to reach 1,000 simulated users, receive voluntary support and bring an existing audience along to the next release.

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

[ADR 0043](../docs/decisions/0043-merkle-editions.md) · [Wire format](../docs/protocols/merkle-archives.md) · [Provider move and partial inventory](../features/services/merkle_editions.feature)

- [x] Record the proposed boundaries in an ADR before changing contracts. Reconcile [share ownership](../docs/decisions/0031-stream-shares.md), [IDS delivery](../docs/decisions/0032-ids-stream-references.md), [group disclosure](../docs/decisions/0040-archive-group-disclosure.md) and [tracker scope](../docs/decisions/0042-archive-trackers.md). Link any superseded decisions on acceptance. Follow the [pre-release rule](../docs/decisions/0006-pre-release-compatibility.md) for changed formats.
- [x] Specify a versioned publication that signs both the [logical payload length and SHA-256](../crates/trust-protocol/src/resources/data.rs) and the manifest format and root. Commit to the exact submitted bytes, including sealed bytes for a private item. Keep the supplier, endpoint, tracker, price and leases outside the signature. Preserve ordinary direct IDS streams and an opaque delivery option for private relationships.
- [x] Make the consequence explicit. A new supplier can serve the same pinned root. Repacking or re-encrypting into a different root needs a new publisher commitment. A saved signed edition and its keys suffice to verify available bytes offline. Following a [stable name](../docs/decisions/0011-resource-links.md) for the current edition still requires fresh resolution and authorization.
- [x] Separate manifest distribution, tracker disclosure, peer admission, key release and spending. A public format need not appear in a public directory. Explain that obtaining a root can disclose the entire graph, approximate size, ordering and reused ciphertext. A hash alone supplies no reverse lookup of every containing archive.

**Check** — move the publication to another IDS, change the tracker and replace the supplier without changing the edition. Substitute another root for the same logical bytes and require rejection. Verify that an admitted cache can serve ciphertext while lacking the means to open it.

### 2. Build the public tree and prove the seek

[Outside reader](../tests/architecture/consumer/src/merkle.rs) · [4,096-block scenario](../features/services/item_data.feature) · [Python vectors](../interop/merkle.py)

Start in the [CAS codec](../crates/trust-cas/src/lib.rs) with injected object I/O. The current codec can place small plaintext payloads inside encrypted roots and child keys inside encrypted composites. Define new public node encodings. Removing encryption from the existing pages would expose both.

- [x] Specify canonical bytes, format and node tags, hash inputs, integer widths and order, child count, ordered references, subtree spans and block mode. Keep SHA-256 addresses over stored bytes. Make a manifest distinguishable from a ciphertext leaf. Keep titles, access rules, inline content, keys and protected metadata outside public nodes. Define how the authorized reader obtains the exact logical length and the key for each encrypted stream.
- [x] Start with up to 64 children per node. Pack consecutive leaves from the left, fill each level in order and define the final short branch, minimal height, empty stream and one-block stream. Keep even a tiny payload encrypted. Support both existing stored block sizes. Derive offsets from usable payload capacity and authenticated spans, accounting for encryption overhead and the short final block.
- [x] Stream construction with bounded memory. In the [range reader](../crates/trust-cas/src/read.rs), authenticate each fetched node against its parent before following references. Bound depth, fanout, decoded bytes, expanded positions, I/O and temporary storage. Check arithmetic, reject malformed spans and cycles, and allow repeated references at distinct positions.
- [x] Publish independent byte and signature vectors. Cover 0, 1, 63, 64, 65, 4,095, 4,096 and 4,097 data positions, repeated hashes, boundary seeks, truncation, reordered children, wrong keys and corrupted branches. Run the first working result through the [outside consumer](../tests/architecture/consumer/src/main.rs).

For the 4,096-block fixture, the root names 64 pages of 64 hashes. Position 3,500 is page 54, entry 44. Fetch the root, page 54 and the ciphertext leaf. Verify the path and authenticated decryption. Keep whole-item verification false for a range. A full read must also match the publisher's length and digest.

### 3. Let Archives manage inventory by root

[Stock queries and scan limits](../docs/services/archive.md#check-local-merkle-stock) · [IPC driver](../tests/acceptance/block_market/merkle.rs) · [Interoperability](../features/services/archive_interop.feature)

- [x] Extend the [Archive contract](../crates/trust-archive-contracts/src/market.rs), [SDK pool](../crates/trust-archive-client/src/pool.rs) and [market](../services/archive/src/market.rs) to retrieve manifest nodes by hash, query coverage and request bounded ranges by root. An Archive can traverse the public path itself. The reader independently verifies it. Require no reader-supplied ordered address descriptions for this format.
- [x] Build local membership from verified paths. Index the roots and positions a physical holding serves. A hash may satisfy several positions or editions. Reuse stored bytes and concurrent fills while keeping publication eligibility, terms and retention deadlines separate. Bound indexing work for unsolicited roots. A manifest request or stock inquiry cannot authorize a purchase.
- [x] Distinguish possession of the root, possession of all manifest nodes and coverage of the encrypted data. Allow a supplier with only a verified branch to serve it. Let a buyer obtain missing manifest nodes from another supplier. Reserve a claim of complete archive availability for a locally verifiable traversal through every required node and leaf.
- [x] Reconstruct coverage after restart. On corruption, eviction or expiry, clear all affected claims and propagate the change to ancestors. Protect shared objects while any paid obligation still requires them. Account for physical storage once and track each independent obligation.

**Check** — X buys only the opening. Z gets the remaining manifest path from Y and the opening from X. Stop Y and show exactly which ranges remain readable. Repeat with a missing intermediate node, intact data leaves and no cached path at Z. Never infer membership from an unauthenticated list.

### 4. Replace separate index advertisements with one root offer

[Root offer](../docs/services/archive.md#discover-a-pinned-root) · [Recovery scenarios](../features/services/merkle_trackers.feature) · [Measurements](../docs/experiments/merkle-archives.md)

- [x] Derive a versioned, [tracker-scoped key](../docs/services/record-directory.md#local-tracking) from the archive root. Publish one signed, expiring record per supplier, root and active destination. Bind the coverage format, manifest availability flags, root masks and offer reference. Keep child hashes and detailed masks off the tracker. A supplier with all manifest nodes and no data can still help a cold reader.
- [x] Start with two low-bit-first 64-bit masks per node. Bit `i` refers to actual child `i`. Presence means at least one verified data position below that child. Completeness requires every data position and the manifest path needed to serve it. At a data leaf the two bits agree. Clear unused bits. Reject impossible combinations. Unknown descendants cannot establish completeness. Define empty archives separately.
- [x] On partial coverage, ask the supplier directly for a bounded child mask identified by root and authenticated path. Descend only into branches needed for the request. Check replies against the pinned layout and current offer. Prefer complete branches among equivalent offers. Recheck exact stock and terms before purchase. Try another supplier on a shortfall. Report the missing node or block if none remains.
- [x] Reuse [coalesced discovery](../tools/tn-node/src/discovery.rs), [publisher journals](../tools/tn-node/src/listings.rs) and [circuit breakers](../tools/tn-node/src/breaker.rs). Coalesce local changes. Sign again when the advertised value changes or renewal is due. Withdraw the last useful claim. Keep known suppliers and individual hash retrieval available. Never expand disclosure after a denial.

**Check** — start Z with only the approved root, tracker context and no supplier preset. Stop the original seed and Jo. Overload the primary and first fallback. Begin with an empty second fallback. Show the gap, then recover the root, a distant branch and the exact signed bytes using X's renewal alone. Count every tracker request. Recover in both orders without a retry burst or idle mirror traffic. Lose an acknowledgment, restart X and evict a branch during failover. Repeat with identical ciphertext under two independent tracker policies.

### 5. Reuse subarchives across editions

[ADR 0044](../docs/decisions/0044-merkle-subarchives.md) · [Nested reads](../docs/protocols/merkle-archives.md#join-independent-streams) · [Reuse measurements](../docs/experiments/merkle-archives.md#share-a-library-or-correct-a-recording)

- [x] Extend the tree into a directed acyclic graph by allowing independently addressable subarchives. Specify ordered concatenation and distinguish it from a bundle of separately selectable dependencies. Keep a curator's references to other publications in the signed IDS document. Listing someone's film creates no obligation to retain it.
- [x] Keep child keys and exact private boundaries in protected, root-bound reader material. Test separately authorized children, missing keys, repeated children and nested seeks. An application dependency confers no [execution authority](../docs/decisions/0030-local-application-authority.md).
- [x] Publish two editions sharing a library and a recording with one fixed-size correction. Deliberately reuse unchanged ciphertext and authorized key material. Compare with fresh encryption and an insertion that shifts block boundaries. Record changed nodes, new physical bytes, transfer savings and linkability. Require fresh encryption where a former key holder must be excluded from new content.

**Check** — install two applications that pin the same library. Fetch its bytes once. Remove one application and verify the other's library and retention agreement survive. Keep both old and new recording editions readable by their respective authorized readers.

### 6. Sell delivery and durability separately

[ADR 0045](../docs/decisions/0045-archive-graph-orders.md) · [Seed command](../docs/applications/tn-node.md#buy-a-seed-term-from-the-publishing-ids) · [Order scenarios](../features/services/merkle_orders.feature) · [Costs and seven-year trial](../docs/experiments/merkle-archives.md#pay-for-a-seed-or-a-delivery)

- [x] Let the publishing IDS arrange one complete seed under an explicit retention agreement, locally or with an independent Archive. Show the publisher what is covered, until when and at what cost. Verify the retained graph before promising availability. Keep ordinary publication and observed availability distinct. Exercise expiry, renewal, loss, repair and provider replacement. Reconcile [offline operator recovery](../docs/decisions/0038-operator-payload-recovery.md) with restoring the exact pinned root.
- [x] Compare existing per-block purchases with a bounded range order and a whole-archive order. Specify prices for manifest traffic, data, shared blocks and partial fulfillment. Bind quotes and evidence to the buyer, seller, root, requested positions, ceiling and deadline. Settle only verified delivery under agreed terms. Preserve [independent upstream budgets](../docs/decisions/0039-archive-intermediaries.md) and [idempotent payment evidence](../docs/decisions/0041-archive-payment-evidence.md). Record changes to settlement rules in an ADR before changing those contracts.
- [x] Exercise a household offering verified cached ranges for free, a reseller buying on demand and a durable seed. Make serving, announcing, paid acquisition and speculative completion separate operator choices. Keep publisher compensation and access purchases independent of delivery fees.

**Check** — interrupt a paid range, retry through a restart and reconcile both parties' journals. Prove no duplicate charges and no spending from a lookup. Simulate seven quiet years with controlled time, agreed renewals and all opportunistic copies gone. A new reader must obtain the complete edition from the seed. Repeat after the retention term lapses and surface the loss of availability.

### 7. Publish and share a signed application

[Kit](../docs/applications/tn-app.md#inspect-and-install-the-crop-trial) · [Release trial and gate](../docs/experiments/merkle-archives.md#share-an-editor-with-two-readers)

Start Mira with a fresh account and a laptop. Can she publish a photo editor, reach her first user and receive a small contribution through her existing personal network? Run without a developer-operated application server or a mandatory store. Use the [local application trial](local-applications.md#later-experiments) as the starting point.

- [x] Give Mira a sample project, local preview, package inspector and reproducible release instructions. Compare the interface and effective permissions in preview and on the installed host.
- [ ] **TODO when an independent developer is available.** Have them build another app using the [standalone kit](../experiments/local-applications/README.md#export-a-standalone-editor-kit) alone. Record the source, component digest, build dependencies, any assistance and the permissions needed.
- [ ] **TODO when a second host is available.** Run the same approved component on that host. Compare its digest, inputs, effective permissions and results before opening the interface.
- [x] Publish the editor as an ordinary Merkle archive. Pin reusable libraries, assets, documentation and example projects as subarchives. Sign the publisher, app name, exact component digest and length, interface version, state format, actions and requested capabilities. Verify the same component from a direct file and a signed IDS edition above the [inline limit](../docs/services/identity.md#open-a-collection). Reject altered bytes, substituted roots and unsupported interfaces before compilation.
- [x] Run the [three-installation trial](../docs/research/experiments.md#share-a-release-from-a-personal-network). Jo installs from the initial seed, tries the editor on a private photo and agrees to serve the release. Stop Mira's node. Start Lee with an empty cache and a self-contained link carrying the signed edition, public reader material and approved tracker context. Verify Mira's signature against independently trusted publisher evidence. Find Jo through the tracker without a shared directory, prior reader enrollment or a supplied peer address. Compare exact bytes across all three homes. Stop Jo too. Repeat with an empty cache, show pending delivery, then install from the file and reopen offline.
- [x] Let Jo pin version 1.3 and follow Mira's [stable publication name](../docs/decisions/0011-resource-links.md) at the same time. Bring Mira back online and publish 1.4 with a changed component, one additional capability and unchanged assets. Verify the update through the assigned IDS and confirm the original link still selects 1.3. Show the change in permissions and require fresh approval for added privileges. Following alone cannot install or run an update. Reopen 1.3 offline from its saved signed edition, keys and retained bytes.
- [x] Let Jo direct a small [voluntary contribution](../docs/research/experiments.md#separate-support-from-service-charges) to Mira from a personal budget. Verify receipt in test credits. Cancel recurring support and check that future debits stop. Lee never contributes. Switch suppliers and have both install the same public update and reopen old projects offline without payment credentials or a license check. Keep supporter status out of the guest and account for delivery and service fees separately.

**Check** — time the path from account creation to first verified install and first payment. Count decisions, outside accounts, fees and ongoing obligations. Test whether Mira can stay within her existing network allowance at zero extra recurring cost. Report who covers storage, seed capacity and traffic, including when the allowance runs out.

**Release gate** — keep execution restricted to explicitly allowlisted fixtures in the [restricted worker](../docs/decisions/0030-local-application-authority.md). Receipt and signature verification grant no permission to run code. Keep execution restricted if review or isolation fails.

- [ ] **TODO when an independent production reviewer is available.** Before enabling third-party bundles or media, obtain a review against the [safety criteria](local-applications.md#safety-criteria-before-running-third-party-bundles). Record the reviewed build, findings, fixes, evidence from retesting and the release decision alongside the [local results](../docs/experiments/merkle-archives.md#execution-decision).

Record transport reachability separately from large-object retrieval. The [local IPC attachment](../docs/architecture/transport.md) can prove the handoff between processes. Require a separate cross-device run before claiming Internet delivery. Keep the interface private until a second developer builds an app and a second host runs the same component.

### 8. Discover and switch editors through knowledge gardens

[Guide](../docs/applications/tn-app.md#choose-an-editor-and-share-a-result) · [Trials and trace](../docs/experiments/merkle-archives.md#compare-recommendations-and-switch-editors)

Jo starts with a photo and no editor installed. A photographer and a privacy advocate independently recommend Mira's editor. Either [signed directory](../docs/trust-internet-publishing.md#discovery-through-knowledge-gardens) should be enough to find it.

- [x] Let a reader publish a signed, annotated list of application references without hosting the applications. Have one curator pin 1.3 and the other follow Mira's stable name. Show each recommendation path and verify the publisher separately. Distinguish two independent reviews from two links to the same review.
- [x] Browse the directories locally, inspect the signed release and its permissions, then choose a supplier and approve installation separately. A recommendation grants no access, execution or spending authority. Remove one directory and verify that Jo can still follow Mira directly.
- [x] Use the [schema matcher](../crates/trust-protocol/src/profiles.rs) and [action menu](../applications/tn/src/actions.rs). Match the recognized profile definition, permission and required schemas against local app declarations. Keep signed service profiles separate. [Listing handlers](../docs/decisions/0012-action-execution.md) must disclose no photo data and confer no authority.
- [x] Let the host offer a handler for a resource or one compatible resource for an app. Follow the [Files and Viewer example](file-sharing.md#verification) for independent authorization under the selected persona. Exclude [private sandbox files](../docs/decisions/0034-sandbox-storage.md). Support cancellation, standalone launch and a remembered handler preference with fresh item selection.
- [x] Build two independent handlers for [photography/1 Develop](../docs/protocols/service-profiles.md#offer-actions-locally). One takes a manual rectangle and one proposes a centered square. Give each dimensions and the prior recipe. Render a small grayscale preview in the host.
- [x] Keep the exact reviewed revision in the host. Validate the returned rectangle against its bounds and offer to save a linked recipe. Follow the [photo example](../applications/trust-share/src/photo.rs) while keeping its wallet outside the guest. Reject invalid crops and silent source revision changes.
- [x] Have a composer request one image. Select a private IDS original, apply either recipe and approve saving a flattened rendition as a new private IDS item. Let the composer request only that rendition through the IDS. Strip source links and private metadata. Expire handles on close, persona change or release switch. Explain that recipients can keep bytes already delivered.

**Check** — save a recipe with one editor, uninstall it and reopen the same source revision and recipe in the other. Verify an identical preview before editing. Save a new recipe, then reopen both versions. Repeat with cancellation and a changed original during review. Run the [resource scenarios](../features/applications/resource_actions.feature) with both editors and an unchanged composer and renderer. Record each read and write. Extend the common interface only for behavior both editors need.

### 9. Publish prices and reserve live calls for stock and orders

[Guide](../docs/applications/tn-app.md#estimate-with-a-downloaded-price-catalog) · [Measurements](../docs/experiments/merkle-archives.md#price-a-project-offline)

Distribute the [estimator](../docs/research/README.md#how-to-build-an-app) through the same release path. A simulated supplier publishes its common price catalog once for many estimators. Use test credits for paid operations.

- [x] Publish a signed, versioned price catalog as a Merkle archive. Follow it independently of the app. Change one price group and verify that authorized readers reuse unchanged subarchives. Show the supplier, edition and effective dates. Keep the edition used for each estimate so updating the catalog never silently reprices earlier work.
- [x] Edit fields and calculate several estimates offline. Repeat with an expired catalog and show that the prices need confirmation. Compare the supplier's observations for one project and a hundred using the same downloaded catalog. Require zero per-project requests. Keep customer details, quantities and rejected alternatives local during estimation.
- [x] Add a typed live stock request with denied, unavailable, pending, failed and completed outcomes. The host selects a permitted provider and shows the exact part, recipient, price and spending ceiling outside the guest view. Send only the approved inquiry. Return only the agreed result. Declining must leave the local estimate usable.
- [x] Offer a time-limited reservation and a purchase as separately approved operations. Test expiry and cancellation. Bind each approval to the exact request, session, provider, persona and operation. Persist the operation reference in the host before dispatch. Follow the [service retry rules](../docs/protocols/service-profiles.md). Reconcile lost replies without guest state. When status cannot be determined safely, show uncertainty and stop.
- [x] Use the trusted signing flow for writes. Keep [agent custody](../docs/decisions/0013-participant-signing-agent.md), [persona selection](../docs/decisions/0014-personas.md), [item access](../docs/decisions/0025-item-readers.md) and [service enforcement](../docs/decisions/0003-authorization-intent.md) separate. Verify the guest cannot select credentials and that neither a stock check nor a reservation authorizes a purchase.

**Check** — change the live price after an offline estimate. Require review of the new terms. Interrupt dispatch, lose the reply, redraw, restart and replay. Check supplier and buyer journals for at most one reservation and one purchase per approved request and only authorized charges. Repeat with no status operation. Report the simulated supplier's limits separately from any live provider integration.

### 10. Measure the cost of exit

[Replacements and controls](../docs/experiments/merkle-archives.md#leave-a-provider) · [Audience results](../docs/experiments/merkle-archives.md#reconcile-a-thousand-readers)

Run the [provider replacement experiment](../docs/trust-internet-publishing.md#what-to-test) from a reproducible snapshot. Keep the same identities, publications, audience, saved work and payment history. Replace one participant at a time, take the outgoing provider offline after handoff and compare with an unchanged control. Give the seed, reseller and IDS distinct roles even when one operator can perform all three.

| Replace | What must survive |
| --- | --- |
| Publishing IDS | Move the signed collection history through an [agreed cutoff](../docs/decisions/0005-collection-resolution.md#move-one-collection-at-a-time). Re-resolve placement, obtain fresh grants and resume from a fresh snapshot. Existing followers receive the next revision without manually subscribing again. |
| Developer's distribution host | Move the complete seed and verify its replacement before retiring the old copy. Keep the IDS, signed editions and audience unchanged. A cold reader can fetch each retained edition with peers offline. |
| Reader's Archive supplier | Keep the seed in place. Switch sellers mid-download, verify the same root, reuse accepted blocks and reconcile each seller's charges separately. |
| Application handler | Reopen the saved source and editable recipe under fresh authority. Preserve revision history without copying private sandbox files. |
| Curator | Replace the subscribed directory. Keep personal annotations, pins and direct follows. Show which recommendations disappeared and which still have an independent source. |
| Payment agent | Preserve payees, allocation preferences, contribution limits, cancellations and receipts. Reconcile pending payments and balances, retire old authority and approve new authority explicitly. Exercise a billing boundary without a missed or duplicate debit. |

- [x] Run all six replacements. Publish before and after counts of subscriptions, broken references, inaccessible projects, lost history, outstanding obligations and stranded balances. Record downtime, elapsed time, fresh approvals, manual steps, bytes downloaded again, fees and the value of stranded balances. Identify any work needed to leave.
- [x] Repeat the IDS move with incomplete history and the payment move with an unresolved debit. Surface uncertainty, suspend affected operations and demonstrate reconciliation before resuming. Preserve access to authorized offline copies.
- [x] Run the end-to-end trial with 1,000 simulated users. Start Mira from a fresh account. Reach the audience through an independent curator, distribute the editor and collect voluntary contributions from a subset. Track direct follows, pins and contributions independently in the test harness. Give the app no access to these records. Move the IDS on Friday and publish a new edition on Saturday under a controlled clock. Include offline followers who reconnect later.

**Check** — reconcile the original cohort against verified update notices, approved installs and retained pins. Every continuing follower must be able to discover the revision without manually rebuilding a subscription. Pinned readers keep their chosen edition. Count missed and duplicate notices, delivery latency, publisher traffic and net receipts. Require no dedicated application server or exclusive distributor.

## Decide from measurements

[Layout samples](../docs/experiments/merkle-archives.md#compare-layouts-on-identical-ciphertext) · [Discovery replay](../docs/experiments/merkle-archives.md#compare-discovery-policies) · [Paid orders under load](../docs/experiments/merkle-archives.md#order-size-under-load)

Extend the [storage experiments](../experiments/storage/) and publish raw samples, repeatable commands and results by operator under [experiments](../docs/experiments/). Use identical encrypted leaves and request traces when comparing layouts. Separate deterministic replay from live IPC. Include failed reads and the cost of keeping an unread publication available.

| Question | Comparison and measurements |
| --- | --- |
| What does the tree cost? | Compare the encrypted sequential index, a flat public hash list and a 64-way tree. Measure construction, stored bytes, cold and warm first byte, seek, full read, cache use and peak memory. Include small and large block modes. |
| Which mask earns its bytes? | Compare exact groups, single 64, double 32, double 64 and recursive child masks. Count tracker and direct calls, false positives, stale leads, signatures, withdrawals, bytes per successful read and per idle hour. Include one dense seller, sparse sellers, a rare tail and progressive eviction. |
| Where does the tree waste bits? | Test 65 and 4,097 leaves as well as full levels. In a left-packed 64-way tree, 4,097 leaves put 4,096 under one root child and one under another. Compare the extra descent with balanced branches or the existing equal-range masks. |
| Does one advertisement improve recovery? | Compare the [individual index baseline](../docs/experiments/archive-trackers.md#recovery-on-local-ipc) with one root advertisement. Measure first offer, first usable path, every requested position and full verification separately. Vary 12- and 60-second leases, supplier count, missing manifest pages and one or two overloaded tiers. |
| Who benefits from larger orders? | Run 1, 10 and 100 simultaneous readers through shared and separate Archives. Report median and p95 playback and completion times, IDS and seed traffic, queue peaks, peer work, retries, evidence bytes, reserved credits, final charges and unpaid exposure. |
| What does sharing an app cost? | Compare direct file, first install, peer delivery, update and offline reopen. Record setup steps, dependencies, bytes reused, fees by participant, release digests and what each party learned. |
| Can a developer reach an audience cheaply? | Measure time to first discovery, install and contribution. Separate existing network costs, incremental recurring expense and one-time fees. Compare direct links with both curated paths and identify shared sources. |
| Does publishing prices save work? | Compare full and incremental catalogs with per-project quotes for the same estimates. Count supplier traffic, stale prices, time, approvals, retries, charges and project details disclosed. |
| What does it cost to leave? | Publish a row for each replacement and its control, including interruptions and repair. Separate the 1,000-user simulation from measured IPC runs. Report actual cohort sizes and the assumptions behind costs in test credits. |

For 4,096 leaves, a 64-way tree needs 65 manifest nodes, compared with 33 encrypted index blocks in the small-block baseline. Count actual encoded and padded bytes. One advertisement saves recurring coordination work. It does not eliminate the cost of acquiring the manifest. Choose fanout, coverage format, lease and order size from the results. Keep broader replication and automatic purchasing outside the default until they earn their cost.

## Verification and completion

The offline workspace run passed 53 features, 256 scenarios and 956 steps. The [architecture check](../tests/architecture/README.md) verified 52 packages and the outside consumer. The workspace launcher uses a frozen checkout. Separate runs covered the final permission check, Archive cache changes and combined [seed and host move](../docs/experiments/merkle-archives.md#pay-for-a-seed-or-a-delivery). The layout timing test is intentionally ignored in an ordinary workspace run and ran separately for all 24 cases. The restricted worker, media, offline playback, Files and Viewer, editor and estimator checks passed.

The [release gate](#7-publish-and-share-a-signed-application) remains closed. The independent developer build, second host and independent production review are deferred until available. The [measurements](../docs/experiments/merkle-archives.md) distinguish local IPC, controlled clocks, deterministic replay and the simulated audience. Cross-device reachability remains untested.

Keep the [SDK boundary](../docs/decisions/0001-workspace.md), service profiles, independent [Python implementation](../interop/archive.py), [signed vectors](../tests/integration/archive_vectors.rs), operator guides and executable scenarios in sync as each part lands. Use separate homes and processes through the [offline launcher](../tests/sandbox/README.md). Start with these existing checks. Add executable scenarios and driver paths for each archive and application check as it lands. Repeat the [worker and media checks](local-applications.md#verification-and-handoff). Keep the ordinary client usable without the runner.

```sh
cargo test --locked --offline -p trust-cas -p trust-archive-contracts
cargo test --locked --offline --test archive_range --test archive_vectors
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/services/item_data.feature features/services/merkle_editions.feature features/services/archive_resources.feature features/services/archive_interop.feature
"$ipc" spec features/services/archive_trackers.feature features/services/merkle_trackers.feature features/services/archive_groups.feature features/services/archive_distribution.feature
"$ipc" spec features/services/block_market.feature features/services/merkle_orders.feature features/services/archive_trade.feature features/services/record_directory.feature
"$ipc" spec features/network/collection_resolution.feature features/network/collection_exit.feature
"$ipc" spec features/applications/merkle_releases.feature features/applications/knowledge_gardens.feature features/applications/local_applications.feature features/applications/resource_actions.feature features/applications/personal_files.feature features/applications/file_sharing.feature
"$ipc" spec features/applications/merkle_estimator.feature features/applications/parts_orders.feature
"$ipc" spec features/applications/merkle_exits.feature features/applications/merkle_audience.feature
"$ipc" experiment experiments/local-applications/estimator.py
python3 experiments/storage/merkle-layout.py
python3 experiments/storage/merkle-masks.py
"$ipc" experiment experiments/storage/archive-trackers.py
"$ipc" experiment experiments/storage/merkle-load.py
"$ipc" experiment experiments/local-applications/photo.py experiments/local-applications/releases.py experiments/local-applications/files.py
"$ipc" experiment experiments/local-applications/isolation.py experiments/local-applications/media/test.py experiments/local-applications/offline.py
"$ipc" architecture
"$ipc" workspace
```

**Done when** — a publisher can pay for one durable copy, move hosts and publish a revision reusing unchanged subarchives. An independent reader can authenticate a distant seek, switch suppliers, survive two overloaded tracking tiers and verify the exact edition after all caches disappear. The report shows what each participant learned, stored, served and paid, including any interval when the bytes existed but discovery failed.

The application trials must also pass. Lee installs the exact signed editor after Mira disconnects. Jo switches editors without losing editable work or exposing the original to the composer, estimates offline from a pinned catalog and can decline a lookup or reconcile an interrupted purchase. Complete all six exit trials and show that Mira's existing followers in the 1,000-user simulation can find her next release after the move. Publish the commands, costs, limits and results alongside the application guides. Record the independent review outcome before widening execution.
