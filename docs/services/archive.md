# Archive service

A block is 1 to 262,144 bytes addressed by SHA-256. The [Archive profile](../../crates/trust-protocol/src/profiles.rs) is `content-archive/3`. Anyone admitted to the service who knows the hash can buy an available block. Encrypt private bytes before putting them here. Keep keys with the people who should have them.

## Reading encrypted blocks

The [SDK](../../crates/trust-archive-client/src/lib.rs) can buy a block using a pinned IRS, a signer, a supplier GUID and a hash. Call `network.locate(id, profiles::ARCHIVE)`, pass its credential to `archive::open`, then call `buy(hash)`. The default client rejects nonzero prices. It verifies the quote and dispatch signatures, order, buyer, deadline, byte count, offsets and final hash. A buyer needs neither an IDS assignment nor a Directory. An [IDS item](identity.md) can supply the initial provider and encrypted index to an authorized reader.

If the link names Y and the reader chooses X, use `archive::Pool::connect(&network, &buyer, y, &[x], &())`. Only X receives the reader's block requests. Include Y in the selected list only if the reader agrees to contact Y directly. A miss at X can disclose the hash to its [configured suppliers](../applications/tn-node.md#buy-missing-blocks) even if the reader declines the quote. They see X's credential. Timing and hashes can still correlate requests.

Optional [Directory](record-directory.md) records use SHA-256 of the concatenation of ASCII `archive/availability/1` and the 32 raw hash bytes. The publisher signs the provider GUID, hash and offer reference as an opaque JSON value. Pass a verified directory client to `archive::discover` with a page budget. `buy_advertised` checks the current IRS route, presence and offer again. A stale advertisement cannot restore a withdrawn route.

An operator can [publish automatically](../applications/tn-node.md#discover-and-advertise-holdings). If Jo plays the opening through X, X can retain and advertise just the verified blocks it bought. Lee can choose Z, which discovers X and buys as Z. Jo and Lee need no public inventory. Their operators know which hashes they requested. The [listening scenario](../../features/services/block_market.feature) tests publication after a Directory outage and checks that neither operator acquired the remaining recording.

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

## Wire contract

Use an authenticated [circuit](../architecture/transport.md) with the exact service profile. [Signed examples](../../interop/vectors.json) exercise the typed field order and reference hashes. Queries are `Have(hash)`, `StockQuote(hash)`, `DeliveryQuote(hash)`, `StorageQuote(retention)` and `Status(agreement)`. Commands are `TrackV1(hint)`, `Describe(group)`, `Accept(quote)`, `Put`, `Finish(agreement)`, `Fetch`, `FundedFetch` and `Settle`. See the [request and reply types](../../crates/trust-archive-contracts/src/market.rs) and [independent client](../../interop/control.py).

`Have` reports verified local holdings. Both quote queries return a signed `archive/delivery-quote/2` containing `block`, `supply` and `terms`, in that order. `StockQuote` permits only `Stock`. If the holding disappears, fetching against that quote fails. `DeliveryQuote` also permits `OnDemand`. X may check suppliers for a price and length, but only a valid first `Fetch` or `FundedFetch` can start a purchase. X requests `StockQuote` upstream, so two Archives looking to each other for the same missing hash stop after one hop.

Both directions use fragments of 131,072 bytes with a shorter final fragment when necessary. Offsets are multiples of the fragment size. This keeps even arrays of three-digit JSON integers inside the encrypted 1 MiB frame. The full hash covers all fragments in order.

The standalone operator keeps the final verified fragment of the current read on its circuit. If the cache holding expires after the first fragment, the same buyer can finish the same order on that circuit while its quote remains live. Starting another read on that circuit replaces this buffer. Reconnecting requires available stock.

## Audit a selected inventory

An `archive/inventory/1` receipt binds the quote reference, inventory and total bytes. Its inventory identifies the customer, agreement, blocks and deadline. An auditor can select a signed receipt from a file or an authorized IDS item and buy the chosen samples by hash. The [audit example](../../applications/trust-share/README.md#audit-without-the-private-ticket) checks the holder signature, distinct samples and deadline. A matching report speaks only for the sampled blocks.

## Independent custody

A second operator can retain the same ciphertext under its own terms. Verify both hosts independently. Neither needs to know the original application ticket. The [file exit walkthrough](../../README.md#change-archive-hosts) takes the first host offline and reconstructs the file from the second with the original key.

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

## Link a ciphertext stream

A reader can instead call `pool.tracked(hint)?.resource(32, true)?` to let one Archive associate positions across the stream. The first argument is the mask width, 32 or 64. The second selects a second mask for completeness. This reveals the root, block count and the ordered addresses in each touched fragment. It can link two seeks far apart. The ordinary pool keeps this information private.

The [CAS reader](../../crates/trust-cas/src/read.rs) authenticates the index first. Root and continuation pages always use individual hashes. A child with no separate data sends no description. For each touched data fragment, send `DescribeResourceV1` with the ciphertext `root`, `layout` (data `blocks`, `width`, `double`), zero-based `first` position divisible by 64 and the next 64 `hashes` or all remaining hashes. The Archive checks the shape. Its `Described` reply gives the SHA-256 digest of the compact JSON pair `["archive/segment/1", segment]`. A fragment can cross an index page. It conveys no index key. At most four requested blocks enter the transfer window.

Hash ASCII `archive/resource/1` followed by the 32 raw ciphertext root bytes. Use that digest in the [tracker key](record-directory.md#local-tracking). One supplier submits one signed data value per stream and active tracker. The value contains the layout, presence bytes, optional complete bytes and the offer reference in [wire order](../../crates/trust-archive-contracts/src/resource.rs). The tracker receives neither the root nor the address list in that value.

For `N > 0` data blocks, position `i` sets bit `floor(i × min(N, width) / N)` in low-bit-first order. Presence means at least one verified position. Completeness requires every position in that range. A repeated hash can satisfy several known positions. Unknown positions cannot contribute to completeness. Clear unused bits, reject completeness without presence and withdraw an empty mask. The [independent generator](../../interop/archive_resources.py) covers short and uneven layouts.

For example, with 4,096 positions and 64 ranges, positions 0 through 63 share bit 0. Losing position 12 clears the complete bit at the next publication sweep. An earlier listing can remain visible until superseded or expired. The presence bit stays set until the last copy in the range leaves inventory. A buyer can try a complete range first among otherwise equivalent offers. Each supplier still has to quote the exact block in stock.
