# 11. History, consistency and failure

[Reference implementation](README.md) · [Protocol](../internals/consistency.md) · [Previous · Private data](privacy.md) · [Next · Recovery](recovery.md)

Mira changes Friday’s directions to “Meet at the north gate”. The connection breaks. Did the edit arrive? Jo reads the new directions before Mira sees a success message. By the time she reconnects, her other installation may have corrected them again.

Mira’s client needs to answer two questions. **Did the provider accept my edit?** That takes evidence of a particular decision. **What should Jo read today?** That takes a fresh look at the current state.

## What belongs under one lock?

The [identity service](../../../services/identity/src/collections.rs) gives an ordinary collection one journal. The journal records accepted revisions, grants and withdrawals together. A withdrawal and an edit relying on the grant have a definite order at this provider. Mira’s calendar at another provider has a different journal. Neither provider takes a lock on the other’s history.

This is the design behind [commands, queries and event sourcing](../../decisions/0002-ddd-cqrs-event-sourcing.md). A command asks the provider to decide something. An event records a decision it actually made. A query can calculate an answer by replaying those events. For example, the current Friday note is a view of one key within a longer collection history.

Follow `Request::Submit` into [`Stream::decide`](../../../crates/trust-store/src/lib.rs). The IDS has already checked the destination, assignment revision and owner signature. Under the stream’s exclusive lock, the store reconstructs the current state. The handler checks that the collection is active, that the caller can submit this item and that the definition accepts the record. Then it looks for an earlier decision about this item and revision.

```text
Friday at revision 1
  │
  ├─ submit signed A for revision 2    append Accepted(A)
  │                                    reply lost
  ├─ submit signed B for revision 3    append Accepted(B)
  ├─ retry the exact signed A          return A’s reference
  ├─ submit a different revision 2     reject the conflict
  └─ read Friday                       return B
```

For a new revision the handler checks the latest accepted revision and quota, then returns an event and a reply. An identical authorized retry returns `None` for the event. That order matters. Testing the latest revision first would reject A after B. Counting every attempt as an edit would charge the collection twice for a dropped reply.

Preserve the exact signed proposal before dispatch. For a private value, encrypting the same words again produces different bytes. A client that increments the revision to get past a conflict risks overwriting B with the old directions. [ADR 0074](../../decisions/0074-command-idempotency.md) explains how to choose a retry identity when there is no natural item and revision.

## Restart from committed events

For an ordinary stream, [`atomic_write`](../../../crates/trust-store/src/lib.rs) writes and syncs a temporary file, installs it with a hard link under a fresh numbered name, then syncs the directory. The [journal reader](../../../crates/trust-store/src/journal.rs) can ignore an unfinished `.pending` file. If it finds `00000000000000000002.json` without the first event, it cannot safely reconstruct the state. A missing **last** file is harder to detect. A shorter consecutive history can look complete without independent evidence of a later decision.

Replay uses `Aggregate::apply` to rebuild state. Keep external actions out of that function. Reconstructing a reservation must never send a second payment. A [cached projection](../../../crates/trust-store/src/projection.rs) can save replay time. It is disposable. Streams that [retire old contributions](../../decisions/0073-ids-contributions.md) use explicit journal bounds and a replacement event to preserve the logical position.

## Follow a changing view

An IDS subscriber takes a [snapshot with a cursor](../../services/identity.md#follow-changes). Finish its pages at that cutoff, then poll from the cursor to catch edits made while paging. Save the returned cursor after processing the notices. A crash can repeat notices, so deduplicate by item and revision. After more than 64 matching changes or a move to another provider, reconcile against a fresh snapshot. Keep separate cursors for separate collections and mark gaps where a source is unavailable.

## Try two interrupted providers

With the [offline programs](../../../CONTRIBUTING.md#choose-checks) ready, run

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/event_history.feature
```

The [test steps](../../../tests/acceptance/history.rs) leave partial files at a job runner and a payment provider. After restart, retries and queries leave the event counts unchanged. Then the test removes the runner’s first committed event. The runner reports a gap. The custodian can still account for 120 reserved credits. Each answer rests on the history of the authority that gave it.
