# 0097. A sponsor can propose a local visit

Accepted on 2026-12-24. Replaces the foreign conflict rule in [ADR 0005](0005-collection-resolution.md) and reliance rule in [ADR 0026](0026-scoped-federation.md). Extends [group decisions](0089-network-grants.md) and follows [subject status](0091-subject-status.md) and [durable retries](0074-command-idempotency.md).

[ADR 0100](0100-peer-authority.md) makes the peer key a shared operator decision across subjects, agreements and visits.

## Problem

If Lee's cooperative can supply the workshop with his signing key and collection assignments, it can change which signature opens his workshop records. It can also disrupt another participant with the same GUID. The workshop needs a way to accept a visitor for a term, go offline and keep both the visitor's independent enrollment and other people's rights intact.

## Decision

Store imported records only as private evidence. Only local decisions supply keys, placements, service routes and admissions. A peer cannot veto them by submitting a different record. Keep the existing disclosure and acknowledgement profiles available to operators who deliberately exchange such evidence.

The destination signs a narrow mandate naming the sponsor, synchronizer, local group authority, IDS, purpose and deadline. The sponsor signs a revision for one source subject and one destination credential under that purpose. The synchronizer signs an instruction covering those exact records and Lee's signed application for a fresh local credential. The trusted destination adapter verifies all three approvals and the application. It may register that credential with local recovery and initial placement and request a bounded visiting seat. The local operator still controls circuit admission. The synchronizer gets neither an operator wallet nor a general group editing power.

Keep the mapping and evidence in a private local journal. Reserve the mapping before the first side effect. Recover the same scoped instruction after interruption. Refuse a change of visitor or pins, stale revisions, expired terms and revival after withdrawal. A suspended identity stays suspended. Sign each visit as a [local group change](../../crates/trust-protocol/src/group.rs). Expose only an opaque local slot, its serial, the local member and the local deadline to group change subscribers. Keep this seat separate from direct membership. Check the deadline on each eligibility read, including reads after restart. An explicit update can end a visit sooner.

Two participants may privately exchange reciprocal signed `tn/identity-link/1` statements. Verify each against its own pinned network. Neither a link nor evidence of a common sponsor is an authorization input.

## Consequences

Provisioning and renewal need evidence delivery. Reading a workshop record requires only local services. Delayed delivery can leave an approved visit effective until its deadline. Retain mapping and revision history for the life of the installation. A synchronizer and the two operators can associate the subjects. Protect their files and logs accordingly. See the [federation guide](../applications/federation.md).
