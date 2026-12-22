# Seek and recover a signed edition

## Local IPC

Run from the repository root with the [offline launcher](../../tests/sandbox/README.md). Each scenario uses separate operator homes and Unix sockets. The launcher disables IP sockets.

```sh
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/services/item_data.feature features/services/merkle_editions.feature
"$ipc" spec features/services/merkle_trackers.feature
cargo test --locked --offline -p tn-node listings::tests
cargo test --locked --offline --test archive_vectors
```

The [outside client](../../tests/architecture/consumer/src/merkle.rs) opens an authorized, signed edition through the IDS. The [publisher](../../tests/acceptance/block_market/merkle.rs) seals 4,096 full small blocks and deposits the objects except the first page at one zero-price supplier. A cold seek to position 3,500 succeeds with the root, page 54 and one leaf. Their stored sizes sum to 8,720 bytes. A full read fails at the missing page and names its hash. After repair the client checks the whole signed stream. The 65 public nodes occupy 150,280 bytes, the encrypted leaves 16,777,216 bytes. These counts exclude quotes, framing and journal entries. No tracker or payment service participates.

The [tracker trial](../../tests/acceptance/archive_trackers/merkle.rs) uses a different edition. The independent [fixture](../../interop/merkle.py) repeats a single full ciphertext 4,096 times and ends with one byte in a separate leaf. Only seven distinct objects change hands per cold reader, including five manifest nodes. X buys the edition from Y. Y goes offline, the primary A and first fallback B refuse work due to overload, and Z has no supplier preset. Z's first request for the root fails while D is empty. The supplier X has all the bytes throughout this gap.

These [raw samples](../../experiments/storage/merkle-tracker-recovery.json) give elapsed milliseconds from primary overload, including Z's startup. The tail column measures the verified last byte. The final column measures the full traversal and signed digest check after the seek. Calls include lookup, publication and recovery probes from startup through a 13-second idle period after recovery.

| First tracker back | A calls | B calls | D calls | X listed on D (ms) | Tail (ms) | Verified (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 12 | 3 | 3 | 8,505 | 11,424 | 14,265 |
| B | 13 | 5 | 3 | 6,406 | 9,318 | 12,157 |

X used a 12-second lease and one listing key throughout. Both mirrors became quiet after recovery and their listings expired. Each run prints one JSON object with the same fields as the samples. These are single observations with a deliberately repetitive graph. The [individual index runs](archive-trackers.md#recovery-on-local-ipc) use a different graph. Comparing their elapsed times directly would mix the effects of indexing and ciphertext reuse.

## Replay and withdrawal

The [journal test](../../tools/tn-node/src/listings.rs) injects a timeout after both destinations commit. It reconstructs the publisher from disk, compares the retry with the original signed bytes and evicts the only data leaf. The primary retains a manifest-only record. The mirror loses its obsolete claim. Removing the root withdraws the remaining record. Neither destination accepts the old revision again. The test repeats under an independent preferred tracker with the same object bytes and checks that the first context grants no eligibility in the other. This fault injection uses local directory journals directly.

## Share a library or correct a recording

The [reuse driver](../../tests/acceptance/block_market/merkle/reuse.rs) prints [four samples](../../experiments/storage/merkle-reuse.json) in the Merkle editions run above. Split 36,459 bytes into nine 4,051-byte streams. Encrypt each with its own key and link them in one concatenation. Change byte 16,206 or insert a byte there. Compare each result to the original, reusing an object only when its bytes at the same ordinal are unchanged. For the fresh control encrypt every stream of the corrected edition again.

| Case | New leaf objects | New manifest nodes | New stored bytes | Bytes reused |
| --- | ---: | ---: | ---: | ---: |
| Original | 9 | 10 | 37,624 | 0 |
| Correction | 1 | 2 | 4,504 | 33,120 |
| Fresh encryption | 9 | 10 | 37,624 | 0 |
| Insertion | 6 | 7 | 25,240 | 16,560 |

The correction buys a new 4,096-byte leaf, a 44-byte stream root and a 364-byte parent. The insertion also changes four subsequent full blocks and adds a short tail. These are physical object counts. The driver submits both original and corrected revisions through the IDS, deposits them at the same Archive and checks 19 cold purchases followed by three new purchases over IPC. The other two rows compare locally encoded objects. Every supplier with both graphs can identify the eight reused passages in the correction. Earlier readers can still open them. Use fresh encryption for every passage a former reader must lose access to in the new edition.

The other scenario installs the Files and Viewer fixture packages as inert data. Both signed bundle documents pin the same [interface source](../../applications/guest-kit/wit-host/host.wit). The host checks the two separate pins and downloads the interface's root and ciphertext once. Each deposit includes the interface under its own agreement. Removing Files and its local document leaves Viewer, the verified interface bytes and Viewer's original signed inventory receipt intact. Local removal cancels no remote contract. This checks package storage and dependency sharing without launching code.

## Pay for a seed or a delivery

Run the [order scenarios](../../features/services/merkle_orders.feature) and the [controlled-clock test](../../tests/integration/archive_range/seed.rs).

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/merkle_orders.feature features/services/archive_trade.feature
cargo test --locked --offline --test archive_range --test archive_vectors
python3 interop/graph_orders.py
```

The [IPC driver](../../tests/acceptance/archive_trade/graph.rs) uses one four-leaf edition, one seller, a separate custodian and a separate clearer. The seller charges one test credit per individual object or per distinct leaf in a group, and two for the seed term. Each row in the [raw sample](../../experiments/storage/merkle-orders.json) counts compact JSON bytes in the final claim and settlement pairs. Retransmissions, journal framing, quotes outside those pairs and ciphertext traffic are excluded. Random credentials and signatures change the decimal JSON sizes.

| Purchase | Inventory bytes | Evidence bytes | Postings | Test credits |
| --- | ---: | ---: | ---: | ---: |
| One 365-day seed term | 16,536 | 6,281 | 1 | 2 |
| Two positions with path | 8,344 | 6,249 | 1 | 2 |
| Complete delivery | 16,536 | 6,246 | 1 | 4 |
| Five individual objects | 16,536 | 33,164 | 5 | 5 |

A lookup left both available and reserved funds unchanged. Interrupting the range after two objects left two credits reserved and zero posted. The seller restarted. The buyer recovered its reservation, reused verified bytes and signed only after finishing. The posting succeeded and its reply was lost. After another seller restart the buyer recovered the identical posting. There was one charge for the range. The seed buyer and the range buyer had independent limits. The single-object run paid separately for the manifest. These measurements establish the cost of the chosen tariff and evidence for one reader. A seller that loses contact before acknowledgment risks the entire group.

A separate IPC scenario makes the publishing IDS pay two credits for an accepted edition through [the operator command](../applications/tn-node.md#buy-a-seed-term-from-the-publishing-ids). A wrong record digest leaves all ten credits untouched. Running the command twice with the same operation leaves eight. Changing the ceiling on that operation fails.

The [same run](../../experiments/storage/merkle-seed-move.json) moves the signed collection through a verified cutoff to a second IDS and retires the first. Mira appends a postscript to the retained 8,176-byte edition. Only the postscript ciphertext, its stream root and the join travel to the supplier, 4,252 bytes in total. The new root refers to the original 12,404 stored bytes. After both IDS processes stop, Jo verifies both revisions from the Archive with empty caches. The seller still earned only two credits. The new objects have a separate free 30-minute agreement. Only the original graph has a paid year of retention. Buy another term covering the new graph to keep the postscript beyond its own deadline.

## Keep an unread edition

The controlled-clock test uses local authenticated circuits and real Archive and test-credit journals. Its clock advances in 365-day increments. Each term covers a year and 60 seconds, allowing overlap for renewal. The payer starts with 16 credits, buys eight terms at two credits each and serves no audience during the first seven years. The 9,051-byte signed item occupies 12,404 stored bytes. Uncontracted copies are evicted and short staging agreements expire. A missing leaf in year two prevents a fresh quote until the exact object is restored. The replacement seller signs for the complete graph in year four before the first supplier is retired. Each earns eight credits.

After seven years and 301 seconds a new reader recovers all 9,051 bytes from the replacement and verifies the signed digest. At the exclusive end of the eighth term, the same cold attempt returns no bytes and the root is absent. This trial uses a free delivery tariff and no automated renewal. It measures ledger events and availability under a simulated clock. The test injects the loss and supplies the original ciphertext for repair.

## Share an editor with two readers

Run the [fixture build and launch checks](../../experiments/local-applications/README.md#build-the-photo-fixtures). To exercise just publication and delivery, use the feature directly.

```sh
ipc="$HOME/.local/bin/tn-ipc-test"
python3 -B tests/sandbox/build_spec.py --apps
"$ipc" spec features/applications/merkle_releases.feature
"$ipc" apps distribution
```

The [driver](../../tests/acceptance/archive_trackers/releases.rs) starts a fresh account, an assigned IDS, a tracker and separate Archive processes. A publisher signs Crop 1.3 and submits the same package to the IDS and a local file. Jo starts an empty installation and a local broker requests missing hashes through X. The trial provisions one broker credential for the service network. Neither receiving process gets that credential or reads another home. The service network already knows the operators. The two readers need a separately trusted publisher key and an approved tracker. The public link contains neither a peer address nor an IDS grant.

Jo approves installation and tries a manual crop on a synthetic private image. X has no listing until Jo opts into sharing. The driver then stops the original seed Y and the assigned IDS and waits for Y's listing to expire. Lee starts with an empty cache. Z finds X by its tracker entry and retrieves the entire signed edition. The three homes hold identical package bytes. After X and Z stop and X's listing expires, a fresh reader reports pending delivery at the root. The same reader can still install the attachment and open it locally.

The [raw samples](../../experiments/local-applications/merkle-releases.json) include package digests. Times are single runs of debug builds on local IPC. Compilation and human decision time are excluded. The restricted worker uses a release build. The first two rows below count plaintext file or link bytes. The others count distinct object bytes crossing the reader's pipe, excluding protocol framing, listings, identity proofs and the separate IDS verification read.

| Path | Bytes | What is reused |
| --- | ---: | --- |
| Signed attachment | 83,961 | No external objects required |
| Public link | 3,147 | Signed edition, keys and tracker context |
| Jo through X | 103,604 | Empty cache |
| Lee through Z | 103,604 | Jo's retained objects supplied the entire graph |
| Update through C, each reader | 66,384 | 37,220 bytes across four shared streams |
| Offline verification of 1.3 | 0 | Original link and all retained objects |

The [component digests](../../experiments/local-applications/fixtures/crop-previous.json) [differ](../../experiments/local-applications/fixtures/crop.json). At 58,699 and 58,899 bytes even the bare components exceed the inline limit. Each complete package exceeds the 32 KiB inline limit. Jo separately accepts a follow relationship with an item grant. The assigned IDS serves the current signed item and its full bytes for comparison. This adds a complete read of each release for Jo. The original link stays at 1.3. Both installed homes decline 1.4 once before approving its additional permission. The old approval fails against the new bytes.

The [voluntary support scenario](../../features/services/voluntary_support.feature) now runs separately with its own payer, payee and custodian. Use `"$ipc" spec features/services/voluntary_support.feature` to check retries and cancellation. Distribution runs omit the contribution time and payment receipts.

In the recorded combined worker sample the first offer appeared after 3.086 s, the first verified installation after 33.394 s and the support check including cancellation after 34.602 s. Peer delivery including local setup and installation took 21.736 s. Both homes verified 1.3 offline and reopened their saved projects with both installed versions in 3,085 ms total. The project file pins the local fixture digest and the reviewed rectangle. A signed cancellation is stored separately from the original mandate. These timings share the host with other work. Use the absolute byte counts for capacity planning.

### Who pays and what they see

* Mira makes three publication choices in the script. She selects the release, approves her seed and tracker, and sends a public link. Jo approves the tracker and supplier, installation, a local opening and sharing separately. Following and updating are separate decisions. Lee skips following. The payment trial handles support and cancellation independently. No external store, developer application server or additional reader account is required.
* The assigned IDS stores the submitted package and sees authorized follow reads. Y stores and serves the original ciphertext and later the changes. X supplies Lee. Z caches Lee's copy. C supplies the update to both buyers. Archives learn requested hashes and reuse. The tracker sees root availability and the querying Archives. Anyone who receives the public link can read the release. No private image or recipe is in the release.
* With a hypothetical 128 KiB seed storage allowance, the first 103,604 bytes fit. Keeping both releases needs 169,988 distinct bytes before journal overhead. That exceeds the allowance by 38,916. An operator would need more capacity or would have to give up some objects. The trial charges zero for storage and transfer and enforces no such quota.
* In the separate payment trial the payer grants six test credits for support from eight available. A simulated monthly schedule contributes two credits, retries the same month and cancels before the next two. A local custodian journal verifies one posting, six remaining, none reserved and two credited to Mira. Support uses separate authenticated circuits and never enters the component interface. No deployment fee, service charge or incremental recurring expense accrues at the trial tariffs. An operator must still keep a seed and discovery service available. An unpaid cache gives no retention guarantee.

### Execution decision

Keep execution limited to the [restricted worker's explicit fixtures](../../applications/tn-app/linux/worker/src/main.rs). The loader rejects an altered component, wrong publisher, substituted root and unsupported interface before compilation. The [isolation checks](../../experiments/local-applications/isolation.py), [media checks](../../experiments/local-applications/media/test.py) and [approval tests](../../experiments/local-applications/photo.py) exercise this checkout. A [standalone source kit](../../experiments/local-applications/README.md#export-a-standalone-editor-kit) rebuilt both Crop releases and Square outside the checkout with zero imports and matching digests including [Crop 1.3](../../experiments/local-applications/fixtures/crop-previous.json). This checks reproducibility within this project. Independent production review under the [safety criteria](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles) remains outstanding. Third-party code and media stay disabled. The [second host](../../experiments/local-applications/compat/) exercises the portable core. Image effects were tested only on the Linux host. This run measures local IPC with IP sockets disabled. Internet delivery still requires an actual cross-device run.

## Compare recommendations and switch editors

```sh
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/applications/knowledge_gardens.feature features/applications/resource_actions.feature
"$ipc" apps distribution
```

The [curator scenario](../../tests/acceptance/archive_trackers/gardens.rs) exchanges two signed IDS documents locally. Neither curator operates a seed. The [sample](../../experiments/local-applications/merkle-gardens.json) records the directory size once per path. The 4,627-byte photography directory pins Crop 1.3. The 8,236-byte privacy directory follows the stable name and also links to the photographer's review. Three paths cost 12,863 bytes across two documents. Only two distinct reviewers signed. A direct link needs neither document. All three paths still require trusted publisher evidence and a way to obtain the application. The reader verifies the signed manifest, chooses an Archive, checks the recovered file against the manifest and approves installation. Jo's independent IDS follow still works after both directories disappear. Version 1.4 has no review from either curator.

The [photo scenario](../../tests/acceptance/resource_actions/studio.rs) runs the same IDS operations in both commands. The feature alone supplies scripted rectangles. The experiment also invokes Crop and Square in restricted workers. The host checks the local action menu against the [pinned profile](../../applications/tn-app/src/studio.rs), launches an approved handler and authorizes a fresh item selection. Both guests use the shared sandbox interface. Both were built in this checkout. The separate independent developer and host requirement remains open.

The [operation trace](../../experiments/local-applications/merkle-studio.json) records 25 host reads and three accepted writes. Reopening either linked recipe costs a fresh source read and a recipe read. Approval to save incurs another source check. The fixture owner separately publishes the original and replaces it during the last review. A stale save fails and the old recipe cannot silently attach to the replacement. A cancellation leaves no rendition. The trace includes denied and repeated review attempts but excludes the setup writes and the final check for an absent item.

Crop 1.4 proposed a 43 × 30 rectangle at (3, 2) on a 64 × 48 synthetic image. After uninstalling Crop, Square showed the same preview and proposed a centered 48 × 48 crop at (8, 0). The saved recipes point at the same source. The host strips the location field and all links from the flattened result. The composer runs under a separate reader credential. Its first attempt was denied before the grant, as were subsequent requests for the original and both recipes. The only successful read returned 8,168 JSON bytes for the rendition. The grant permits future reads of that item. Withdrawal cannot recall a delivered copy. The trial uses fixture wallets in the trusted driver and an access-controlled IDS. It makes no claim of secrecy from that IDS.

## Price a project offline

```sh
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/applications/merkle_estimator.feature features/applications/parts_orders.feature
"$ipc" apps economics orders-full
```

The `spec` invocation checks the order journal and local arithmetic. Choose `apps economics` for the additional remote quote comparison and restricted worker, or `apps orders` for a single desktop purchase.

The [estimator driver](../../tests/acceptance/estimator.rs) signs and delivers the Panels application through the same IDS and Archive path as Crop. The operator uses an independent stable catalog item and grants the buyer read access to that one item. The catalog contains three groups of 1,024 prices. A header stream sets the inclusive start and exclusive end in simulated seconds. The supplier changes the first group and issues a new header. The other two streams retain their roots. Each estimate stores the supplier, exact edition, date window, preparation time, line inputs and total. Reopening at second 200 requires confirmation for the saved 123-credit estimate. Three units now cost 141.

The [samples](../../experiments/local-applications/merkle-estimator.json) include the earlier private interface. These figures use the last run through the installed desktop. Archive times include the IDS head check and verification. Byte counts cover objects crossing the reader boundary. The comparison quotes count compact application messages. Neither includes transport framing. Each project first considers one unit of part 8 and then selects a quantity of part 7. Each batch launches one process. The remote comparison uses one Python invocation per batch and one signed quote per edit, including verification. The restricted worker gets validated numeric fields. Only the host keeps the customer name.

| Work | Requests or quotes | Bytes | Time |
| --- | ---: | ---: | ---: |
| Full catalog | 26 objects | 86,988 | 2,376 ms |
| Update | 10 objects | 29,124 | 1,112 ms |
| Local, one project | 0 | 0 | 658.872 ms |
| Local, 100 projects | 0 | 0 | 726.755 ms |
| Remote comparison, one project | 2 | 974 | 53.048 ms |
| Remote comparison, 100 projects | 200 | 97,897 | 1,166.390 ms |

The update reused 57,864 bytes. Both local runs completed with the service processes stopped and unchanged operator traffic files. One initial catalog costs more than two remote quotes. The full download plus one update also exceeded 200 quotes in this trace. Local estimation kept all quantities and discarded alternatives off the supplier's desk. Catalog delivery and the comparison quotes cost zero test credits. The app download is separate and common to the two approaches.

### Reconcile a parts order

The [host](../../applications/tn-app/src/estimate/orders.rs) selects a provider and persona. The [trial](../../tests/acceptance/estimator/live.rs) supplies explicit decisions to the trusted host and agent. The host records each approved request before asking `tn` and the agent to sign an IDS item in the selected persona's private orders collection. It verifies the returned record against the exact proposed bytes. The host records dispatch before sending. Each operation has one session, recipient, part number, price, ceiling, deadline and optional reservation reference. A stock reply supplies a count to the guest. A redraw sends no order.

The [simulated supplier](../../experiments/local-applications/parts.py) checks the buyer signature, item scope and commercial terms. Its SQLite transaction records the disposition, debit and signed receipt together. The same operation with identical evidence returns the saved receipt. Conflicting evidence fails. A reservation holds one unit for five simulated seconds. Cancellation and expiry prevent purchase. An approval for 47 cannot pay the live price of 49. The buyer explicitly approves the latter after declining it once.

Of ten signed operations, one stopped before dispatch and stayed unsent after restart. The nine dispatched operations had nine matching receipts. One inquiry cost one credit, three reservations cost two each and one purchase cost 49. Failed and cancelled operations had zero further charge. The opening balance of 100 left 44. The harness repeated the successful reservation and purchase at the supplier and dropped their replies. The restarted host used status by signed request digest. With status unavailable the purchase stayed uncertain and the journal showed no second command. Restoring status recovered the original receipt after shutting down the agent.

This supplier runs in separate local processes with one configured payer, one part, 12 units and a simulated credit balance. It has no network-facing service, real inventory or external payment settlement. Its status operation is local to the trial. A deployed provider would also need a policy for who can query it.

## Leave a provider

```sh
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/applications/merkle_exits.feature features/applications/merkle_audience.feature
```

The [exit driver](../../tests/acceptance/exits.rs) stops every process and saves one installation. Before each control, replacement and repair it restores that installation to the same paths. This keeps keys, signed history, grants, private work, preferences and receipts identical within the run. Rerunning generates fresh keys and ciphertext. The service homes use local IPC. Signed directory files, selection of handlers and the monthly payment agents run in the harness. A separate custodian journal and authenticated local circuits enforce the balance.

In the [14 observations](../../experiments/storage/merkle-exits.json), each branch began and ended with two subscriptions, one exact pin and reachable source and recipe. The driver reopened the pinned edition entirely from local files, checked the permissions, opened the selected project and checked both original signed publications in a fresh export. No branch ended with broken references, inaccessible projects, missing history, unresolved payments or stranded credits. One voluntary allocation remains active and a second remains cancelled. Only the curator change reduced the number of recommendations, from two to one.

| Role and branch | Elapsed ms | Unavailable ms | Bytes handled | Repeated bytes | Decisions | Fees |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| IDS control | 968 | 0 | 0 | 0 | 0 | 0 |
| IDS change | 2,800 | 1,816 | 276,926 | 0 | 2 | 0 |
| IDS repair | 4,019 | 3,047 | 550,537 | 273,611 | 2 | 0 |
| Seed control | 4,187 | 0 | 124,568 | 0 | 0 | 0 |
| Seed change | 20,317 | 0 | 373,704 | 124,568 | 1 | 0 |
| Seller control | 5,093 | 0 | 103,604 | 0 | 2 | 15 |
| Seller change | 5,265 | 0 | 103,604 | 0 | 3 | 15 |
| Handler control | 1,353 | 0 | 0 | 0 | 1 | 0 |
| Handler change | 1,000 | 0 | 40,585 | 0 | 2 | 0 |
| Curator control | 19 | 0 | 0 | 0 | 0 | 0 |
| Curator change | 33 | 0 | 4,610 | 0 | 1 | 0 |
| Payment control | 435 | 0 | 0 | 0 | 0 | 0 |
| Payment change | 419 | 11 | 0 | 0 | 1 | 0 |
| Payment repair | 502 | 101 | 0 | 0 | 1 | 0 |

These are individual debug runs under varying load. Elapsed time excludes snapshot restoration and the two audits. Unavailability measures the cutoff through fresh subscription or the payment suspension through reauthorization. Zero means no required suspension. Decisions are scripted choices, with the operator steps recorded separately in the raw rows. Bytes count the selected transfer packages, Archive object downloads or locally supplied application and directory files. They exclude ordinary IDS edits, proofs and framing. Fees are test credits.

* The publisher selects a destination, freezes the collection, stages and verifies the complete export, switches placement, stops the old service and grants the reader fresh authority. The old cursor fails. Jo retains the stable item and receives one update through a fresh snapshot cursor. An incomplete import prevents transfer. Publication stays frozen until recovery of the complete cutoff. The repeated count uses the size of the incomplete package. Offline reading still works.
* The seed operator copies two releases, reads the new copy back before shutdown and exercises two fresh readers with the other suppliers stopped. The complete readback costs 124,568 extra bytes. The [seller change](../../tests/acceptance/exits/delivery.rs) leaves the seed in place. Jo approves two ranges separately, stops X between them and chooses Y. Verified objects stay in one cache. X earns seven credits and Y eight. In the control X earns all fifteen.
* Jo approves Square, retires Crop's private directory and selects the source and saved recipe through a fresh host session. Their preview is identical. Jo can separately subscribe to the other curator, losing the Square recommendation. An independent Crop review survives alongside the personal annotation and direct follow.
* The [simulated payment agents](../../tests/acceptance/exits/support.rs) hold authority to propose a limited schedule to Jo's host. Only the host dispatches. It refuses a retired signature, preserves the cancellation and stops during an unresolved debit. Recovery reads the signed statement, stores the missing receipt and requires explicit approval for the new agent. Repeating the next billing boundary leaves three two-credit postings in total, including one from the snapshot. Jo has four of ten credits left and Mira has six. The custodian stays in place. No agent holds a balance.

## Reconcile a thousand readers

The [audience driver](../../tests/acceptance/exits/audience.rs) starts a fresh publishing account. A separate photographer signs the recommendation. Every simulated reader checks it against the publisher, verifies the package and keeps a private object cache. A single live subscriber crosses the IDS cutoff on Friday. Saturday's change batch and a fresh snapshot for late arrivals feed independent simulated readers. The simulated clock schedules their polls. Each reader checks the signed revision twice to test duplicate suppression. No guest receives the cohort data.

The [sample](../../experiments/storage/merkle-audience.json) starts with 1,000 installations, 800 direct follows, 250 pins and 125 signed two-credit contributions. These sets overlap. Every fifth reader skips following, every fourth pins, and the permutation `13i mod 1000` selects the first 125 supporters. Every third reader reconnects two days late. The rest poll within the hour. The scripted approval rule declines every seventh index. No contribution is required for either release.

All 800 followers received one verified update, 267 through late reconciliation. There were zero misses and zero duplicate notifications. Median latency was 44 simulated minutes, p95 was 48 hours 51 minutes and the last arrival took 48 hours 57 minutes. Of 800 followers, 686 approved 1.4. All 250 pins reopened 1.3 locally, including readers who installed the update. No subscription required manual reconstruction.

Mira supplied 62,284 object bytes and 29,196 new bytes to seed the two releases. One simulated sharing peer supplied the remaining 82,220,976 bytes. The live cutoff package measured 139,918 bytes. These counts exclude transport and signed link overhead. With free distribution, no recurring app server charge and no payment fees, the simulated ledger nets 250 credits. It records unique signed gifts in memory. The separate payment exit trial exercises actual custody and reconciliation.

The first curated discovery, installation and gift took 1,391, 1,427 and 1,435 ms from account setup. The whole run took 28.17 s. These are local wall times for the harness. The logical clock sets audience latency. This experiment exercises one real subscription, 1,000 independent reader states and one shared peer model. It cannot predict throughput for 1,000 live IDS clients.

## Compare layouts on identical ciphertext

```sh
python3 experiments/storage/merkle-layout.py
python3 experiments/storage/merkle-masks.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/archive-trackers.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/merkle-load.py
```

The [layout driver](../../experiments/storage/merkle-layout.py) needs Linux and 1.1 GiB of temporary space. The [codec measurement](../../crates/trust-cas/src/merkle/tests/measure.rs) seals the same numbered blocks once per size, then starts a fresh release process per index with the same list of addresses. The encrypted chain uses the production spool and page writer. The experimental flat root is the SHA-256 of the concatenated hashes. It requires a full list read. The tree builds public nodes bottom up using the node encoder. Index construction here starts with the addresses in memory, so it measures the additional work after encryption. The production streaming writer does not need the whole list in memory.

The [24 samples](../../experiments/storage/merkle-layout.json) include 64, 65, 4,096 and 4,097 full blocks in each mode. In the raw rows, `index` gives objects, stored bytes and build microseconds. Each read gives microseconds, bytes fetched on cache misses, cache hits and unique objects. First and seek request one byte at offset zero and at the end. Each cold trace starts with an empty object cache. Its immediate warm repeat reads the same files locally and reauthenticates the bytes. The OS page cache stays enabled. Peak memory is Linux process high-water RSS. The reader checks every output byte. The table shows the 4,096-block runs.

| Stored block | Layout | Index bytes | Build µs | First µs cold / warm | Last byte µs cold | Bytes for last byte | Full cold ms | Peak KiB |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 4 KiB | Chain | 135,168 | 378 | 21 / 13 | 236 | 139,264 | 40.1 | 4,152 |
| 4 KiB | Flat | 131,072 | 115 | 163 / 119 | 124 | 135,168 | 40.2 | 4,192 |
| 4 KiB | Tree | 150,280 | 420 | 34 / 17 | 17 | 8,720 | 39.4 | 4,156 |
| 256 KiB | Chain | 262,144 | 643 | 997 / 663 | 658 | 524,288 | 1,867.2 | 4,944 |
| 256 KiB | Flat | 131,072 | 196 | 860 / 571 | 526 | 393,216 | 2,078.9 | 4,872 |
| 256 KiB | Tree | 150,280 | 464 | 566 / 516 | 490 | 266,768 | 2,142.1 | 4,628 |

The small chain spends 33 padded pages on the index. Its first read needs only one. The tree spends 65 nodes, 15,112 extra bytes, and makes the last seek cost the same as the first. The large chain needs just one padded page. Its entire index must travel even for one byte. The flat list minimizes stored bytes in these rows. It reveals every hash to the first reader.

At 65 positions the root separates 64 from one. At 4,097 it separates 4,096 from one. Both use only two of 64 mask bits per field. A 4,097-position seek needs three nodes plus a leaf. The hot first branch needs 8,800 stored bytes including the small data block. The short tail costs 4,264 because two nodes have one child each. Compared with the full two-level tree this adds one object even though the tail transfers fewer bytes. Equal ranges would use 64 bits for groups of 64 or 65, losing the exact singleton indication at the tail. Keep the 64-way layout for authenticated descent and use directed child queries when the first bit covers too much.

## Compare discovery policies

The [replay](../../experiments/storage/merkle-masks.py) shares the [existing frame model](../../experiments/storage/archive-masks.py). It uses 4,096 fixed synthetic addresses, signed directory records, signed zero-price stock replies and a 60-second lease. These [samples](../../experiments/storage/merkle-masks.json) measure discovery after authenticating the path. Bytes include successful and failed lookups, one child query per partial seller and page when applicable, and two stock checks for each delivery. They exclude data, index acquisition and initial publication. Idle traffic uses the encoded initial publication size for each renewal over one hour. Signatures count initial listings and positive quotes. The churn trace counts changes and withdrawals separately.

| Coverage | Sparse listings | Idle bytes per hour | Tracker lookups | Direct calls | False stock leads | Bytes per successful position |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Exact groups of 64 | 512 | 90,203,859 | 1 | 16 | 0 | 4,275 |
| Single 64 | 8 | 1,598,353 | 1 | 492 | 476 | 33,713 |
| Double 32 | 8 | 1,612,577 | 1 | 492 | 476 | 33,733 |
| Double 64 | 8 | 1,668,725 | 1 | 492 | 476 | 33,803 |
| Recursive | 8 | 1,600,496 | 1 | 24 | 0 | 5,506 |

Each sparse seller supplies a different single position per page. Of 64 requested positions, eight arrive and 56 fail. Eight direct child queries filter 476 coarse leads. A dense seller needs no descent and all three root mask sizes cost about 2,920 bytes per successful position. With eight sellers at the beginning and one at the tail, recursive coverage spends seven calls for three positions against six with double 64. Stale complete claims still cause two failed stock leads in the eviction trace. Removing 64 positions at a time from a dense seller takes 65 recursive publications including the initial and manifest-only states, then one withdrawal. Exact groups require 64 initial records and 64 withdrawals. Keep both presence and completeness. The latter lets buyers bypass sparse alternatives while a complete seller exists.

### Wait for renewal

The recovery rows use the same addresses and the operator's deterministic lease jitter. Each starts with empty mirrors. The baseline advertises 33 separate index pages plus one double mask. One root listing covers the tree. The model counts one refusal per unavailable tier per publisher and reader, with immediate breaker activation, zero transmission time and instantaneous verification once the required objects are discoverable. A second unavailable tier thus adds refusals without changing simulated time. The separate [IPC runs](#local-ipc) include actual processing and retry delays. The [baseline IPC driver](../../experiments/storage/archive-trackers.py) also exercises shared and separate caches under load. Its [four cold shared samples](../../experiments/storage/merkle-baseline.json) select one reader, double 64 and the long 66-object fixture. Each transfers 270,336 bytes from the origin. Completion took 674 ms on the primary and 662 to 668 ms through the cascade. Those are release runs on a smaller graph than the 4,097-position test above. The comparison with the same position trace is the replay below.

| One supplier | Lease s | First offer s | First usable path s | All positions ready s | Idle bytes per hour |
| --- | ---: | ---: | ---: | ---: | ---: |
| Chain | 12 | 7 | 8 | 8 | 37,496,274 |
| Tree | 12 | 7 | 7 | 7 | 1,079,914 |
| Chain | 60 | 35 | 36 | 40 | 7,636,660 |
| Tree | 60 | 35 | 35 | 35 | 214,302 |

The raw position series uses pairs of ready second and number of consecutive positions. A null second marks failure. With the first child missing, 64 positions fail at the only tree supplier. Losing the second chain page strands 3,971 positions. Four or ten suppliers cover the gap when just the first loses a page. With ten and a 60-second lease, the complete tree is discoverable at second 34 and the chain at 35. These are readiness bounds. Full digest verification on IPC takes additional time. Use a 60-second lease when the reader can tolerate a roughly 40-second renewal gap. Choose 12 seconds for faster recovery if the operator accepts about five times the idle traffic. Neither setting replicates content.

## Order size under load

The [paid driver](../../experiments/storage/merkle_load.rs) runs 18 release-build IPC waves with fresh operator homes and distinct payer wallets. One process launches simultaneous SDK readers behind a barrier. An explicit buyer queue admits four per Archive. At 1, 10 and 100 readers the shared queue peaked at 0, 6 and 96 waiting. Each separate Archive had one reader and no wait. The clock includes queueing and excludes provisioning and the final account audit. Playback starts when the first paid unit covering the opening has settled and the first byte decrypts. Completion requires every settlement and comparison of the full plaintext. These times describe that playback policy.

The [raw rows](../../experiments/storage/merkle-load.json) give microseconds. Here each timing pair gives median and p95 in milliseconds. Evidence counts serialized claims and settlements across all readers. The final column gives both cumulative reserved and posted credits. The driver checks each statement. No retries, remaining reservations or unpaid deliveries occurred.

| Readers | Archives | Order | Playback ms | Completion ms | Evidence bytes | Credits |
| ---: | --- | --- | ---: | ---: | ---: | ---: |
| 1 | Shared | whole | 14.1 / 14.1 | 14.2 / 14.2 | 6,325 | 4 |
| 1 | Shared | range | 12.9 / 12.9 | 23.2 / 23.2 | 12,561 | 4 |
| 1 | Shared | individual | 22.7 / 22.7 | 53.3 / 53.3 | 32,953 | 5 |
| 1 | Separate | whole | 14.0 / 14.0 | 14.0 / 14.0 | 6,242 | 4 |
| 1 | Separate | range | 12.8 / 12.8 | 23.7 / 23.7 | 12,559 | 4 |
| 1 | Separate | individual | 21.9 / 21.9 | 53.0 / 53.0 | 33,164 | 5 |
| 10 | Shared | whole | 33.1 / 52.6 | 33.1 / 52.7 | 62,659 | 40 |
| 10 | Shared | range | 44.7 / 76.1 | 57.9 / 89.2 | 125,516 | 40 |
| 10 | Shared | individual | 92.1 / 166.0 | 132.6 / 208.4 | 331,771 | 50 |
| 10 | Separate | whole | 29.3 / 37.3 | 29.3 / 37.3 | 62,617 | 40 |
| 10 | Separate | range | 20.2 / 30.6 | 42.0 / 51.1 | 125,447 | 40 |
| 10 | Separate | individual | 36.6 / 49.4 | 109.2 / 119.5 | 332,070 | 50 |
| 100 | Shared | whole | 459.1 / 925.3 | 459.1 / 925.4 | 625,018 | 400 |
| 100 | Shared | range | 759.1 / 1708.5 | 791.0 / 1748.4 | 1,253,780 | 400 |
| 100 | Shared | individual | 2032.1 / 5737.3 | 2181.0 / 5985.8 | 3,324,088 | 500 |
| 100 | Separate | whole | 595.8 / 719.3 | 595.8 / 719.4 | 623,916 | 400 |
| 100 | Separate | range | 502.1 / 844.9 | 1320.3 / 1563.9 | 1,259,639 | 400 |
| 100 | Separate | individual | 1306.5 / 1560.7 | 6032.4 / 6365.9 | 3,321,280 | 500 |

Each Archive gets one copy of the same four encrypted leaves and root from the publisher before timing. The seed sends 16,536 bytes once for shared delivery, or per reader for separate delivery. Archives serve 16,536 bytes per reader in all cases. Readers start with the share. IDS traffic is zero. Whole orders pay one credit per leaf. Two ranges use the same tariff and reuse the root. Individual purchases pay for the root too. The seller risks one, two or four credits per unacknowledged unit respectively for individual, range and whole delivery.

Use a whole order for a small complete download when both parties accept that exposure. At 100 readers the shared Archive handled 100 claims instead of 500 and sent one fifth as much evidence. A smaller opening range can start playback sooner with spare capacity and limits the unpaid amount. Keep purchases explicit and bounded. Nothing in these measurements justifies automatic spending or broad replication.
