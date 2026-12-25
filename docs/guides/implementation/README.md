# The reference implementation

[1. Concepts](../../concepts/README.md) · [2. Protocol and specifications](../internals/README.md) · **3. Reference implementation**

Follow Friday’s note through the Rust programs and signed WebAssembly (Wasm) applications in this checkout. [Run the command-line experiment](#follow-fridays-note), [step through Save in Notes](runtime.md#step-through-save) or [compare an independent Python client](interoperability.md) with the Rust client.

## What runs where?

On the participant’s computer, [`tn-app`](runtime.md) runs signed applications and handles their requests. The command-line client [`tn`](../../applications/tn.md) can work with the same resources. Both use the [signing agent](../../applications/signing-agent.md) to sign as the selected participant.

| What to inspect | Where to start |
| --- | --- |
| What the editor asks for | [Notes](../../../applications/notes/src/lib.rs) and the [Wasm host interface](../../../guest-kit/wit-host/host.wit) |
| What the participant approves | [Desktop dispatch](../../../runtime/tn-app/src/desktop/dispatch.rs) and [signing agent](../../../runtime/tn-agent/src/main.rs) |
| What leaves the computer | [Client routing](../../../crates/trust-client/src/routing.rs) and [resource requests](../../../crates/trust-client/src/resources.rs) |
| Which service decides | [Directory](../../../services/directory/src/lib.rs), [circuits](../../../services/circuit/src/lib.rs) and [identity data](../../../services/identity/src/collections.rs) |

On the [personal network](../../applications/tn-node.md#who-decides), one operator supplies three services. The [Identity Resolution Service (IRS)](../../services/directory.md) recognizes signing keys and assigns collections. The [Network Circuit Service (NCS)](connections.md) checks who may contact which service. These two share the network’s credential. The [Identity Data Service (IDS)](../../services/identity.md) runs in its own process with its own credential. It checks requests, stores signed records and issues receipts.

## From one machine to two

In the [quickstart](../../../GETTING_STARTED.md#start-a-personal-network), `tn start` runs the operator and starts the IDS. Clients use local named pipes. Sending Jo the path of a pipe won’t connect his laptop to that machine.

Here is the [private LAN exercise](../../applications/invitations.md#join-over-a-private-lan) with the lab addresses. Jo’s laptop and the workshop computer each have an interface called `alt0` and a separate installation. The two services listen on different UDP ports on the same computer.

```text
Jo’s laptop                                      Workshop computer
10.77.3.1                                        10.77.3.2

tn get ──┬── private lookup over QUIC ──────────► 44443   IRS + circuit authority
         └── read from assigned IDS over QUIC ──► 44444   IDS with signed records
    │
    └── local tn-agent                           local operator console
```

The operator [configures one neighbor](../../applications/tn-node.md#serve-one-reader-on-a-private-lan) and starts the routed installation with `tn start --link-policy link.json`. Jo checks the invitation fingerprint, attaches and enrolls. His installation maps the signed service destinations to approved contacts. The [item address](identifiers.md#start-with-the-address) contains neither IP address. The two [circuit checks](connections.md#introduce-the-two-ends), collection lookup and item grant still apply.

This link supports selected reader operations. Publishing and administration stay local to the workshop computer.

## Run three desktops in the lab

The [three-desktop lab](../../../tests/netlab/README.md#try-three-live-desktops) simulates three connected computers on one Linux machine. It uses [its own bridge](../../../tests/netlab/workloads/desktop_link.rs) so all three can publish and read. Each desktop keeps its own signing agent. Only Mira’s machine starts the network services.

To reproduce the [diagram of the three computers](../../concepts/computers.md), follow [Send your first post](../../../tests/netlab/README.md#send-your-first-post) with Lee in window 3 as the author and Jo in window 2 as the reader. The [lab setup](../../../tests/netlab/workloads/desktops.py) shows how their desktops connect to Mira’s machine.

## What do the applications share?

In the [Friday invitation](../../../GETTING_STARTED.md#publish-a-friday-invitation), two identities own three resources. The desktop and command line agree on their addresses and formats.

| Desktop application | Resource | Corresponding command in the walkthrough |
| --- | --- | --- |
| [Notes](../../../applications/notes/) | Mira’s directions, an item in `notes` with schema `personal/note/1` | `tn put` signs and submits a revision. |
| [Publisher](../../../applications/publisher/) | Mira’s feed, an item in `tn-publications` with schema `tn/publication/1` | `tn publication edit` saves a signed selection. After location disclosure, `tn publication release` makes that exact edition public. |
| [Reader](../../../applications/reader/) or [Gazette](../../../applications/gazette/) | Jo’s encrypted follow in `reading` | `tn publication follow` saves the feed address. `tn publication refresh` checks for changes. |

Look at the [shape of the note’s address](identifiers.md#start-with-the-address).

```text
ids://NETWORK/OWNER/COLLECTION/KEY?schema=personal/note/1
```

The address names the item and its format. It leaves out both the editor and the storage provider. Mira can change editors because Notes and Quill understand the same schema. She can move the collection because the IRS supplies the current provider when a client looks it up.

The [two-installation test](../../../tests/application-runtime/combined.py) passes a note reference from Notes to Publisher. Both readers open the released edition. Jo’s separate `tn get` requests for the linked items fail. A reader can verify a list without fetching any of its targets.

## From a conversation to a link

The experiment below isolates the note. Mira sends Jo its link directly. Once she grants access, he sees “Meet at the orchard”. Mira changes her signing key, then corrects the note. The same link now says “Meet at the north gate”. How can Jo verify the first version after the key change? Can he still fetch the new one after Mira withdraws his grant?

[Run the experiment](#follow-fridays-note) or [start with identifiers](identifiers.md). For the decisions a human operator makes along the way, see the [administrator’s guide](../administration.md). For a first application, [build Tally](../application-development.md).

## Reading paths

| Part | Chapters |
| --- | --- |
| Foundations | 1. [Names, identities and addresses](identifiers.md) · 2. [Cryptography](cryptography.md) · 3. [Signed statements and verification](signed-statements.md) · 4. [Identity and recognition](identity.md) |
| Communication and authority | 5. [Connections](connections.md) · 6. [Requests](requests.md) · 7. [Authorization](authorization.md) · 8. [Networks and federation](federation.md) |
| Data and continuity | 9. [Data organization](data.md) · 10. [Private data](privacy.md) · 11. [History, consistency and failure](consistency.md) · 12. [Recovery](recovery.md) |
| Building and extending the system | 13. [Native clients](native-clients.md) · 14. [Network services](services.md) · 15. [Application runtime](runtime.md) · 16. [Independent implementations](interoperability.md) |

For a short path through the code, [sign a statement in Python](signed-statements.md#sign-once-and-ask-three-questions), [check a directory answer](identity.md#verify-a-lookup) and [follow a request through the provider](requests.md#put-the-item-on-the-wire). To build something, [write a Rust service and query it from Python](services.md#write-a-query-for-the-room).

The source links go to this checkout. The [protocol references](../../README.md#documentation-map) give exact formats and the [architecture decisions](../../decisions/) explain the tradeoffs.

## Follow Friday’s note

Run commands in this series from the repository root. [Prepare the workspace](../../../CONTRIBUTING.md#prepare-the-workspace) once. For exercises using Unix sockets, follow the [offline launcher setup](../../../tests/sandbox/README.md#install-a-trusted-copy). Build the [acceptance programs](../../../CONTRIBUTING.md#choose-checks) before running `spec` commands. The `experiment` command builds its own programs offline.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/network/friday.py
```

The [driver](../../../experiments/network/friday.py) runs a local operator, a signing agent and two personas in a disposable installation. It uses scripted approvals for test keys. The note is plain text at the storage service. To make the decisions yourself, follow [the two-persona exercise](../administration.md#try-it-with-two-personas) through the first successful read.

Start with the ordinary command `tn --context jo@home get "$LINK"`. Jo has already enrolled. His operator permits contact with both services and lookup of this collection. The first read still fails. Follow the path again after Mira grants Jo one item.

```text
Jo's client                    IRS                              IDS
     |                            |                               |
     |-- locate Mira's notes ---->|                               |
     |<-- signed assignment ------|                               |
     |                                                            |
     |-- introduce Jo to the assigned provider ------------------->|
     |<-- signed welcome -----------------------------------------|
     |-- request Friday ----------------------------------------->|
     |                                      check Jo's right here |
     |<-- signed record, original lookup, answer and receipt ------|
     |                                                            |
     +-- verify evidence, match link, show value
```

1. **Select a caller.** [`Command::Get`](../../../runtime/tn/src/main.rs) opens a session under `jo@home`. [`Session::reference`](../../../runtime/tn/src/links.rs) parses the link and checks its network GUID against the selected context. The context supplies the trusted network key. Sending Jo a link gives Mira no power to choose that key for him.
2. **Locate the collection.** [`open_collection_at`](../../../crates/trust-client/src/routing.rs) makes a fresh private lookup at the IRS. The answer names the assigned IDS. The client introduces Jo to that provider. The [NCS checks admission](connections.md#introduce-the-two-ends) for each circuit, first to the IRS and then to the IDS. A provider move can change this step while the link stays the same.
3. **Decide whether to serve Jo.** [`inspect`](../../../crates/trust-client/src/resources.rs) sends `Request::Read(item)`. The [IDS read handler](../../../services/identity/src/collections.rs) checks the collection state and the caller’s access to this item before returning its current value. This is where the first attempt failed.
4. **Check two points in time.** The lookup in step 2 located today’s provider. The returned [`Stored`](../../../crates/trust-protocol/src/resources.rs) carries the lookup and signed answer used when the provider accepted the record. [`verify_at`](../../../crates/trust-protocol/src/resources/transfer.rs) relates that assignment to the current one. The verifier checks Mira’s record under the credential in the earlier answer and checks the accepting provider’s signature over the record and answer references. This is why Jo can read the first edition after Mira rotates her key.
5. **Apply the link.** [`Session::read`](../../../runtime/tn/src/links.rs) checks the record against the link, including an exact revision and digest if present. Only then does [`Session::get`](../../../runtime/tn/src/records.rs) display the inline text.

### Read the results

Compare the first two links printed by the driver. Find the second link’s `digest` in the acceptance receipt. Then follow the two reads after Mira’s edit. The stable link gives Jo the new directions. Opening the exact link fails because the current record changed. A pin lets Jo detect that change. It supplies no historical fetch service.

Finally, the driver withdraws the grant and repeats the read under both personas. Jo gets a permission error even with a valid address. Mira still sees the new directions. Changing a provider’s answer to a future request cannot take a copy back from Jo.

[Next · Names, identities and addresses](identifiers.md)
