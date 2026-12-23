# 0008. Build the participant client against the public SDK

Accepted on 2026-12-12.

[ADR 0087](0087-application-builds.md) separates native participant programs and reference applications.

[ADR 0013](0013-participant-signing-agent.md) supersedes direct participant wallet selection with agent-backed signing.

A participant with a wallet and a network attachment should be able to use Trust Network without installing a service, provisioning a lab or inheriting a media application's view of their records. A tool with direct access to provider state would conceal missing client operations.

## Decisions

- Build [tn](../../runtime/tn/) as an application. Its only workspace dependency is the [public SDK](../../src/lib.rs). Enforce that boundary in the [dependency check](../../tests/architecture/check.py). Put reusable protocol operations, including routine key rotation, in the SDK.
- Keep names, context selection and wallets local. A context pairs a local identity with a pinned network. Resolve its current signing credential through that network before choosing a wallet. A named replacement is durable before either signature is sent. Retrying with the same replacement checks recognition first.
- Retain [operator enrollment and recovery](../services/directory.md) as network decisions. The client can sign a registration application. Attaching does not enroll anyone.

## Consequences

A fresh invocation can determine which wallet to use even after a reply was lost. The same identity can use different keys on two networks. Opening an authenticated context depends on directory availability. Loss of the local wallet files still requires recovery under the network's agreement.
