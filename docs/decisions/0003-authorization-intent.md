# 0003. Standardize authorization intent and let each service enforce it

Accepted on 2026-12-12.

[ADR 0089](0089-network-grants.md) binds grants to the network credential and defines direct group membership checks.

[ADR 0006](0006-pre-release-compatibility.md) supersedes the requirement to keep descriptors, contracts and journals compatible across builds.

Mira can let Jo announce the next edition of a film without letting him buy an inspection. Both acts travel as commands. Even the word “read” can mislead a caller. Fetching a ciphertext block spends an allowance, while looking up the current edition leaves the collection unchanged. A circuit identifies the participants and the interaction pattern. A caller also needs to know what decision the service is being asked to make.

## Decisions

- The [Trust Protocol](../protocols/authorization.md) defines signed profiles, role definitions, grants and withdrawals. Expose the records, validation and reference vocabularies through the SDK under [the workspace boundary](0001-workspace.md). A provider may publish its own vocabulary. The SDK needs no access to a provider's store.
- Each service profile owns a versioned vocabulary of named commands, queries and subscriptions, their resource kinds and the public event schema of each subscription. A service can expose several profiles. A change in meaning requires a new profile version.
- Bind a grant to one service identity, profile version, subject and exact scope. Pin the granted permissions directly or through an embedded signed role. Give each issuance a fresh identity. Withdraw one signed grant by reference so that an independent grant survives.
- The relying service selects issuers and acceptable evidence, derives the requested operation and scope, and defines when a withdrawal takes effect. It orders authorization and domain decisions consistently with [its aggregate rules](0002-ddd-cqrs-event-sourcing.md). A subscription exposes only its declared public events.
- Keep the signed descriptor, circuit patterns, domain contracts and existing journal entries stable. Resolve known descriptor names to vocabularies separately. A specialized agreement can express additional conditions such as the runner's cumulative budget.

[ADR 0007](0007-service-revocation.md) specifies delivery, enforcement and signed evidence of withdrawal.

## Consequences

Two clients can describe the same permission independently. A valid signature alone cannot establish whether the recipient recognizes the grant or how much of a budget remains. Each profile must document the evidence its provider accepts and the effect of revocation on pending work.

[Collection](../../services/collection) records owner decisions in the same stream as editions and checks each cursor request against its read snapshot. [The scenarios](../../features/services/authorization.feature) keep Jo's circuit open during withdrawal. He loses the editor role and retains his independent query permission. The [runner](../../services/file-inspection) can still establish authority for an order accepted before its own cutoff.
