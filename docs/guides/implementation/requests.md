# 6. Anatomy of a request

[Reference implementation](README.md) · [Protocol](../internals/requests.md) · [Previous · Connections](connections.md) · [Next · Authorization](authorization.md)

Jo types `tn --context jo@home get "$LINK"`. The link names Mira’s Friday note. It omits the machine to ask. By the time Jo sees “Meet at the orchard”, his program will have checked two different answers to “Who holds Mira’s notes?” Both can be valid even when they disagree.

## Find the provider

Follow the plain `get` branch in [`Command::Get`](../../../runtime/tn/src/main.rs) through [`Session::get`](../../../runtime/tn/src/records.rs) to [`Session::read`](../../../runtime/tn/src/links.rs). The link yields an item and an expected schema. A network GUID in the link must agree with Home. The selected context provides the key Jo trusts for Home.

[`Authority::open_collection_at`](../../../crates/trust-client/src/routing.rs) asks the Identity Resolution Service (IRS) a private question on Jo’s behalf. The [`Lookup`](../../../crates/trust-protocol/src/resolution.rs) names Mira’s GUID and her notes collection GUID. It includes a fresh random identifier called a nonce. The signed `Resolution` must reference the digest of this exact question. Replaying an earlier answer about the same collection fails that check.

The answer supplies an assignment with a revision, a provider credential and a way to reach the provider. A client that needs one particular provider can pass an expected credential. A mismatch stops it before it introduces Jo to a substitute. Ordinary `get` follows the assignment, so Mira can [move the collection](../../decisions/0005-collection-resolution.md) without sending new invitations.

## Put the item on the wire

Jo’s client opens a separate circuit to that Identity Data Service (IDS). In the [resource client](../../../crates/trust-client/src/resources.rs), `inspect` sends `Request::Read(item)`. Here is the exchange in abbreviated Rust terms, on a fresh ordinary circuit.

```text
                    sequence   pattern   reply   body
Jo  ────► IDS          1       Query     false   Read(item)
Jo  ◄──── IDS          1       Query     true    Ok(Item { metadata, data, tracker_v1 })
```

[`Session`](../../../crates/trust-protocol/src/lib.rs) serializes a JSON frame including the circuit ID and encrypts it. The [transport](../../../crates/trust-transport/src/lib.rs) prefixes the encrypted bytes with their length as four big-endian bytes. The server expects the next sequence number. The client checks the reply flag, circuit, sequence and pattern. A late reply to the first request cannot satisfy the second.

The [IDS profile](../../../crates/trust-protocol/src/resources.rs) assigns each request a pattern. A read is a **query**. Submitting a signed edit is a **command**. Following a collection uses **subscribe** requests for snapshots and polls. The pattern lets a service distinguish three uses of the same item. Sequence numbers order exchanges on this circuit. If Mira loses the reply to an edit and reconnects, the new sequence starts over. [Recognizing a retried command](../../decisions/0074-command-idempotency.md) takes durable information about the operation.

## Why there are two answers

[`Collections::handle`](../../../services/identity/src/collections.rs) independently checks the current assignment. A provider that has lost the collection cannot rely on Jo’s old route. The handler checks that the collection is active and Jo may read this item *before* searching for Friday. That order keeps a refused caller from learning which guessed item keys exist through the missing-item error.

The reply carries the following [`Stored`](../../../crates/trust-protocol/src/resources.rs) evidence.

```text
when Mira published                         when Jo reads
lookup + signed resolution                  fresh signed resolution
  ├─ Mira’s key verifies the record           └─ current assignment
  └─ provider’s key verifies the receipt             │
       binding record and resolution                 │
             └──── accepting assignment ── compare ──┘
```

[`Stored::verify_at`](../../../crates/trust-protocol/src/resources/transfer.rs) requires the same assignment or an earlier assignment revision for this collection. The earlier provider’s receipt can travel with the record. Jo can check Mira’s original signature after she changes keys. Finally `Session::read` checks the schema and any [exact link](../../decisions/0011-resource-links.md) against the returned record. A genuine newer edition can fail this last test.

## Keep the circuit open

Run the [device scenarios](../../../features/network/devices.feature) using the [offline setup](README.md#follow-fridays-note).

```sh
"$HOME/.local/bin/tn-ipc-test" spec features/network/devices.feature
```

Find “A grant for one note ends at the next request”. The [trial](../../../tests/netlab/workloads/note_fifo.py) advances through enrollment, directory access, storage access, lookup and the grant. Friday succeeds while Monday and listing the collection fail. Mira withdraws the grant. The next Friday read fails on the same circuit. The final scenario changes providers and checks that the original signature survives.
