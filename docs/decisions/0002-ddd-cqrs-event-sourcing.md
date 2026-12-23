# 0002. Use domain-driven design, CQRS and event sourcing

Accepted on 2026-12-12.

Mira reserves 120 credits for an inspection. The runner inspects 45 KiB at two credits per KiB, and the reader signs for the result. The clearinghouse can now say the runner earned 90 credits. The custodian still holds all 120. Both accounts are accurate, even if the clearinghouse goes offline before the payment instruction arrives.

A single order status would hide that distinction. We need to know who made each decision, which facts justified it and what a participant can safely retry after losing a reply.

## Decisions

### Domain-driven design (DDD)

Define a bounded context around the decisions an authority can make and the language it uses to describe them. The runner accepts work, the clearinghouse determines earnings and the custodian posts funds. These boundaries guide the [workspace layout](0001-workspace.md). A crate or process boundary alone does not define a context.

Group state into an aggregate when its rules must hold across one atomic decision. Two orders competing for Mira's last credits must be checked against the same available balance. The custodian therefore decides both reservations against its own account history. Across contexts, exchange signed evidence and stable references. Each recipient checks the evidence against its own agreements and commits independently.

### Command Query Responsibility Segregation (CQRS)

Commands ask an authority to make a decision. Check authorization and enforce the aggregate's rules against current state. A successful command may return a signed receipt. For a retried posting, return the original receipt if the instruction matches and reject a conflicting instruction for the same order.

Queries answer questions without changing domain state or appending events. Shape the read model for the question. For example, [`Payment::balance`](../../services/payment/src/lib.rs) projects one participant's available and reserved credits. The command handler must still check the balance when deciding a reservation, since another command may have spent it in the meantime. Both paths can share a process and a store.

### Event sourcing

Use an ordered, provider-owned stream of immutable domain events as the source of truth for durable aggregate state. In the [Rust event store](../../crates/trust-store/src/lib.rs), `Stream::decide` holds the stream's write lock while it reconstructs current state, evaluates the command and commits any resulting event. Applying events during replay must be deterministic and must never repeat an external action.

The [clearinghouse](../../services/clearing/src/lib.rs) records `FeeEarned` and returns a signed instruction. When the [custodian](../../services/payment/src/lib.rs) accepts it, `FundsPosted` records the 90-credit payment and the release of the remaining 30. Replaying either stream reconstructs that provider's decision. Only the signed instruction needs to cross the boundary to request payment.

Keep journals private to their owners. Treat [snapshots and cached projections](../../crates/trust-store/src/projection.rs) as disposable. Preserve the meaning of committed events as schemas evolve. Record corrections as new events. Stateless calculations, ciphertext blocks and private keys do not need event streams of their own.

[ADR 0073](0073-ids-contributions.md#retention-and-provider-recovery) permits the ordered IDS log to replace a prefix with a signed authoritative event. Its logical head and outstanding decisions survive physical repacking. Other aggregates keep complete journals.

## Consequences

An earned fee can remain unpaid. Clients need to distinguish those states, retain the evidence needed to resume and reuse the original order reference on retry. Each provider can recover from its own journal without coordinating a global rollback.

Replay costs grow with history. A cached projection can shorten recovery, but it must agree with full replay. A revision gap makes the reconstructed balance unreliable, so the affected query must fail. Other authorities can continue answering from their own intact histories.

The [payment scenarios](../../features/services/accounts.feature) exercise competing reservations and duplicate instructions. The [event history scenarios](../../features/network/event_history.feature) check restart, read-only queries and gaps. The [operator scenarios](../../features/services/media_operators.feature) check recovery after a projection is lost or damaged.
