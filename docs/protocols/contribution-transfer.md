# Move a frozen contribution log

Mira’s phone missed the reply for batch seven. The log has since replaced the week’s observations with a signed total. The old IDS can still attest to the digest it accepted until the retry deadline. Moving the total and that receipt lets Mira settle the retry without uploading a second week of observations. The total alone cannot answer the phone’s question.

## Agree on the cutoff

These are [local operator methods](../../services/identity/src/collections/contributions/transfer.rs) for an [ordered contribution collection](../services/identity.md#contribute-an-ordered-batch). Keep the package private. It includes retained batches, stream identities, timing, policy and gaps. The [ordinary IDS handoff](../services/identity.md#move-a-collection-and-reopen-it) has separate records and requires complete history.

1. Enroll the destination with the IRS, check its capacity and select an empty destination for this collection. Finish or cancel any pending summary. The owner signs a `Freeze` against the exact current index with the replacement's full locator. The source commits this as its last change. A stale head requires another review. A freeze without a destination cannot authorize an export.
2. Call `Collections::export_contributions(collection, resolve)` at the source. Save the signed checkpoint independently. The source can reproduce the package while the assignment is current. Each operator method takes a resolver for fresh network-signed answers to private collection lookups. The destination may need temporary permission to locate the source.
3. Call `Collections::import_contributions(package, resolve)` at the destination. Verify the returned checkpoint against the saved one and check both attestations with `Handoff::destination(network.id, &source)`. A failure before installation can leave staged files. Retry the identical package. A lost import reply can be recovered the same way even after the switch. A retry never reinstalls a retired payload.
4. Give only the handoff to the [directory](../../services/directory/src/lib.rs). Call `Directory::switch_contributions(admin, evidence)`. The IRS checks the two signatures, the replacement credential and the exact previous assignment. It advances that assignment revision once. Retrying with the same evidence returns the signed placement.
5. Resolve again and authorize fresh writers and readers. If the source froze at 47, the destination starts at 47. Its first new change takes 48. Neither import nor reassignment consumes a collection index. Clients need new cursors. An interrupted move leaves the source frozen and the replacement unable to admit writes until the switch.

## Verify the evidence

Both [statements](../../crates/trust-protocol/src/contributions/transfer.rs) use the [signed JSON envelope](authorization.md). Fields appear in the order shown.

| Schema | Signed body | Signer |
| --- | --- | --- |
| `ids-contributions/checkpoint/1` | `network, collection, source, destination, index, state` | Assigned source IDS |
| `ids-contributions/import/1` | `checkpoint, verified_index` | Selected destination IDS |

The source assignment includes the collection ID, locator and assignment revision. The destination is a locator. The import references the SHA-256 of the entire compact signed checkpoint and repeats its final index. The IRS accepts one handoff per collection and source revision across both kinds of transfer.

The private package contains `checkpoint, snapshot, batches`. The `state` digest covers the exact bytes of the compact JSON [log snapshot](../../services/identity/src/collections/contributions.rs). Maps encode as ordered key-value pairs. The destination re-encodes the decoded snapshot and requires byte equality. The snapshot includes the owner-signed freeze and corresponding source decision, route, head, policy revision, retention terms, retirement evidence, summary metadata and ordered acceptance records. It omits previous imports, readers and unrelated administrative decisions. Historical writer grants identify closed generations and carry no live rights. Their accepted and retired cutoffs prevent reuse.

For each writer the retained sequences must run from one past its retired cutoff through its accepted cutoff. Each retained batch must match the next entry in collection order, including its grant, writer, sequence, accepting route, byte count and signed receipt digest. Verify the original provider receipt, owner signature and member signatures. Contributions contain inline values. The receipt digest commits to their backing bytes. A compacted checkpoint attests to the retained view. It cannot reconstruct discarded observations or prove that a summary was calculated correctly. As with [other handoffs](../decisions/0005-collection-resolution.md#move-one-collection-at-a-time), continuity relies on honest provider testimony.

To reconcile the phone, the local operator passes its exact signed batch to `Collections::recover_contribution(&batch, resolve)` at the assigned IDS. Compare the receipt with the saved batch under the original provider key. Expired or missing evidence leaves the outcome unresolved. Keep the uncertain range visible and avoid automatic resubmission under a new identity.

## Reproduce the attestations

The [independent example](../../interop/contribution_transfer.py) signs a synthetic state digest and the matching import. The IDS test also exercises retained bytes, interruption and retry.

```sh
python3 -B interop/contribution_transfer.py | cmp - interop/contribution_transfer.json
cargo test --locked --offline -p trust-protocol -p trust-directory --lib contribution
cargo test --locked --offline -p trust-identity --lib contributions::transfer
```
