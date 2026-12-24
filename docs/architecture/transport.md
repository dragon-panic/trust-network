# Reach a directory or a service

Start with a trusted network credential. An [attachment](../design/trust-network-design.md#attachment-and-bootstrap) tells the client where to send a fresh directory question. A service can have a different route. Both use the [same method selection rules](../../crates/trust-transport/src/routes.rs).

```json
{"method":"local-fifo/1","endpoint":"/home/mira/tn/operator/directory"}
```

This object describes one local connection method. The endpoint is data. A signed [IRS registration](../services/directory.md#look-up-a-key-or-a-route) lists method objects. The client selects the first installed method allowed for the network, service credential and exact profile. A bare absolute path in an operator file or collection locator selects the local adapter. A locator can also carry the serialized object as text. Verify the signed bytes as received. The participant supplies the trusted issuer separately to `Authority::bootstrap`. The [public SDK](../../crates/trust-client/src/lib.rs) also accepts the operator role map and checks its network pin. Contradictory pins for the same network fail.

The local method uses a UTF-8 directory path up to 1,024 bytes. Use absolute paths without empty, dot or parent components or control characters. Keep the directory and its ancestors under trusted control. Use separate private homes and grant access only to the rendezvous directories and explicitly exchanged files. A final symlink cannot stand in for the endpoint directory or its FIFOs. Participants in the FIFO examples use one account on one Linux host. Sending the location to another machine cannot make it reachable.

## Routed destinations

```json
{"method":"tn-route/1","endpoint":"016639c7-e80b-4c39-b135-a68029375a10"}
```

The endpoint is a lowercase GUID scoped to one pinned network. The IRS returns the method in a signed registration or its serialized JSON in a signed assignment's `locator.access_point`. The assignment decides which IDS serves a collection. A registration for the same provider cannot change it.

The runtime uses `trust_client::routed` to supply a local table for that network. Each entry names a service credential, exact profile, destination and approved contact. The [device trial](../../tests/acceptance/devices.rs) maps the destination to a local operator FIFO. A QUIC contact supplies an authenticated neighbor connection, a pair of labels and a service binding. The operator can change this mapping without changing the signed assignment. A routed attachment rejects paths supplied in a lookup, including explicit FIFO methods. Live QUIC contacts stay out of serialized pins and invitations. A trusted [local installation](../applications/tn-node.md#use-a-stable-ids-destination) can save operator FIFO mappings alongside its own local pin. Reinstall the table before using a saved routed pin. The CLI restores the approved links for a [LAN reader](#reader-attachment) when it loads the pin. Recovery bootstrap stays local.

## Delivery limits

`Authority::with_delivery` returns a handle for a particular operation. Its deadline uses the local monotonic clock. For example, to give lookup, introduction and subsequent calls on a circuit five seconds in total, use

```rust
use std::time::{Duration, Instant};
use trust_network::Delivery;

let limited = network.with_delivery(Delivery {
    deadline: Some(Instant::now() + Duration::from_secs(5)),
    ..Delivery::default()
});
let mut circuit = limited.channel(&actor, service, "addition/1")?;
```

Nested limits keep the earliest deadline, highest minimum payload rate in bits per second and lowest spending ceiling in billionths of a cent. A fresh handle defaults to best effort and zero new spending. FIFO offers no guaranteed rate and refuses a positive minimum. A spending limit cannot grant permission to purchase carriage.

## Local exchanges

A client writes a random 36-byte rendezvous ID to the listener and waits for a one-byte acknowledgment. The peers open two temporary FIFOs. Each [stream](../../crates/trust-transport/src/endpoint.rs) owns independent read and write halves. An idle operation waits at most 90 seconds. A shorter enclosing transport deadline also applies to the rendezvous and fragmented messages. Both directions use a four-byte big-endian length and a payload of 1 byte to 1 MiB. A public directory question has a nonce and a request-bound answer. A [signed circuit introduction](../decisions/0092-network-introductions.md) binds the transport profile, exact service profile, network credential, service credential and ephemeral recipient to the caller. The network credential includes the public key as well as the GUID. A shared listener selects its handler by credential and service profile before accepting data. The service verifies current admission. The encrypted channel carries private queries and authorized resource requests. A fresh signed assignment determines where an IDS client goes. A preferred service can constrain the choice. Changing a preference cannot redirect a collection.

| Observation | Next action |
| --- | --- |
| Unsupported connection method | None of the advertised methods has an installed adapter. Check the offered list with the operator. |
| Disallowed connection method | Check the locally approved destination, profile, service credential and network. |
| Disallowed local IPC path | Obtain a corrected, trusted endpoint. No command or path expansion runs. |
| Service unavailable | Verify the listener and access to its IPC directory. Retain pins and pending edits for retry. |
| Explicit refusal | Check recognition, admission, placement and service grants independently. A refusal alone carries no signed evidence of a successful operation. |

The local agent and operator console remain local. The default installation uses no Internet connection, IP listener, DNS, VPN or mesh adapter. The [operator examples](../experiments/media-operators.md#wire-examples-for-the-operator-profile) and [executable cases](../../features/network/devices.feature) use independent processes.

See the [inventory of local calls and listeners](../../tests/architecture/README.md#local-connections) for local setup, subprocess bridges and recovery. The [transport comparison](../../tests/netlab/README.md#read-a-note) exercises public resolution, private lookup, item reads, withdrawal and a selected byte range under the same service rules. A circuit refusal, an item refusal and an interrupted route are separate outcomes.

## Protected direct link

The [direct trial](../experiments/virtual-links.md#resolve-a-service-and-call-it-across-link-c) uses the [QUIC adapter](../../crates/trust-transport/src/link/mod.rs). The ordinary local startup path never calls `Port::bind`. The Linux adapter requires distinct private IPv4 literals, nonzero UDP ports and a local interface whose primary IPv4 address matches the local pin. It binds that interface and address, checks the peer socket address and disables migration. Each neighbor supplies a separate self-signed transport certificate. Only the configured peer certificate is trusted.

The hop uses mutual TLS 1.3 with protocol `tn/link/1`. The service uses a second TLS 1.3 session with protocol `tn/service/1`. Both use rustls with ring and classical key exchange. Session resumption, early data and SNI are disabled. The fixed certificate name `tn.invalid` requires no DNS lookup. The service signs `tn/service-transport/1` containing the network credential, destination, profile, DER certificate, inclusive start and exclusive expiry in Unix seconds. The client verifies this binding with the expected service credential before opening a stream and again after the handshake. Endpoint authentication precedes directory questions and signed introductions. Local admission decisions, per-request checks and the inner encrypted framing remain in force.

A [link frame](../../crates/trust-transport/src/link/frame.rs) uses unsigned big-endian fields. A 4-byte payload length, 1-byte version (1), 8-byte generation, 4-byte directional label and 8-byte sequence precede 1 to 16,384 bytes of service TLS data. Each direction starts at sequence zero on a new stream. Reject incomplete, oversized, repeated, misdirected or out-of-order frames. A single circuit packet can span many link frames. [Python examples](../../interop/link.py) exercise both directions.

The configured transport allows eight concurrent bidirectional streams per peer, no unidirectional streams or datagrams, a 128 KiB receive window per stream and 512 KiB connection send and receive windows. The frame adapter queues at most one frame per direction per stream. Each handshake has five seconds. The idle timeout is 30 seconds. An earlier SDK deadline takes precedence. A pending stream gets its own worker in the bounded calculator trial. Only public IRS resolution and the calculator profile are exposed there.

## Reader attachment

Use [one configured neighbor](../applications/tn-node.md#serve-one-reader-on-a-private-lan). The network credential signs `tn/direct-services/1` with two private IPv4 socket addresses, separate neighbor pins, the directory and storage bindings and a binding for `attachment/1` under the directory credential. See the [canonical wire example](../../interop/attachment.py). Verify the invitation and every binding before dialing.

On the directory port use labels 43 outbound and 82 on return, generation 1, for attachment. Inside the service session send a signed introduction under a fresh temporary credential. The issuer checks the exact profile, service and network, signs the challenge-bound welcome and accepts one encrypted request. A query supplies a fresh nonce and the signed contact. The signed `tn/reader-access/1` response covers the nonce, temporary credential, approved neighbor certificate digest, contact digest, IDS credential and validity interval. Its issuer is the directory and NCS credential. A command submits one signed enrollment claim to the local operator. Reopen the restricted circuit for each operation.

The attachment listener admits twelve starts per minute across connections for its one peer. Limit the introduction to 4 KiB, the encrypted request to 64 KiB and reply to 16 KiB. Allow 30 seconds per stream and 25 seconds waiting for a decision. Two pending claims can wait for the console. An approval already under review may complete after the requester disconnects. Retry the same signed claim to resolve an unknown outcome.

Reader streams use labels 42 and 81, generation 1, on either port. The first packet inside service TLS is the signed access claim. The [server](../../tools/tn-node/src/direct.rs) checks the peer, network, IDS and time before normal framing. Each port accepts up to four authenticated connections with eight workers each. A stream ends within 30 seconds or at claim expiry, whichever comes first. The IRS permits public resolution and observation, then private lookup or listing on an admitted circuit. The IDS permits descriptors and selected reads. The [dispatcher](../../services/service-host/src/directory_host.rs) refuses publication, mutation, disclosure commands and admission callbacks. Local operator and agent sockets are separate.

## Forward a live circuit

A [live relay](../services/transit.md#install-a-path) accepts streams from one configured neighbor and opens fresh streams to the next. Both legs have authenticated hop sessions. The service TLS session continues through the relay. A forwarding entry maps the session, direction, labels and lease generation to the provider's allocation. The node sees outer timing, volume and its neighbors. Enrollment, actor introductions, service requests and film keys stay inside the service session. Keep [queued relay messages](../../services/relay/) and their receipts separate.

The [workshop](../experiments/virtual-links.md#change-carriers-during-playback) measures interface counters, accepted payload and player checkpoints separately. An authorized alternative opens a fresh service session and a new circuit. Never replay a command solely because a connection closed. Use the original service request and evidence to establish its outcome.
