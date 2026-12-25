# 5. Anatomy of a connection

[Reference implementation](README.md) · [Protocol](../internals/connections.md) · [Previous · Identity](identity.md) · [Next · Requests](requests.md)

Jo’s laptop can reach the machine holding Friday’s note. A dozen services share that machine. How does his program know which one answered? How does that service know the caller is Jo, and that he intended to visit it on Home?

A **stream** carries bytes in both directions. A **circuit** gives the two ends of that conversation names, a shared secret and rules about what can pass. There can be a perfectly good stream underneath a refused circuit.

## Reach a listener

Jo’s client starts with a trusted network credential and an approved way to reach the directory. A signed answer can supply several ways to reach a service. Here are two [connection methods](../../architecture/transport.md) a client might encounter.

```json
[
  {"method":"local-fifo/1","endpoint":"/home/mira/tn/operator/directory"},
  {"method":"tn-route/1","endpoint":"016639c7-e80b-4c39-b135-a68029375a10"}
]
```

On a local installation, the first method points to a rendezvous directory. The peers open a pair of temporary named pipes, one for each direction. The second method names a destination. Jo’s installation supplies the mapping from that destination to an approved contact for this network, service and profile. An operator can replace the next hop without changing the signed destination.

Why insist on a local decision? Imagine a remote service advertising a path to Jo’s own operator console. A routed attachment [rejects the supplied path](../../../crates/trust-transport/src/routes.rs) even if the advertisement has an impeccable signature. The cost is that a new laptop needs its own route configuration.

## Introduce the two ends

Take the connection to Mira’s Identity Data Service (IDS). The client has learned which provider to expect. A **profile** identifies the protocol they plan to speak. [`Authority::introduce`](../../../crates/trust-client/src/lib.rs) opens the stream and constructs an [`Opening`](../../../crates/trust-protocol/src/lib.rs).

```text
Jo                              IDS                         Home
 |-- signed Connect ------------>|                            |
 |                               |-- may Jo reach this IDS? ->|
 |                               |<-- admission decision -----|
 |<-- signed Welcome ------------|                            |
 |                               |                            |
 |<== optional limit exchange ==>|
 |<== encrypted service calls ==>|
```

The admission check can happen inside the same process. [`Ncs::accept`](../../../services/circuit/src/lib.rs) checks the selected network, the currently recognized credentials for both ends, Jo’s signature and the Network Circuit Service permission for this pair. An independently hosted provider uses `Circuit::accept_remote` to ask the network.

Jo signs `ncs/connect/2`. Its `Connect` body names the circuit mode, service profile and both the network and service credentials. It also carries a fresh 32-byte public key, `recipient`. Suppose two communities recognize exactly the same Jo and IDS, and even use the same network GUID. [Signing the network key too](../../decisions/0092-network-introductions.md) gives the receiving service a way to reject a perfectly genuine introduction meant for the other community.

The IDS generates a circuit ID and a random session key. It seals the key for `recipient`, then signs `ncs/established/1`. Its `Welcome` includes the digest of Jo’s signed request. `Opening::finish` verifies the expected provider’s signature and compares that digest before recovering the key. Yesterday’s welcome would refer to yesterday’s introduction.

For a [restricted circuit](../../decisions/0075-profile-capabilities.md), Jo signs the requirement for a limit up front. He sends the actual limit inside the encrypted exchange. An intermediary that sees the introduction can learn the participants and profile. It cannot read Friday’s item key from that introduction. Trying to skip confirmation closes the pending circuit before a service handler can run. Confirming the limit still leaves the IDS to decide whether Jo may read Friday.

[`Circuit::receive`](../../../services/circuit/src/lib.rs) checks admission again on each ordinary request. Suspending Jo stops his next read even if he keeps the stream open. An independent provider has to reach Home for that check. The [public Directory exception](../../decisions/0048-public-query-admission.md) allows up to 60 seconds of reuse on an established circuit for discovery, replica and bundle queries. Friday’s private IDS read always needs fresh admission.

## Try a second authority

From the repository root, run the [in-memory opening tests](../../../tests/integration/authorization/opening.rs).

```sh
cargo test --locked --offline -p trust-tests --test authorization opening::
```

Find `same_guid_and_service_cannot_replay_another_networks_introduction`. The fixture keeps the caller and provider fixed. First the caller signs for the other key. Signature verification succeeds and admission fails. Then the test changes the network field back without signing again. Now the signature fails. Both attempts use ordinary and restricted circuits. Neither needs a broken pipe to explain the refusal.
