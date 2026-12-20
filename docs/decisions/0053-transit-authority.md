# 0053. Keep transit authority and spending at their respective operators

Accepted on 2026-12-19.

A workshop can authorize one relay while buying an alternative path from another carrier. Two laptops may compete for the same last five cents. Neither a copy of an offer nor a valid service circuit tells a forwarding node how much authority remains.

## Decisions

A relay terminates the two neighbor connections and [forwards](../../crates/trust-transport/src/link/forward.rs) complete, checked frames with local labels. It never terminates the service TLS session. The standing agreement names the approved manager and neighbor. The [management circuit](../../services/runtime/src/transit/management.rs) accepts one scope-limited, signed activation. The relay checks both host paths before confirming. A later frame still requires live authority. Give bootstrap traffic its own limited allowance.

For purchased transit, serialize commitments at the workshop in [one stream per delegation](../../services/runtime/src/transit/budget.rs). Count all outstanding holds and final charges. Require the workshop's signed commitment covering the buyer's acceptance and the provider's original offer. The operator selects the management key independently. Serialize quota admission, path changes and withdrawal in the [provider's pool journal](../../services/runtime/src/transit/carrier.rs). Keep authenticated link handles process-local.

Use the downstream service TLS payload accepted for forwarding as the metered unit. Count each complete in-sequence frame after checking binding, lease and quota. Exclude link headers, QUIC retransmissions, the return request and management traffic. One cent per decimal GB is one nanocent per payload byte. Close an order with the provider's signed cumulative reading. A reservation remains unavailable until that reading arrives. [Archive purchases](0041-archive-payment-evidence.md) and screening credit have their own evidence.

## Consequences

A buyer can lose an answer without losing the reservation. A duplicate settlement cannot spend the same cents again. Disconnected devices can only rely on separately reserved orders. A provider can legitimately meter more than the player verifies. A frame accepted before failure can be billable even if delivery stops. Keep interface counters, provider admissions, verified blocks and completed output separate.

The [lab](../experiments/virtual-links.md#carry-the-note-through-the-relay) uses a disposable, free standing agreement. The [metered examples](../../features/network/transit.feature) use independent owner journals with controlled counters. Ending the disposable lab cannot provide settlement evidence.
