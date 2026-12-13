# Reach a directory or a service

Start with a trusted network credential. An [attachment](../trust-internet-design.md#attachment-and-bootstrap) tells the client where to send a fresh directory question. A service can have a different route. Both use the [same local adapter](../../crates/trust-transport/src/endpoint.rs).

```json
{"method":"local-fifo/1","endpoint":"/home/mira/tn/operator/directory"}
```

This object describes one local connection method. The endpoint is data. A bare absolute path in an operator file, a signed route description or a collection locator selects the same adapter. A route or locator can also carry the serialized object as text. Verify the signed bytes as received. The participant supplies the trusted issuer separately to `Authority::bootstrap`. The [public SDK](../../crates/trust-client/src/lib.rs) also accepts the operator role map and checks its network pin. Contradictory pins for the same network fail.

The only installed method uses a UTF-8 directory path up to 1,024 bytes. Use absolute paths without empty, dot or parent components or control characters. Keep the directory and its ancestors under trusted control. Use separate private homes and grant access only to the rendezvous directories and explicitly exchanged files. A final symlink cannot stand in for the endpoint directory or its FIFOs. Participants in the examples use one account on one Linux host. Sending the location to another machine cannot make it reachable.

A client writes a random 36-byte rendezvous ID to the listener and waits for a one-byte acknowledgment. The peers open two temporary FIFOs. Both directions use a four-byte big-endian length and a payload of 1 byte to 1 MiB. A public directory question has a nonce and a request-bound answer. A signed circuit introduction names the network, service and caller. The service verifies current admission. The encrypted channel carries private queries and authorized resource requests. A fresh signed assignment determines where an IDS client goes. A preferred service can constrain the choice. Changing a preference cannot redirect a collection.

| Observation | Next action |
| --- | --- |
| Unsupported connection method | Check the offered method with the operator. The client attempts no alternative. |
| Disallowed local IPC path | Obtain a corrected, trusted endpoint. No command or path expansion runs. |
| Service unavailable | Verify the listener and access to its IPC directory. Retain pins and pending edits for retry. |
| Explicit refusal | Check recognition, admission, placement and service grants independently. A refusal alone carries no signed evidence of a successful operation. |

The local agent and operator console remain local. No Internet connection, IP listener, DNS, VPN or mesh adapter participates. The [operator examples](../applications/kerux-operators.md#wire-examples-for-the-operator-profile) and [executable cases](../../features/network/devices.feature) use independent processes.
