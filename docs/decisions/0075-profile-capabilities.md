# 0075. Use service profiles to limit authority on every circuit

Accepted on 2026-12-22 for restricted IRS, IDS and Collection circuits. See [ADR 0078](0078-runtime-tasks.md) for the local application and agent profiles. [ADR 0080](0080-delegated-reads.md) adopts one local handoff for an item read. General onward delegation remains proposed. Extends [authorization intent](0003-authorization-intent.md), [local application authority](0030-local-application-authority.md) and the [portable host interface](0058-portable-host-interface.md). See the [implementation plan](../../plans/profile-capabilities.md).

[ADR 0092](0092-network-introductions.md) binds the introduction to the full network credential.

[ADR 0089](0089-network-grants.md) binds grants to the network credential and defines direct group membership checks.

## Problem

Mira owns her notes and activity history. She wants Observe to follow activity while her editor saves a letter. Both run under the same host. At the [IDS](../../services/identity/src/collections/access.rs), a circuit authenticated as Mira has owner authority. Checking the name of the executable at the [signing agent](0014-personas.md) cannot distinguish these two guests. A dedicated reader solves part of the problem at the cost of another identity.

The same question arises when a command line tool reads one item, a service hires another service or the host gives an editor a file picker. How can a caller use only the authority needed for this job?

## Decision

Use the [service profile](../protocols/service-profiles.md) as the common vocabulary for every permissioned operation, including local ones. A **capability** here is a permission on a concrete resource within a particular service and profile, usable through a bound circuit. Possessing a description of it confers no authority.

1. The caller declares the operations it may need in its manifest. Trusted code resolves selections and applies the participant's policy to produce a bounded request per destination. An application can ask for less. A blanket allow still respects the declaration.
2. Open each circuit with authenticated caller evidence, the intended service, the exact profile and an explicit capability list. Require the service to accept the specified limits or refuse. Empty permits no service operations. Missing, unsupported or ambiguous limits fail closed. Bind the accepted limits to this circuit for its lifetime.
3. The service derives the actual operation and scope at use. Require both a matching circuit capability and current authority under the service's rules. Apply the limit even to owners, public queries, roles and independently granted rights. Preserve required signatures, terms, quotas and [withdrawals](0007-service-revocation.md). A circuit limit can remove authority, never supply it.

### Proposed extensions

4. Require explicit authority to open another circuit on a caller's behalf. Bind it to the allowed destination, profile and maximum downstream capabilities. A child can take a subset. Across profiles, specify the permitted downstream work explicitly. An intermediary's broader credential cannot expand that work. Keep independently authorized service work attributable to its actual principal.
5. Describe the [application runtime](0072-application-permissions.md) itself with a local service profile. Authenticate the admitted release and live instance locally. The host retains credentials, connections, confirmation and lifecycle control. Preserve local WIT calls, process isolation and offline use. Apply the same model to agent and operator interfaces without turning them into network endpoints.

## Rationale and consequences

Adopt the [restricted opening](../protocols/authorization.md#open-a-restricted-circuit) as an explicit alternative to ordinary sessions for the supported services. The introduction signs the restricted mode. Each provider must accept the concrete list on that session before dispatch. The [circuit](../../services/circuit/src/lib.rs) rejects bare service access from a restricted caller. [Collection](../../services/collection/src/lib.rs) checks one permission and resource at a time. The [IDS](../../services/identity/src/collections/access.rs) carries the limit into compound results and checks each part against current authority.

In the [comparison](../../plans/profile-capabilities.md#decision-on-the-shared-opening) Observe could list activity while the editor could submit Friday. Both used one owner credential. Two confirmations and one additional admission exchange cost less administration than enrolling a second caller. Keep the [dedicated reader](../../plans/ids-collections.md#local-comparison-on-2026-12-22) when the participant wants to withdraw one installation’s grant independently. A host block stops local use. The service still recognizes the owner on other sessions.

The host knows which application initiated the work. The provider knows the meaning of the request and which resources it affects. A common permission vocabulary lets both explain their decisions without requiring a channel interceptor or a second implementation of each service in the host. A role can describe what Mira may do. A narrower circuit determines how much of that authority Observe can exercise in this session.

The [opening contract](../../crates/trust-protocol/src/lib.rs) preserves the limit through [authenticated dispatch](../../services/circuit/src/lib.rs). Returning just the caller credential to a protected handler loses the restriction. Network admission receives the [signed introduction](../../crates/trust-client/src/lib.rs#L459), so keep private resource selections between caller and service. Limit disclosure to each helper separately.

An independent operator can still act outside the agreement. The host can prevent contact and the service can refuse an operation after contact. Show which guarantee applies. The [open-circuit withdrawal checks](../../features/services/authorization.feature) cover service decisions. Adoption for the runtime still depends on [independent host checks](../../tests/architecture/compat/compare.py).
