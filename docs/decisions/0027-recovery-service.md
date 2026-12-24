# 0027. Authorize recovery independently of the lost network

Accepted on 2026-12-13.

[ADR 0092](0092-network-introductions.md) binds the introduction to the full network credential.

A blank client cannot authenticate to the lost directory. A friend must be able to store and release opaque bytes without running Mira's network or replacing her signing credential.

## Decisions

Give each provider network a dedicated bootstrap endpoint. Its operator signs an attachment delegating only the recovery profile to a pinned service key. Use the existing signed introduction, ephemeral sealed circuit key, encrypted frames and local adapter. On this endpoint a self-signed introduction proves possession of a session credential. Only description and enrollment are public. The service acts as the network's restricted registry and admission authority for agreement operations. Check the exact registered credential, permission and scope on every operation. Enroll distinct provider-specific credentials for administration, writing and recovery. Require the latter's signature on a fresh challenge reference and the named ephemeral recipient's proof on retrieval. This path cannot introduce callers to other services. It needs no general directory admission, lookup or participant agent.

Use a specialized signed agreement under [ADR 0003](0003-authorization-intent.md). Serialize each command and its signed result together. Bind the caller and agreement to the full request. An exact retry returns historical evidence. Recheck every read against current state, including on an open circuit. Termination and withdrawal have the cutoff in [ADR 0007](0007-service-revocation.md).

## Consequences

An attachment and a credential together allow a clean client to reach an independent host. The introduction can reveal a pseudonymous public key at the endpoint. The agreement stays inside the verified circuit. Protect provider storage against unsolicited enrollment with local IPC access controls and quotas. A provider can withhold, copy or lose data. The [profile](../protocols/recovery.md) offers no escrow, key replacement or protection against stale copies. Keep the participant's encryption and restore policy separate.
