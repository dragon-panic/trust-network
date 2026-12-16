# Paid storage and delivery

A publisher funds retention. A reader buys delivery. The same operator can earn both fees for one block, or earn a storage installment in a period with no downloads. Each obligation has a separate payer and signed evidence. [Run the walkthrough](cas-swarm-walkthrough.md) or [compare measured costs](../experiments/block-market.md).

## Finding and checking supply

A buyer can start with independent provider offers or use an optional [Directory](../services/record-directory.md) for expiring availability records. Check the provider credential and profile at the [IRS](../services/directory.md). A holding can disappear between lookup and purchase. Ask the selected provider for current terms by hash. Keep the stream key and audience decisions in the application.

The [CAS reader](../../crates/trust-cas/src/read.rs) opens the encrypted index and emits ordered ranges. It verifies ciphertext addresses and authenticates blocks before releasing plaintext. Repeated references keep their logical positions. The [scheduler](../../capabilities/swarm/src/download.rs) checks the local cache first, compares offers for missing blocks and uses bounded concurrent requests. On loss of coverage it reports the missing hash. Reuse the same session and exact stream to recheck the cache and resume.

## What can be charged

The [personal Archive client](../../crates/trust-archive-client/src/lib.rs) accepts zero-price quotes. For an explicit [paid Archive purchase](../services/archive.md#pay-for-delivery), each intermediary uses its own account and accepts the risk of an unacknowledged sale. The paid household trial uses the custody profile with its own [operator journal](../../capabilities/swarm/src/custody.rs) and [signed contracts](../../crates/trust-custody/src/lib.rs). It uses the common block quote and explicit funding, audit and clearing services. Supply only the sorted inventory and ciphertext for each placement. An operator can serve a verified subset under a new offer.

The buyer approves provider, hash, length, payout, price and expiry. The buyer's session reserves each order before dispatch, including index pages and retries. The custodian also checks available funds. A verified buyer acknowledgment and provider dispatch can settle once. A missing reply can leave money reserved. Reconcile the outstanding reference before buying again. The [agent](../applications/signing-agent.md#block-market-approvals) can sign typed requests without exposing a participant seed.

See the [custody scenarios](../../features/services/cas_swarm.feature) for expiry, refund and contested samples. The [Archive scenarios](../../features/services/block_market.feature) exercise independent suppliers, a coalesced cache fill, withdrawal and replacement. A reader that keeps a local copy takes on no obligation to supply other buyers.
