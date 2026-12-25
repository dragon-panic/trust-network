# 11. History, consistency and failure

[How the Trust Protocol works](README.md) · [Previous · Private data](privacy.md) · [Next · Recovery](recovery.md)

Mira corrects Friday’s directions. Her connection breaks before the Identity Data Service (IDS) replies. Jo reads the correction. By the time Mira reconnects, a second edit has arrived from her other device.

**Did the provider accept my edit?** Mira needs evidence of one decision. **What should Jo read today?** She needs the current record. The answers can name different revisions.

## Distinguish three counters

| Counter | Who advances it? | What changed? |
| --- | --- | --- |
| Credential revision | Identity Resolution Service (IRS) | The network recognizes a replacement signing key for Mira. |
| Assignment revision | IRS | The network changes which provider serves Mira’s notes collection. |
| Item revision | Assigned IDS | Mira creates, edits or removes one note. |

An ordinary edit does not change the assignment. Moving the collection preserves Friday’s revision. Changing a key leaves both numbers alone. A [signed receipt](signed-statements.md) lets Jo check which directory answer the provider used when it accepted the record.

## Recover a lost reply

Mira’s first device sends `Submit` under `ids/2`. It names the provider and current assignment revision, expects item revision 1 and carries her signed revision 2. The IDS checks the assignment, the recognized signing key, the caller’s authority, the [collection definition](data.md#what-does-the-ids-store) and the revision. If two different edits compete for revision 2, at most one wins.

Suppose the provider stays the same and Mira retains authority. The letters distinguish the signed records.

| Request at the IDS | Outcome |
| --- | --- |
| First device submits A, revision 2 | Provider accepts A. The reply is lost. |
| Second device reads A and submits B, revision 3 | Provider accepts B. |
| First device retries the exact submission of A | Provider returns the original exact reference to A. No second edit or change notice. |
| First device offers different bytes for revision 2 | Conflict. |
| Jo asks to `Read` the item | Provider returns B with its acceptance evidence. |

Keep the signed submission until the outcome is known. Encrypting the same [private value](privacy.md) again produces different bytes. Guessing a higher revision could overwrite B.

The service checks current authority on each attempt. A withdrawal can stop an authorized retry from succeeding. If circumstances change, a refusal today can leave the earlier outcome unknown. Other profiles use different [command identities and retry rules](../../protocols/service-profiles.md#recover-a-durable-command).

## Follow a changing view

Suppose Jo has permission to list an entire collection and subscribe to its changes. A cursor is an opaque value his client can return to the IDS to resume a particular view.

| Request | Inputs | What the IDS returns |
| --- | --- | --- |
| `Snapshot` | Target item, collection or filter within a collection | Cursor and, with read or list authority, the first page at that cutoff |
| `Continue` | Same target, original cursor and last page’s `next` key | Next page at the same cutoff |
| `Poll` | Target and saved cursor | Up to six notices in acceptance order and the cursor for the next poll |

Friday changes while Jo is reading page two. He finishes the original snapshot, then polls from its cursor. The correction appears in a notice with schema `ids/change/1`. It names the item, revision and kind of change. A notice alone gives him no record contents. Reading the current record separately can reveal an even later edit.

A notice can report `Created`, `Replaced`, `Removed` or `Left`. Suppose Jo follows a filtered set of invitations linking to Friday. Mira edits an invitation and takes out its only link to Friday. Jo receives `Left`. The invitation still exists.

Save each new cursor after processing its notices. Repeating a poll can repeat notices, so compare the item and revision before applying one twice. The cursor belongs to the caller, network, provider, assignment revision and target. After more than 64 matching changes or a move to another provider, take a fresh snapshot and reconcile it with the earlier view.

## Change providers

A [collection handoff](../../protocols/authorization.md#verify-a-collection-handoff) gives the two providers and the IRS a common cutoff.

1. The owner requests a `Checkpoint` naming the replacement. The old IDS freezes the collection and signs the definition digest, source, destination, count of accepted revisions and ordered history digest. The count includes removals across **all** items.
2. The owner obtains the history. The replacement verifies the records, receipts and checkpoint and signs an import decision identifying the checkpoint and verified revision.
3. The IRS checks both signatures, the destination, the previous assignment and the replacement’s readiness before approving `Switch`. Clients resolve the collection again, arrange access at the replacement and start fresh subscriptions.

A checkpoint with no destination allows a backup while edits continue. A copy through change 8 could be genuine and still omit the removal at change 9. That copy alone cannot authorize the switch.
