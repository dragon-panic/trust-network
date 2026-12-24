# 0073. Authorize, order and retain owner-signed contributions

Accepted on 2026-12-22 for [ordered contributions](../services/identity.md#contribute-an-ordered-batch) on explicitly selected local IDS collections. Includes [prefix retirement](../services/identity.md#retain-or-summarize-a-prefix) and [verified local movement](../protocols/contribution-transfer.md). Extends [typed resources](0004-profile-resources.md), [collection assignment](0005-collection-resolution.md) and [private storage](0017-private-collections.md) for a new collection model.

[ADR 0089](0089-network-grants.md) binds grants to the network credential and defines direct group membership checks.

[ADR 0093](0093-private-channels.md) applies these decisions to private author streams under a workshop policy.

## Problem

A phone should be able to contribute observations to its owner's activity history without reading other devices' records or holding the owner's signing key. A participant may want to keep totals long after discarding the observations. Today's [collection](../../services/identity/src/collections.rs) checks owner-signed revisions and retains them for retries and [complete transfers](../../crates/trust-protocol/src/resources/transfer.rs). A shorter history changes what a provider can prove after a lost reply.

## Decision

- Offer contributions in an explicitly selected collection model under a versioned IDS profile. Preserve existing conditional writes, signature requirements and complete-history checkpoints for ordinary collections. A provider that lacks the new model cannot silently substitute ordinary owner writes.
- Try [application-scoped grants](../../plans/ids-collections.md#scope-a-grant-to-an-application) on ordinary collections first. Compare a dedicated delegate under [ADR 0072](0072-application-permissions.md) with [restricted owner circuits](0075-profile-capabilities.md). Require the IDS to enforce the circuit limit independently of underlying rights. Keep the local application binding out of the signed grant.
- Require the collection identity's signature on every accepted resource under [ADR 0004](0004-profile-resources.md). A contributor can sign its observation for attribution. A trusted owner signer must still sign the exact IDS record containing it. Check the authenticated submitter's authority independently. A grant permits delivery and cannot substitute for the record signature. Keep [grant withdrawal](0007-service-revocation.md), credential recognition, discovery and key access distinct.
- Admit bounded batches atomically under the [stable command identity decision](0074-command-idempotency.md). Preserve acceptance evidence for a stated retry interval. Retain enough ordering information to prevent retired submissions from reappearing even when the original receipt is unavailable. Report an unresolved outcome honestly.
- Bind retention and compaction to explicit terms and verified cutoffs. Keep semantic interpretation of encrypted content with authorized clients. Transfer evidence of retained ranges, replacements, omissions and retry boundaries when moving providers. Separate storage reclamation from a provider's promises about deletion. Preserve the authority's [internal journal](0002-ddd-cqrs-event-sourcing.md) independently of the user's view.
- Use a private collection for the durable observations in [ADR 0072](0072-application-permissions.md). Leave session observation, mandatory custody audit, application policy and recovery journals independent. Keep [Archive backing](0032-ids-stream-references.md) optional.

## Order within a collection

Give each collection one **commit index** shared by all writers. Scope it to the pinned network, owner subject and collection ID. The [assigned IDS](0005-collection-resolution.md) serializes decisions for that collection. Start at zero before creation. Each new state change advances the index by exactly one. Include grants, withdrawals, policy changes, contributions, retirement and the final freeze. Queries, refusals, retries and successful no-ops leave it unchanged. Remember a successful no-op for retry purposes.

Commit the command identity, request commitment, result and assigned index together with the change. An atomic batch takes one index. Order its members by their position in the signed batch. The owner signs the instruction before submission. The IDS attests to the resulting order. Readers replay the same committed order even when concurrent requests could have won the race either way.

| Value | Who chooses it | Question it answers |
| --- | --- | --- |
| Stable operation ID | Caller, before the first attempt | Is this the same instruction as an earlier attempt? |
| Expected revision or index | Caller, when the instruction depends on a prior state | Is it still safe to apply this change? |
| Commit index | Assigned IDS, at commit | Which change came first in this collection? |

An offline phone can generate a time-ordered GUID on Monday and deliver it on Friday. Sorting by that GUID could put the write ahead of Thursday's withdrawal. Check the grant at admission. A writer's own sequence can detect missing submissions from that writer. Neither its clock nor its sequence establishes order across writers.

Allow independent contributions without requiring the writer to read the collection head. When an instruction depends on the whole collection, bind the expected previous index to the signed command. Use a narrower precondition where only one item or policy matters. Check authorized retries before evaluating a new change against current state. After a definitive stale rejection, reread and reassess. A changed precondition requires a new signed instruction and ID. A missing reply requires recovery under the original ID.

Keep raw indexes private to callers entitled to see all collection changes. Two numbered receipts can reveal intervening activity. Give limited writers evidence for their own submissions and [filtered readers opaque cursors](../services/identity.md#follow-one-writer). Issue separate rights for digest notices and signed batch reads. Maintain the order of visible changes. Indexes from different collections have no common ordering.

Preserve the last committed index across compaction and handoff. The source stops accepting changes at its signed freeze index. Import installs that position once. After the assignment switches, the destination's first change takes the successor. Keep an uncertain restore suspended. A provider's signature identifies who attested to an order. Conflicting histories still require reconciliation.

## Retention and provider recovery

Separate acceptance of a prepared summary from activation. Bind a single replacement stream to the owner's approved digest and range. Until retirement commits, a reader uses the previous detail. Check the same policy revision and input commitments at retirement. A concurrent append beyond the cutoff stays independent. Record a gap when the policy permits retirement without replacement. Retirement changes the cursor of an affected view.

An operator can [repack a private journal](../../crates/trust-store/src/journal.rs) into a signed base event under the stream lock. Publishing the interval of authoritative events replaces its prefix. Preserve the logical index, writer generations, recovery commitments and pending work. A disposable projection cannot take this role. Verify retained files before repacking. Collect unreachable files separately under the lock. A crash can leave extra bytes without making them readable through the IDS.

The source and destination sign [different statements](../protocols/contribution-transfer.md#verify-the-evidence) about a final freeze. The replacement retains historical signatures and closed writer cutoffs. Its first new change must pass the assignment check. An operator recovering a receipt can confirm only the original signed batch within the applicable retry interval.

## Rationale and consequences

The owner can replace the writer, viewer or IDS independently. Without access to an authorized owner signer a device can queue observations, but cannot complete a fresh write. A device can deliver an already signed record while the owner signer is offline, subject to current checks. The provider can enforce storage limits over sealed values but cannot vouch for their meaning. An authorized summary may outlive any opportunity to recalculate it. Readers need to see that distinction.

This adds an admission and recovery contract to the IDS. Compare it against the existing [resource access](../../features/services/resource_access.feature), [conditional retry](../../features/services/identity_resources.feature) and [private handoff](../../features/applications/private_collections.feature) cases. The [IDS plan](../../plans/ids-collections.md) defines the proposed tests and the [permissions plan](../../plans/permissions.md#dependency-on-ids-collections) exercises the first consumer.
