# 0016. Keep service choices and portable preferences with the participant

Accepted on 2026-12-13.

[ADR 0035](0035-irs-service-registration.md) revises the descriptor requirement below by resolving service profiles and routes through the IRS while retaining explicit descriptor pins.

A saved name such as storage has to survive a participant key rotation and a provider address change. Copying a working installation to another computer would also copy executable locations and approvals. Publishing a service list would expose the participant's relationships.

## Decisions

- Store a private set of preferences per subject GUID and pinned network credential as in [ADR 0014](0014-personas.md). Serialize changes under a local lock. Keep catalogs disposable. A versioned export includes only selected categories and context pins. Keep the application policy, executable paths, approvals, sockets and caches on this installation.
- A service choice pins a service credential, versioned profile and the digest of its signed descriptor. Resolve the profile by exact ID through the public descriptor collection under [ADR 0004](0004-profile-resources.md). Verify the signed response, record, service statement and current route. Look up the current placement independently before using an IDS. A pin can narrow the permitted destination. It cannot override an assignment.
- Let a participant remember missing applications. Name matching never authorizes installation, binding or invocation. Show local readiness and required permissions in a preview. Dispatch only a built-in operation after explicit selection under [ADR 0012](0012-action-execution.md).

## Consequences

A participant can inspect preferences during an outage without a broadcast search. An action can fail even when one of several providers is available. A changed profile statement or key requires review and explicit removal and addition. Exporting a bookmark or pin may disclose another subject. See the [participant guide](../applications/tn.md) and [scenarios](../../features/applications/personal_network.feature).
