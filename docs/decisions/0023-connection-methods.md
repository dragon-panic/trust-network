# 0023. Resolve connection methods at the transport boundary

Accepted on 2026-12-13.

[ADR 0050](0050-routed-destinations.md) adds a routed destination with local contact policy. [ADR 0051](0051-service-transport.md) covers the QUIC adapter.

A participant has to know which directory credential to trust before using a bootstrap route. Later lookups can identify a different endpoint for every provider. Making each caller interpret pipe paths ties identity and routing decisions to one host configuration.

## Decisions

A local [connection method](../../crates/trust-transport/src/endpoint.rs) selects one supported adapter and supplies its endpoint data. Keep local FIFO rendezvous, frame boundaries, signed introductions and encrypted channels. Treat bare existing paths as the local method. Verify signed descriptors and assignments in their original representation before interpreting the endpoint. A storage service can retain a method unavailable to a particular client. Only the selected adapter interprets the location. Keep subprocess fixtures, agent sockets and operator administration separate.

## Consequences

An unavailable adapter fails locally. A missing listener and an explicit refusal remain distinguishable. An endpoint can neither override a credential pin nor start a command. The original FIFO method requires access to a shared local IPC directory. Additional methods need local policy and their own adapter. No universal addressing or negotiation scheme is required.
