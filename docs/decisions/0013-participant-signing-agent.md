# 0013. Keep participant signing keys in a local agent

Accepted on 2026-12-12.

[ADR 0078](0078-runtime-tasks.md) adds typed, connection-bound signing tasks.

[ADR 0014](0014-personas.md) specifies application access and persona selection.

The [participant client](0008-participant-client.md) has to choose the credential recognized by each network. Reading every private wallet to find it gives the browser and every other client access to reusable signing seeds. Encrypting files alone would leave each application holding the unlocked key.

## Decisions

- Put participant custody in [tn-agent](../../runtime/tn-agent/). Applications use a public credential and a [signing handle](../../src/agent.rs). Keep the existing direct wallet implementation for provider installations and test fixtures. Supersede ADR 0008's participant wallet selection with public credential matching. Preserve the IRS decisions in [ADR 0005](0005-collection-resolution.md) and existing signed bytes.
- Store private keys together in a passphrase-encrypted local vault. Use the existing libsodium dependency for Argon2id and authenticated encryption. Serialize updates under one agent lock. Support separately configured signing programs that return only a signature under a pinned credential.
- Start locked. Unlock in the agent's own foreground terminal. Identify a peer by local OS credentials and the executable selected by the operator. Apply a closed list of typed signing operations and application restrictions. Require independent operator confirmation for sensitive actions. Record a redacted decision before releasing a signature. Stop on explicit lock or idle expiry.
- A circuit introduction gives the application the powers the service assigns to that identity on the circuit. The agent cannot limit later messages on an established circuit. Keep [service authorization](0003-authorization-intent.md) in force. Use a distinct delegate identity where narrower authority is needed.

## Consequences

The agent and its console, policy, executable files, local account and host OS must be trusted. Peer checks distinguish cooperative applications, with no isolation from a compromised account. A file backup can restore the vault only with its passphrase. Losing both access and the passphrase requires the network's existing recovery arrangement. Locking stops future signatures and does not revoke prior grants or established circuits.
