# 0098. Allow local group paths for channel readers

Accepted on 2026-12-24. Extends [direct groups](0089-network-grants.md), [workshop channels](0093-private-channels.md) and [local visits](0097-local-sponsorship.md).

## Problem

Lee has a personal workshop seat and a second seat through Visiting Students. Ending one should leave the other in effect. An instructor who includes Visiting Students in Thursday Class must be able to explain which other channels that change affects. Automatically following every group GUID in every roster could let a visitor publish, inspect rosters or acquire someone else's editor grant.

## Decision

Require two signed choices. Add `{"Nest":{"group":guid,"enabled":true}}` to the [group changes](../../crates/trust-protocol/src/group.rs) under `tn/group/1`. The enclosing change binds the parent, workshop credential, provider, actor and revision. Only the parent group itself may act, under SetAccess. Use false to remove the edge. Keep edges separate from direct seats. Add an optional final `nested` boolean to a [channel group](../../crates/trust-protocol/src/channel.rs) in `tn/channel/1`. Omission means direct only. Encode true only on reader groups assigned to the channel control IDS. The [independent example](../../interop/channels.py) covers both changes. Existing direct signatures keep their bytes.

Use the [local reader check](../../services/identity/src/group/nested.rs) only at the workshop control IDS. Resolve each visited group against the pinned workshop's own IRS, require its original assignment to that IDS and check the operator's CheckMember permission there. A foreign assertion supplies no edge. Every GUID refers to a local identity, including a visitor whose sponsored local seat has its own deadline. Never ask the sponsor. Keep ordinary eligibility queries, roster listings, posting, following and collection editor grants direct.

Search breadth first in GUID order. Limit each parent to 16 children and each nested root to 16 distinct visited groups including itself. Skip cycles. Stop at a positive seat and recheck the revisions of the path before relying on it. A changed path, unknown assignment, missing permission or exhausted budget supplies no authority. An independent qualifying path or personal grant may still suffice. An operation already checked can finish.

## Rationale and consequences

Bounded traversal reads fresh local state and has no membership cache to invalidate after removal or expiration. It can cost several private IRS lookups and can miss a valid seat beyond the budget. The IDS learns the groups it checks and the subject. A parent can delegate future admission decisions to its children. A channel that opts in accepts that consequence. The [workshop scenario](../../features/services/channels.feature) checks that this delegation stays within reading. The [index comparison](../experiments/nested-readers.md) measures the tradeoff for a local workload.
