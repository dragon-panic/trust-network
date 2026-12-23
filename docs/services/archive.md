# Archive service

A block is 1 to 262,144 bytes addressed by SHA-256. The [Archive profile](../../crates/trust-protocol/src/profiles.rs) is `content-archive/3`. Anyone admitted to the service who knows the hash can buy an available block. Encrypt private bytes before putting them here. Keep keys with the people who should have them.

## Reading encrypted blocks

The [SDK](../../crates/trust-archive-client/src/lib.rs) can buy a block using a pinned IRS, a signer, a supplier GUID and a hash. Call `network.locate(id, profiles::ARCHIVE)`, pass its credential to `archive::open`, then call `buy(hash)`. The default client rejects nonzero prices. It verifies the quote and dispatch signatures, order, buyer, deadline, byte count, offsets and final hash. A buyer needs neither an IDS assignment nor a Directory. An [IDS item](identity.md) can supply the initial provider and encrypted index to an authorized reader.

If the link names Y and the reader chooses X, use `archive::Pool::connect(&network, &buyer, y, &[x], &())`. Only X receives the reader's block requests. Include Y in the selected list only if the reader agrees to contact Y directly. A miss at X can disclose the hash to its [configured suppliers](../applications/tn-node.md#buy-missing-blocks) even if the reader declines the quote. They see X's credential. Timing and hashes can still correlate requests.

Optional [Directory](record-directory.md) records use SHA-256 of the concatenation of ASCII `archive/availability/1` and the 32 raw hash bytes. The publisher signs the provider GUID, hash and offer reference as an opaque JSON value. Pass a verified directory client to `archive::discover` with a page budget. `buy_advertised` checks the current IRS route, presence and offer again. A stale advertisement cannot restore a withdrawn route.

An operator can [publish automatically](../applications/tn-node.md#discover-and-advertise-holdings). If Jo plays the opening through X, X can retain and advertise just the verified blocks it bought. Lee can choose Z, which discovers X and buys as Z. Jo and Lee need no public inventory. Their operators know which hashes they requested. The [listening scenario](../../features/services/block_market.feature) tests publication after a Directory outage and checks that neither operator acquired the remaining recording.

## Retry a zero-price read

The Archive records a dispatch before sending the first fragment. If the reply disappears, even an eight-byte manifest can count twice when a buyer starts a new order. The [SDK](../../crates/trust-archive-client/src/free.rs) keeps one order and signed quote per buyer, supplier, hash and purchase type within a read. Direct delivery, advertised stock and a manifest are separate purchases. A retry can transfer the bytes again. It returns the original signed dispatch.

An `ArchiveClient` or `Pool` keeps these quotes in memory by default. Use `FreeOrders::temporary()?` to share one read across connections. Call `orders.buy_advertised(&network, &buyer, &ad)` to retry an advertisement. The standalone `archive::buy_advertised` starts a fresh purchase each time.

For recovery across process exit, save a fresh operation ID with the selected network, buyer, supplier and read instructions before starting. Reopen the same private quote store on retry. Pass `FreeOrders::new(operation, prepare)` to `client.with_orders(orders)` or `pool.with_orders(orders)` before the first request and after restart. The callback receives an order ID and a function to propose a quote. Return the saved quote if present. Otherwise install the first successful proposal atomically and return the winning quote before sending `Fetch`. The [restart test](../../tests/integration/archive_range/retries.rs) uses [`store::prepared`](../../crates/trust-store/src/lib.rs) for this step. Keep the quotes separate from any disposable block cache.

Recovery requires current admission, the same seller and terms, available bytes and an unexpired quote. The reference seller quotes for 300 seconds. A failed retry can leave the original outcome unknown. Give a deliberate new read its own operation ID.

## Read a pinned manifest

For a [Merkle edition](identity.md#pin-a-merkle-edition), use a known zero-price supplier with `Pool::connect(&network, &actor, supplier, &[supplier], &cache)`. Import `trust_network::data::Blocks` and pass `|hash| pool.fetch(supplier, hash)` to `edition.range(start..end, fetch, output)` or `edition.copy(fetch, output)`. The [outside reader](../../tests/architecture/consumer/src/merkle.rs) reads block 3,500 through the root, page 54 and entry 44. The supplier learns the hashes and can traverse the public nodes. It receives no key, ordered address description or permission to spend from the manifest itself.

## Check local Merkle stock

The [stock queries](../../crates/trust-archive-contracts/src/merkle.rs) disclose a root and optionally a path or a range to the chosen supplier. Each uses local holdings only. None can start a purchase, publish a listing or extend a lease.

| Query | Result |
| --- | --- |
| `ManifestV1(hash)` | Signed stock quote for an intact manifest node. To order the node at zero price use `Pool::manifest(hash)`, which tries selected suppliers on a miss. Verify its position separately. |
| `CoverageV1({root, path})` | `Absent` if the supplier cannot authenticate the requested node from the root. Otherwise `CoverageV1({path, node, mask})` echoes the request in `path` and identifies the node by hash. The path is an array of zero through seven child indices, including up to four [joins](../protocols/merkle-archives.md#join-independent-streams). |
| `RangeV1({root, first, count})` | For 1 through 64 consecutive data positions starting at zero-based `first`, return `RangeV1({range, offer, held})` with the request in `range` and one verified hash or null per position. Return `Absent` if a necessary path is missing. Split a request to ask about a surviving branch. |

Use `ManifestPath::root(root).resolve(fetch)` or `PositionRange { root, first, count }.resolve(fetch)` to check the public layout. Supply a local object lookup or approve node purchases with `|hash| pool.manifest(hash)`. Call `pool.coverage(supplier, &path, offer)` or `pool.range_stock(supplier, &range, offer)` with the verified result and the expected offer from that supplier's quote. Recheck stock and terms at purchase. A different supplier can supply a missing path. The reader needs that path to use a block bought by hash.

The mask fields are `all_nodes`, `presence`, `complete` and `offer`. Each mask is eight bytes in little-endian order. Bit i represents actual child i. Presence requires at least one verified data position below that child. Completeness requires every position and its path. A data leaf has equal bits. Unused bits are zero. A supplier may have every manifest node with both masks empty. An empty archive is complete with its root alone.

The [local scan](../../services/archive/src/market/merkle.rs) checks at most 256 nodes, 8,192 data positions and 32 MiB of leaf bytes per request. It leaves unverified bits clear. Ask about a narrower path for a larger graph. The operator can use `Market::memberships` to map stored hashes back to positions across up to 64 selected roots sharing the same scan budget. Each scan checks current commitments and stored object hashes, including after restart. Damage, eviction or expiry can invalidate paths under several roots. Independent retention agreements continue to protect shared blocks.

See the [two-supplier scenario](../../features/services/merkle_editions.feature) and [Rust and Python interoperability checks](../../features/services/archive_interop.feature).

## Reading the same resource through a new supplier

The [outside reader scenario](../../tests/acceptance/archive_resources.rs) publishes two encrypted application packages containing the same exact library address and key. The public links give each admitted reader the keys to those three resources. A separate recording has a narrower IDS grant. Readers use the same supplier pool for all four. They verify the owner's signed revision, IDS evidence and complete payload before opening the encrypted bytes.

After the first supplier and reader leave, a new Archive discovers the first reader's intermediary and buys the holdings. Once the new Archive has the bytes it can serve another reader with both earlier suppliers offline. A new item request still needs the assigned IDS, even with a published link. Losing every Archive leaves the reader with a specific missing block hash.

## Grouped discovery

For a range read, `Pool::connect(&network, &buyer, y, &[x], &())?.grouped(32)?` lets X see up to 32 consecutive data hashes at a time. For [long sequential reads](../experiments/block-market.md#distribution-through-ordinary-reads), 32 captures most of the measured lookup savings. Choose 64 to share a wider range when Directory traffic matters more. Keep single-hash discovery for short or warm reads. Use the ordinary pool when the association between hashes is private. A grouped read needs one selected supplier with the [matching policy](../applications/tn-node.md#discover-and-advertise-holdings). A refusal leaves the caller in control of any further disclosures.

The [CAS reader](../../crates/trust-cas/src/read.rs) starts at position zero of each authenticated data stream. It keeps repeated addresses and starts the last group at the next multiple of the width, even when the group is short. A seek to position 125 at width 32 describes positions 96 through 127 if they exist. The reader may cross an index page boundary to do so. Roots and index pages use ordinary hashes. At most four requested data blocks enter a preparation batch. The supplier never receives the index key.

The first cache miss within a touched group sends `Describe` with `id`, `width` and ordered `hashes`. A successful response is `Described(id)`. The group replaces the previous hint on that circuit. It gives no inventory answer and triggers no lookup or order. A completely warm local read needs no introduction. An Archive that accepts the hint can use it to look up stock when asked for a member's delivery quote.

Only a verified acquisition binds a block to a group for advertising. The [operator journal](../../services/archive/src/market.rs) stores the ordered addresses on the first acquisition and references that description by group ID on subsequent fills. Eviction or expiration removes the block's contribution to coverage.

The [group ID](../../crates/trust-archive-contracts/src/group.rs) is SHA-256 over these concatenated bytes in order.

1. ASCII `archive/group/1` without a terminator.
2. One unsigned byte for the width, 32 or 64, then one unsigned byte for the actual count, from one through the width.
3. The ordered 32-byte raw SHA-256 addresses, without separators or padding.

Use the ID directly as the Directory key and `Id::for_obligation(id)` as the record GUID. The signed publisher is the supplier. The compact JSON value contains `mask` and `offer` as byte arrays. The little-endian mask has exactly four or eight bytes. Position `i` uses bit `i % 8` in byte `i / 8`, counting from the least significant bit. Repeated hashes must agree, unused bits must be zero and an empty mask requires withdrawal. See the [independent vectors](../../interop/archive_groups.json) and [generator](../../interop/archive_groups.py).

A supplier holding positions 0, 1 and 2 publishes a first byte of 7. A second supplier covering 2, 3 and 4 publishes 28. If the buyer needs 1 and 4, it can query each supplier once for its respective block. The addresses stay out of Directory. A mask only identifies leads. The Archive rechecks the IRS route, offer, local stock and hash before using the result.

## Authority and ordering

A holder quotes retention for a sorted, distinct set of hashes and lengths through an exclusive Unix second. The customer accepts the signed quote and uploads only missing blocks. Partial uploads are private to that agreement. The holder checks each hash before issuing a signed inventory. The [Rust host](../../services/archive/src/market.rs) limits physical capacity, preserves overlapping live commitments and reclaims expired staging. A receipt proves acceptance. Check actual availability separately.

Reuse the deposit ID, exact inventory and term on retry. The client splits large deposits into batches of at most 512, checks each receipt against its subset and recovers committed batches through Status. A changed inventory under a committed ID fails. A failure in a later batch leaves prior terms in effect.

Delivery has its own signed quote and order. A dispatch binds buyer, order, quote reference, block and timestamp. The provider commits before returning the first part. Repeat the order under the same live quote to resume. A different quote under that order fails. A dispatch alone cannot establish that the buyer verified the bytes. The [paid trial](../architecture/cas-swarm-walkthrough.md) distinguishes a funded order, a verified acknowledgment and settlement.

## Pay for delivery

The [explicit buyer](../../crates/trust-archive-client/src/paid.rs) uses the [same order and receipt types](../../crates/trust-archive-contracts/src/paid.rs) as the household client. A standalone Archive quotes a whole number of credits per block. The household offer computes a fee per started KiB. The personal pool continues to accept zero-price quotes.

1. Pin the seller and both [credit services](../applications/tn-node.md#trade-with-independent-credits). Create an `archive::paid::Account` with the buyer's signer and a stable purpose address for the aggregate budget. Call `approve` with the seller credential, expected block, signed quote, fresh session ID and per-order ceiling. Save the signed order before calling `reserve`. Use the same purpose and cap across concurrent orders and restarts.
2. The custodian reserves the exact price, including outstanding orders when checking the cap. Call `receive` with that funded order. Each `FundedFetch` sends the signed order, funding and fragment offset. The seller verifies the payer against the circuit. The dispatch order ID is the first 16 bytes of the reservation reference. The buyer checks the complete ciphertext and signs a separate acknowledgment. Save the returned bytes and claim together.
3. Call `settle` on the seller with the saved claim. The seller submits it to the clearer, which signs a payment instruction after verifying the order, funding, dispatch and acknowledgment. The custodian posts once. The buyer checks both the instruction and posting. Repeat the same claim after a lost reply, even after the delivery deadline. Use `statement` to inspect reservations and charges. Use `release` on an unposted order after the quote expiry plus 300 seconds.

See the [four-party signed vector](../../interop/archive_trade.json) and [generator](../../interop/archive_trade.py). The [operating scenarios](../../features/services/archive_trade.feature) sell a three-credit purchase twice for two credits each. With one missing acknowledgment the seller earns only two. A receipt on either leg cannot authorize payment on the other. The independent Python Archive declines paid delivery.

## Buy a range, a whole graph or a seed term

Use [`archive::graph::Request`](../../crates/trust-archive-contracts/src/graph.rs) with a fresh `operation` GUID, `buyer` credential, `root`, `selection`, total `ceiling` in test credits and exclusive Unix `deadline` no more than 300 seconds ahead. Retain the exact request for retry. Each order selects one seller. It must have the requested inventory locally. No query, approval or grouped purchase authorizes the supplier to buy missing stock upstream.

| Selection | What the customer buys | Price at a trading Archive |
| --- | --- | --- |
| `{"Range":{"first":1,"count":2}}` | Two ciphertext positions and their paths, starting at position 1. A range contains 1 through 64 positions. | `sale_price` per distinct leaf in the selection |
| `"Whole"` | All manifest nodes and leaves | Same rate per distinct leaf |
| `{"Seed":{"through":1900000000}}` | A promise to retain the whole verified inventory until the exclusive Unix second `through` | One `seed_price` for the term, payable on acceptance of the verified obligation |

The rates for these orders must be positive. A zero rate leaves the corresponding paid operation disabled. Ordinary direct delivery and inventory agreements have separate terms. A grouped delivery includes the manifest paths in its price. The price covers the entire selection, including objects the buyer may already have. Narrow the selection before approval to avoid paying for overlap. Repeated positions incur one charge within the order. Independent obligations can protect one physical object. An incomplete delivery earns zero. A seed promise can lapse or fail. There is no automatic refund for lost stock.

The [SDK](../../crates/trust-archive-client/src/graph_orders.rs) uses the following sequence. Save each signed result durably before continuing. The [restart trial](../../tests/acceptance/archive_trade/graph.rs) shows how to retry each step.

1. Ask `graph_quote` for `GraphQuoteV1(request)`. Both parties walk from the root, checking each parent before following its edges. Bound the walk to 256 manifest visits, 8,192 selected positions and 32 MiB of distinct objects including nodes. The seller signs the request, inventory and price. The inventory gives a commitment, selected position count, distinct node and leaf counts and total stored bytes. To reproduce the commitment, hash ASCII `archive/inventory/graph/1` followed by each distinct object's raw SHA-256 and four-byte big-endian stored length in ascending raw digest order.
2. Use `Account::approve_graph` with the pinned seller and original request. Call `reserve_graph` with the signed approval and the spending cap for the purpose. The custodian keys the obligation by buyer GUID and the first 16 bytes of SHA-256 over ASCII `archive/graph-order/1` and the operation GUID as lowercase hyphenated ASCII. A changed approval cannot reuse the reservation.
3. Call `graph_accept` with the same funded order on every retry. `GraphAcceptV1` rechecks stock and terms before committing. The seller signs the reservation digest and acceptance time. A replay returns the original evidence even after the term ends. Check current availability separately.
4. Call `verify_graph` with a private cache for this order. For delivery, `GraphPartV1` requests the operation, hash and offset. Recompute the selected inventory and verify every hash before signing the acceptance digest. For a seed, supply the original objects locally and verify the inventory against them. No key is needed. The reader still checks authenticated decryption and, for a complete edition, its signed payload digest.
5. Save the claim. Call `settle_graph` to submit `GraphSettleV1` with the same evidence, including after a lost posting reply. The seller, clearer and buyer check the same payment instruction. Use `statement` to reconcile outstanding reservations. After the deadline plus 300 seconds use `release_graph` for an unused reservation.

The independent [Python generator](../../interop/graph_orders.py) and [signed vectors](../../interop/graph_orders.json) exercise repeated ciphertext and all three selections. The zero-price SQLite operator declines paid operations. See [seed provisioning](../applications/tn-node.md#buy-a-seed-term-from-the-publishing-ids) and the [measurements](../experiments/merkle-archives.md#pay-for-a-seed-or-a-delivery).

## Wire contract

Use an authenticated [circuit](../architecture/transport.md) with the exact service profile. [Signed examples](../../interop/vectors.json) exercise the typed field order and reference hashes. Queries include [graph quotes](#buy-a-range-a-whole-graph-or-a-seed-term), [Merkle stock](#check-local-merkle-stock), `Have(hash)`, `StockQuote(hash)`, `DeliveryQuote(hash)`, `StorageQuote(retention)` and `Status(agreement)`. Commands include `GraphAcceptV1`, `GraphPartV1`, `GraphSettleV1`, `TrackV1(hint)`, `TrackRootV1(root)`, `Describe(group)`, `DescribeResourceV1(segment)`, `Accept(quote)`, `Put`, `Finish(agreement)`, `Fetch`, `FundedFetch` and `Settle`. See the [request and reply types](../../crates/trust-archive-contracts/src/market.rs) and [independent client](../../interop/control.py).

`Have` reports verified local holdings. Block quote queries return a signed `archive/delivery-quote/2` containing `block`, `supply` and `terms`, in that order. `StockQuote` permits only `Stock`. If the holding disappears, fetching against that quote fails. `DeliveryQuote` also permits `OnDemand`. X may check suppliers for a price and length, but only a valid first `Fetch` or `FundedFetch` can start a purchase. X requests `StockQuote` upstream, so two Archives looking to each other for the same missing hash stop after one hop.

Both directions use fragments of 131,072 bytes with a shorter final fragment when necessary. Offsets are multiples of the fragment size. This keeps even arrays of three-digit JSON integers inside the encrypted 1 MiB frame. The full hash covers all fragments in order.

The standalone operator keeps the final verified fragment of the current read on its circuit. If the cache holding expires after the first fragment, the same buyer can finish the same order on that circuit while its quote remains live. Starting another read on that circuit replaces this buffer. Reconnecting requires available stock.

## Audit a selected inventory

An `archive/inventory/1` receipt binds the quote reference, inventory and total bytes. Its inventory identifies the customer, agreement, blocks and deadline. An auditor can select a signed receipt from a file or an authorized IDS item and buy the chosen samples by hash. The [audit example](../../applications/trust-share/README.md#audit-without-the-private-ticket) checks the holder signature, distinct samples and deadline. A matching report speaks only for the sampled blocks.

## Independent custody

A second operator can retain the same ciphertext under its own terms. Verify both hosts independently. Neither needs to know the original application ticket. The [file exit walkthrough](../../applications/trust-share/README.md#change-archive-hosts) takes the first host offline and reconstructs the file from the second with the original key.

## Run the conformance kit

The [same tests](../../features/services/archive_interop.feature) run against Rust and [Python with SQLite](../../interop/archive.py). Both use fresh participant credentials, circuit admission and independently signed inventory receipts. The Python operator pins credentials locally. Install Python 3 with sqlite3 and the system libsodium library.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_interop.feature features/services/block_market.feature features/services/archive_groups.feature
```

## Cost of a verified pickup

Measure time through decryption and full-file comparison with `python3 interop/experiment.py benchmark --binary target/release/trust-share --runs 3` after a release build. The driver compares reusing a circuit with opening a new one per block. Separate connection overhead from payload bytes when comparing operators.

## Read through a preferred tracker

See [costs and recovery times](../experiments/archive-trackers.md) before choosing the lease and the information to disclose.

An authorized IDS item reply can include `tracker_v1` beside its Archive link. Inspect `reader.tracker()`. To disclose the hosting relationship, create a fresh pool for one selected Archive and call `pool.tracked(hint)?` before copying the item. Add `.grouped(32)?` only if the reader also approves disclosing neighboring ciphertext addresses. A pool without either option discloses only requested hashes.

On the first cache miss, including an encrypted root, the pool sends `TrackV1` with `primary` and an optional signed `busy` notice. The Archive confirms `TrackingV1(primary)` only for a [configured context](../applications/tn-node.md#run-a-local-tracker). A circuit cannot change that selection. The Archive resolves the tracker through the IRS and uses [scoped keys](record-directory.md#local-tracking). Buyers share verified lookups for the same destination and key for up to 15 seconds, bounded by the earliest record expiry. A delivery quote checks actual stock. Only an accepted order can trigger a purchase. The [move scenario](../../features/services/archive_trackers.feature) exercises two independent inventories for identical ciphertext.

## Discover a pinned root

Call `pool.tracked(hint)?.merkle(edition.root())?` with one intermediary. The pool selects the tracker and sends `TrackRootV1(root)` before retrieval. The Archive requires [explicit policy](../applications/tn-node.md#run-a-local-tracker), replies with `TrackingRootV1(root)` and keeps that root for the circuit. Request the root and then its descendants in path order. The intermediary must be able to trace each miss from the root through its own verified manifest stock within the [scan limits](#check-local-merkle-stock). A cache hit under another context conveys no new publication rights.

Compute `merkle_key` as SHA-256 of ASCII `archive/merkle/1` followed by the 32 raw root bytes. Use that digest in the [scoped tracker key](record-directory.md#local-tracking). One supplier signs one directory record per key and active destination. The value consists of compact JSON bytes for `{"MerkleV1":mask}` using the [root mask fields](#check-local-merkle-stock) in order. The record implies possession of the root. A supplier can offer only manifest nodes. The tracker sees no child hashes or deeper masks. The [signed example](../../interop/merkle.py) uses the 4,097-position edition.

For a partial branch, ask the supplier directly for deeper coverage on the needed path. Check each response against the authenticated node and advertised offer. Prefer complete branches at equal prices. Check exact stock and terms before buying. A stale or malformed claim can leave a position unavailable even while the listing is live. Try another eligible supplier. A failure names the missing hash. Loss of the root requires withdrawal. See the [local recovery trial](../experiments/merkle-archives.md) for the interval between overload and a usable mirror.

## Link a ciphertext stream

A reader can instead call `pool.tracked(hint)?.resource(32, true)?` to let one Archive associate positions across the stream. The first argument is the mask width, 32 or 64. The second selects a second mask for completeness. This reveals the root, block count and the ordered addresses in each touched fragment. It can link two seeks far apart. The ordinary pool keeps this information private.

The [CAS reader](../../crates/trust-cas/src/read.rs) authenticates the index first. Root and continuation pages always use individual hashes. A child with no separate data sends no description. For each touched data fragment, send `DescribeResourceV1` with the ciphertext `root`, `layout` (data `blocks`, `width`, `double`), zero-based `first` position divisible by 64 and the next 64 `hashes` or all remaining hashes. The Archive checks the shape. Its `Described` reply gives the SHA-256 digest of the compact JSON pair `["archive/segment/1", segment]`. A fragment can cross an index page. It conveys no index key. At most four requested blocks enter the transfer window.

Hash ASCII `archive/resource/1` followed by the 32 raw ciphertext root bytes. Use that digest in the [tracker key](record-directory.md#local-tracking). One supplier submits one signed data value per stream and active tracker. The value contains the layout, presence bytes, optional complete bytes and the offer reference in [wire order](../../crates/trust-archive-contracts/src/resource.rs). The tracker receives neither the root nor the address list in that value.

For `N > 0` data blocks, position `i` sets bit `floor(i × min(N, width) / N)` in low-bit-first order. Presence means at least one verified position. Completeness requires every position in that range. A repeated hash can satisfy several known positions. Unknown positions cannot contribute to completeness. Clear unused bits, reject completeness without presence and withdraw an empty mask. The [independent generator](../../interop/archive_resources.py) covers short and uneven layouts.

For example, with 4,096 positions and 64 ranges, positions 0 through 63 share bit 0. Losing position 12 clears the complete bit at the next publication sweep. An earlier listing can remain visible until superseded or expired. The presence bit stays set until the last copy in the range leaves inventory. A buyer can try a complete range first among otherwise equivalent offers. Each supplier still has to quote the exact block in stock.
