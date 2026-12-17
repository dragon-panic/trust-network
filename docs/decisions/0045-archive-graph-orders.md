# 0045. Buy one verified delivery or one seed term per graph order

Accepted on 2026-12-16.

Mira needs a signed answer to how long the last copy will survive. A delivery dispatch says nothing about tomorrow. Jo can buy a block at a time, but the per-block [custody evidence](0041-archive-payment-evidence.md) can cost more traffic than a small manifest.

## Decisions

- Keep per-block orders. Permit paid individual orders for the encoded sizes of public manifest nodes as well as the two stored leaf sizes. Keep the household profile limited to fixed-size blocks. Add separate, explicit orders for a bounded contiguous range, a whole graph and retention of a complete graph until an exclusive deadline. A publisher or its authorized IDS operator supplies original ciphertext under ordinary inventory agreements before arranging a seed. The IDS continues to accept ordinary publications without promising retention.
- Each party derives a bounded distinct inventory from verified public paths. The supplier signs the buyer, operation ID, root, selection, ceiling, acceptance deadline, price and inventory commitment. Charge delivery once per distinct data object. Include paths in that price. A seed term has a separate fixed fee. The seller decides whether to offer it. Cache hits and inquiries authorize no purchases.
- The buyer signs the exact quote and reserves its own test credits with the pinned custodian. Keep [upstream budgets](0039-archive-intermediaries.md) separate. Group orders use local stock. A seller verifies all required objects before accepting a term, logs the obligation atomically and signs the result. Renew with a new operation. Protect shared physical inventory until the last obligation expires.
- Settle a grouped delivery only after the buyer verifies all requested ciphertext and paths and acknowledges the signed service record. An incomplete order earns zero. The seller bears the unpaid cost of any incomplete transfer. For retention, the acknowledgment accepts a verified, signed storage obligation. Payment buys that promise up front. A later outage requires repair or replacement. This agreement provides no automatic compensation for default.
- Reconstruct the payment instruction at the clearer from the signed quote, approval, reservation, service record and acknowledgment. Reuse the existing idempotent custodian posting. Preserve the operation and evidence across uncertain replies. Never retry with a fresh approval just because a reply went missing.

## Consequences

Grouped settlement reduces the number of reservations and postings while increasing the seller's exposure. Larger requests must fit both participants' scan budgets. An operator can decline grouped orders and keep ordinary per-block service. A saved [operator backup](0038-operator-payload-recovery.md) restores direct IDS bytes. Recovering an exact pinned edition also requires the original manifest and ciphertext objects. Verify a replacement's inventory before retiring the old supplier.
