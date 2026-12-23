# 0074. Give each durable command a stable identity

Accepted on 2026-12-22 as the default for new durable commands. Extends [commands and event sourcing](0002-ddd-cqrs-event-sourcing.md). The [review of existing commands](../../plans/command-retries.md) tracks adoption.

## Problem

Mira allows a lookup. The directory commits it but the reply goes missing. She withdraws access. A delayed copy of the first request arrives. Comparing the requested value with today's setting makes that old request look like a fresh decision to allow the lookup.

The [event store](../../crates/trust-store/src/lib.rs) serializes decisions and can return a reply without appending an event. Only the command handler knows whether two requests represent one decision. Replaying committed events and retrying a command are separate problems.

## Decision

- Make idempotency the default for every command with a durable effect, including local operator commands. Document identity, scope, result, retention and any exception in the [operation contract](../protocols/service-profiles.md). A query that also consumes an allowance needs an identified command for that effect.
- Choose the identity before the first attempt. Persist the intended instruction and identity before sending whenever the caller must survive a restart. Reuse an existing stable key such as an IDS item and revision or a payment order when it uniquely identifies the intent. Otherwise assign an explicit operation ID. Two intentional credits for the same amount need different IDs.
- Bind the identity to the authority, operation and resource scope and compare the exact consequential inputs, including terms and expected revision. Authenticate those fields with the command. Exclude transport challenges, connections and attempt IDs. Check authorization to act or recover evidence independently. A known ID grants nothing.
- Under one decision lock, look up the identity before testing preconditions for a *new* effect. An identical retry returns the recorded logical outcome without another domain change. Reuse with different inputs conflicts. For a new ID, enforce current preconditions, including an expected revision where stale intent matters. Commit enough information to reconstruct the decision in the same durable transition as its effects. Remember successful no-ops too. Specify which refusals consume an ID.
- Keep a position assigned at commit separate from the caller's operation ID. An authorized retry recovers the original position where visible, even after later commits. See [ordering within an IDS collection](0073-ids-contributions.md#order-within-a-collection).
- Give downstream effects stable identities derived from the original instruction and the distinct step. Persist pending work, retry with the same identity and reconcile lost replies. Replaying a journal or rebuilding a projection must never repeat an external action.
- State how long exact recovery is available. After detail expires, reject retired identities using durable cutoffs or closed generations. Carry that protection across compaction and handoff. When the original result is unavailable, report uncertainty. A fresh read of current state can answer a different question.

## Rationale and consequences

The [IDS revision check](../../services/identity/src/collections.rs) and [payment posting](../../services/payment/src/lib.rs) already use domain identities. A universal random field on every message would duplicate some of them and still leave callers able to invent fresh retries. A common test should drop the reply, restart, interleave a later decision, retry concurrently, then change one input under the original identity. Check receipts, domain events and downstream effects separately.

Keep the identity of an [activity observation](0072-application-permissions.md) distinct from the identity of the command. Multiple attempts are useful evidence. None may repeat a committed effect. The [IDS contribution proposal](0073-ids-contributions.md) needs this guarantee even after the original data has been retired.

The [permission tests](../../tests/integration/authorization/permits.rs) recover a signed allow while the service still denies access. The [account scenarios](../../features/services/accounts.feature) check the same distinction for money and disputes. The [Friday exercise](../../tests/acceptance/tn/notes/retry.rs) discards an encrypted reply before the SDK can process it. Retaining exact outcomes grows the journal and its in-memory index. A provider introducing retirement must specify the replacement protection before discarding them.
