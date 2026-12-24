# 0089. Bind a grant to the network that recognizes its subjects

Accepted on 2026-12-24. Extends [authorization intent](0003-authorization-intent.md), [IRS recognition](0005-collection-resolution.md), [ordered contributions](0073-ids-contributions.md) and [restricted circuits](0075-profile-capabilities.md).

[ADR 0097](0097-local-sponsorship.md) adds local visiting seats with independent deadlines.

[ADR 0093](0093-private-channels.md) applies these decisions to private author streams under a workshop policy.

## Problem

Two networks can assign Jo the same number. A provider can serve both. Even if Mira uses one signing key in both networks, an editor grant issued at Home must have no effect at Workshop. At Workshop, Jo needs to submit Mira's signed edition while he belongs to Editors. Removing him should leave his personal reading grant intact.

## Decision

Bind [the grant](../../crates/trust-protocol/src/authorization.rs) to the full network credential selected independently at attachment. Carry that credential from circuit admission to dispatch. Separate provider journals by network. Keep the service GUID, exact scope, deadline, fresh issuance and embedded signed role. A [withdrawal](0007-service-revocation.md) names the digest of the whole signed grant, including its network.

Declare accepted subject forms in the signed profile. Identity names the caller itself, even when the caller is a group. MembersOf with Direct requires a fresh positive answer for the actual caller from the group's locally trusted roster. It confers no right to speak as the group. Start with the [Collection editor case](../../features/services/authorization.feature). Ordinary IDS and contribution grants authorize individual callers.

Have the group sign each conditional roster change for one network, group, provider, administrator and revision. Check the administrator's own authority. Keep roster inspection separate from checking eligibility. Check circuit limits and filter live grants before consulting any group. Perform external checks outside the publication lock, then check the same qualifying grant in the snapshot used for delivery or commit. A removal affects checks starting after its commit. An operation already checked can finish.

## Rationale and consequences

The network pin distinguishes two authorities even if they use identical GUIDs. Local membership checks add work on dependent operations. An unavailable roster can deny those operations. A direct grant can still suffice. Changing the authority key requires a new pin and grants. Rebuild fixtures under the [pre-release policy](0006-pre-release-compatibility.md). Keep profile operation names and circuit limits stable. The signed vocabulary and grant encodings change together.
