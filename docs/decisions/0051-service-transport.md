# 0051. Authenticate the neighbor and the service separately

Accepted on 2026-12-19.

A transit operator must inspect enough routing information to forward a stream. A signed circuit introduction already identifies the actor, and a public question can reveal which service interests that actor. Sending either after checking only the neighbor gives that neighbor access to both.

## Decisions

Use [QUIC](https://www.rfc-editor.org/rfc/rfc9000.html) with mutual TLS for a configured neighbor pair. Bind the UDP socket to both a private address and an interface. Require the configured peer address, port and transport certificate. Keep migration disabled. Use one ordered bidirectional stream per protected exchange and a bounded versioned frame carrying routing information.

Inside those frames use a separate [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html) session to the selected service. Verify the pinned service credential's [signed transport binding](../../crates/trust-transport/src/link/tls.rs) against the network, destination, profile and time. Check the exact certificate during connection establishment. Obtain bootstrap pins independently. Disable early data and session resumption. Complete both handshakes before any TN application data.

Keep [route selection](0050-routed-destinations.md), service authentication, actor recognition, authorization and record verification distinct. A TLS session cannot stand in for a signed directory answer, an approved circuit or a receipt.

## Consequences

Every new service stream pays an extra handshake. A neighbor can observe traffic timing, volume and link labels. Moving a route leaves service identity intact. Rotating a service transport certificate requires a fresh binding, while revoking a user's circuit permission still stops the next protected operation. The [calculator trial](../experiments/virtual-links.md#resolve-a-service-and-call-it-across-link-c) checks the latter on an open connection.
