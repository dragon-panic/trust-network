# Archive service

A block is 1 to 262,144 bytes addressed by SHA-256. The [Archive profile](../../crates/trust-protocol/src/profiles.rs) is `content-archive/2`. Anyone admitted to the service who knows the hash can buy an available block. Encrypt private bytes before putting them here. Keep keys with the people who should have them.

## Reading encrypted blocks

The [SDK](../../crates/trust-archive-client/src/lib.rs) can buy a block using a pinned IRS, a signer, a supplier GUID and a hash. Call `network.locate(id, profiles::ARCHIVE)`, pass its credential to `archive::open`, then call `buy(hash)`. The default client rejects nonzero prices. It verifies the quote and dispatch signatures, order, buyer, deadline, byte count, offsets and final hash. A buyer needs neither an IDS assignment nor a Directory. An [IDS item](identity.md) can supply the initial provider and encrypted index to an authorized reader.

Optional [Directory](record-directory.md) records use SHA-256 of the concatenation of ASCII `archive/availability/1` and the 32 raw hash bytes. The publisher signs the provider GUID, hash and offer reference as an opaque JSON value. Pass a verified directory client to `archive::discover` with a page budget. `buy_advertised` checks the current IRS route, presence and offer again. A stale advertisement cannot restore a withdrawn route.

## Authority and ordering

A holder quotes retention for a sorted, distinct set of hashes and lengths through an exclusive Unix second. The customer accepts the signed quote and uploads only missing blocks. Partial uploads are private to that agreement. The holder checks each hash before issuing a signed inventory. The [Rust host](../../services/archive/src/market.rs) limits physical capacity, preserves overlapping live commitments and reclaims expired staging. A receipt proves acceptance. Check actual availability separately.

Reuse the deposit ID, exact inventory and term on retry. The client splits large deposits into batches of at most 512, checks each receipt against its subset and recovers committed batches through Status. A changed inventory under a committed ID fails. A failure in a later batch leaves prior terms in effect.

Delivery has its own signed quote and order. A dispatch binds buyer, order, quote reference, block and timestamp. The provider commits before returning the first part. Repeat the order under the same live quote to resume. A different quote under that order fails. A dispatch alone cannot establish that the buyer verified the bytes. The [paid trial](../architecture/cas-swarm-walkthrough.md) distinguishes a funded order, a verified acknowledgment and settlement.

## Wire contract

Use an authenticated [circuit](../architecture/transport.md) with the exact service profile. [Signed examples](../../interop/vectors.json) exercise the typed field order and reference hashes. Queries are `Have(hash)`, `DeliveryQuote(hash)`, `StorageQuote(retention)` and `Status(agreement)`. Commands are `Accept(quote)`, `Put`, `Finish(agreement)` and `Fetch`. See the [request and reply types](../../crates/trust-archive-contracts/src/market.rs) and [independent client](../../interop/control.py).

Both directions use fragments of 131,072 bytes with a shorter final fragment when necessary. Offsets are multiples of the fragment size. This keeps even arrays of three-digit JSON integers inside the encrypted 1 MiB frame. The full hash covers all fragments in order.

## Audit a selected inventory

An `archive/inventory/1` receipt binds the quote reference, inventory and total bytes. Its inventory identifies the customer, agreement, blocks and deadline. An auditor can select a signed receipt from a file or an authorized IDS item and buy the chosen samples by hash. The [audit example](../../applications/trust-share/README.md#audit-without-the-private-ticket) checks the holder signature, distinct samples and deadline. A matching report speaks only for the sampled blocks.

## Independent custody

A second operator can retain the same ciphertext under its own terms. Verify both hosts independently. Neither needs to know the original application ticket. The [file exit walkthrough](../../README.md#change-archive-hosts) takes the first host offline and reconstructs the file from the second with the original key.

## Run the conformance kit

The [same tests](../../features/services/archive_interop.feature) run against Rust and [Python with SQLite](../../interop/archive.py). Both use fresh participant credentials, circuit admission and independently signed inventory receipts. The Python operator pins credentials locally. Install Python 3 with sqlite3 and the system libsodium library.

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/services/archive_interop.feature features/services/block_market.feature
```

## Cost of a verified pickup

Measure time through decryption and full-file comparison with `python3 interop/experiment.py benchmark --binary target/release/trust-share --runs 3` after a release build. The driver compares reusing a circuit with opening a new one per block. Separate connection overhead from payload bytes when comparing operators.
