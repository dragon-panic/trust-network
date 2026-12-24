# Reach a Trust Network from another machine

**Retired · 19 December 2026** · [Connectivity](../docs/architecture/transport.md) · [Resources and allocations](../docs/services/transit.md) · [Trust Internet design](../docs/design/trust-network-design.md)

## Implementation and verification

The [operator](../docs/applications/tn-node.md#serve-one-reader-on-a-private-lan) and [reader](../docs/applications/invitations.md#join-over-a-private-lan) can use a configured private LAN. Local IPC remains the default. The [single-host lab](../tests/netlab/README.md) runs the CLI and signing agents in private guests. The workshop uses the [runtime](../docs/services/transit.md) and [Kerux](../docs/experiments/media-indexed.md) through fixed lab programs. It simulates settlement. The measurements cover Linux namespaces, with a separate offline preflight test for guest-managed interfaces. A physical LAN and independently managed VMs remain outside these results.

| Check | Result |
| --- | --- |
| [Network matrix](../tests/netlab/run.sh) | All 34 runs passed the independent [report checker](../tests/netlab/workloads/check.py). Each direct exercise uses one medium. Each three-link exercise also runs with TAP, veth and TUN together. |
| [Interrupted screening](../docs/experiments/virtual-links.md#reconcile-one-viewing) | Twelve interrupted orders recovered the original dispatch and reproduced the same WebM, decoded video and PCM audio. The mixed A cut incurred 9,406,280 nanocents and released the remaining hold. Relay exit with zero budget required a free offer. |
| [Shared spending](../docs/experiments/virtual-links.md#race-two-laptops) and [contention](../docs/experiments/virtual-links.md#measure-the-shared-line) | One additional GB across two buyers at the original price. Five backlogged senders shared a single shaped interface. Synthetic player deadlines and decoded screening output were measured separately. |
| [Offline tests](../tests/README.md#live-transit-and-wire-formats) | Workspace snapshot passed all 265 acceptance scenarios plus unit, integration and documentation tests. The focused run covered the final transit changes in 47 scenarios and 194 steps across eleven features. Counts overlap. Architecture checks, the outside SDK client and four Python/Rust vector comparisons passed. |

The original scope draws on five design notes in the planning checkout, `docs/design/trust-network-connectivity.md`, `docs/design/trust-network-resources.md`, `docs/design/trust-network-communities.md`, `docs/design/trust-network-relationships.md` and `docs/design/trust-network-publishing.md`. The scope and checks follow. The [trial report](../docs/experiments/virtual-links.md) contains the measurements, limitations and commands for independent reproduction.

**First useful result** — Mira starts her network on one Linux machine. Jo joins from a second machine on the same LAN, enrolls a reader and opens Friday's signed note with `tn get`. Neither machine needs public Internet access. They share no filesystem, account, wallet or operator console. Withdrawing the item grant stops the next read while both machines remain connected.

**First field trial** — Put a cooperative's relay between a laptop and the workshop's services and cache. Start the class with the Internet disconnected. Restore a second, independent path, cut the first during playback and finish the same edition within one class budget. The teacher should be able to explain both the interruption and the bill.

**One Linux host must be enough to run the whole trial.** Give each machine its own network stack. Run the same binaries, observe the interfaces carrying the traffic and pull a virtual cable while the film plays. A physical LAN is a later cross-check.

Ship the two-machine read in steps 1–3 under a standing, zero-price allowance. Steps 4–6 test the cooperative's relay, fallback purchases and shared capacity. Keep local operation the default throughout. Defer public discovery of nodes, NAT traversal, native radio drivers, buyer-assembled routes, concurrent multipath and real settlement until the trial shows what they would buy.

## What must survive a change of carrier

| Decision | Who makes it | What to check independently |
| --- | --- | --- |
| Which network and services did I intend to reach? | Participant, then the pinned Identity Resolution Service (IRS) | Invitation, current credentials, exact profiles and the authoritative collection assignment |
| May I attach, enroll or open a circuit? | Attachment service, registrar and Network Circuit Service (NCS) respectively | Scope and expiry of access, recognized key and current actor-to-service admission |
| May I see this note or play this edition? | Owner and relying services, including the Identity Data Service (IDS) | Lookup visibility, item permission, signed revision and any separate reader key or entitlement |
| Who will carry the bytes? | Each participating node operator | Directional route, live forwarding authority, shared capacity and usage limits |
| Who can commit the class's money? | Treasurer and purchasing delegate | Accepted terms, reservations, measured usage and unsettled charges |

An attachment can succeed while onward delivery is pending. A paid route can carry a refusal. Withdrawing transit ends carriage under that grant. It leaves the workshop roster, private follows, publisher signatures, independent grants and debts alone. Test those [subscription and publication boundaries](../docs/experiments/virtual-links.md#replace-the-supplier) by replacing the carrier and the cache separately. Require no [federation of identity records](../docs/decisions/0026-scoped-federation.md) to buy transit.

## 0. Build the virtual network lab

**UDP, calculator and signed note trials verified** — [Installed launcher](../tests/netlab/README.md) and [observations](../docs/experiments/virtual-links.md). The direct and three-machine probes pass, including a mixed TAP/veth/TUN run. The signed calculator and separate reader installations run on each direct medium after isolation checks. The [console](../tests/netlab/README.md#use-the-guest-consoles) keeps the agents, operator, reader and relay live behind a command selector. The [two-laptop race](../docs/experiments/virtual-links.md#race-two-laptops) uses separate namespaces. The [external guest preflight](../tests/netlab/README.md#use-preconfigured-guest-devices) has offline configuration tests. All measured links are lab-owned Linux devices.

Start alongside step 1. Put the topology and unattended scenarios in [experiments/network](../experiments/network/). Give the same runner an interactive mode that keeps the operator, agent and client terminals open and lets the tester cut and restore individual links. Both modes use the same topology, link controls and observations.

### Start the lab from a dedicated launcher

Keep [`tn-ipc-test`](../tests/sandbox/README.md) for offline checks. Its [socket filter](../tests/sandbox/launcher.c) denies IP sockets and [children inherit that filter](https://man7.org/linux/man-pages/man2/seccomp.2.html). Precreating interfaces on the host would leave the tests unable to open UDP sockets.

- [x] Install a separately reviewed `tn-net-test` binary outside the writable checkout. Scope repeat approval to its absolute path and fixed test selectors. Start it outside the parent filter. It creates the isolated lab before running any checkout code. Never grant blanket approval to a shell, a workspace script or `unshare`.
- [x] Create a fresh [user namespace](https://man7.org/linux/man-pages/man7/user_namespaces.7.html) and disconnected network namespace as the invoking user. The supervisor owns the per-machine namespaces, virtual links and traffic controls for one run. Create no persistent host devices. Retain a narrow control interface for predefined link changes. Tie the lifetime of all children and device descriptors to the supervisor.
- [x] Launch each machine's workloads inside its assigned network namespace with private process and filesystem views. Keep source and dependencies read-only. Drop capabilities, close inherited descriptors and restrict socket creation to local IPC and the UDP needed by the trial. Verify confinement before starting project code. Keep these checks and the privileged setup in the installed launcher.

### Give each machine its own interfaces

Create a private [Linux network namespace](https://man7.org/linux/man-pages/man7/network_namespaces.7.html) per machine, with its own routes, ports and loopback. Isolate writable homes, temporary directories and filesystem sockets separately. Only processes on the same machine may share local IPC. Pass the invitation through an explicit exchange. Never mount another machine's operator home or cache.

| Link | First interface | Second interface | Direct exercise | Workshop exercise |
| --- | --- | --- | --- | --- |
| A · rooftop | laptop `roof0` · `10.77.1.1/30` | relay `west0` · `10.77.1.2/30` | absent | up |
| B · leased line | relay `east0` · `10.77.2.1/30` | host `line0` · `10.77.2.2/30` | absent | up |
| C · independent carrier | laptop `alt0` · `10.77.3.1/30` | host `alt0` · `10.77.3.2/30` | up | down until enabled |

Use only connected routes. Disable kernel IP forwarding on the relay. It must receive one QUIC stream and send another under its TN forwarding rules. With C down, killing the relay must interrupt delivery even when A and B stay up. For the budget race add a second laptop namespace with its own A and C pairs on fresh subnets and the same spending delegation.

### Choose the medium per link

- [x] Default to a [veth pair](https://man7.org/linux/man-pages/man4/veth.4.html) per link. Run this topology without requiring `/dev/net/tun`.
- [x] Support [TUN and TAP](https://docs.kernel.org/networking/tuntap.html) independently. For TUN, connect the two endpoint descriptors with a bounded bidirectional userspace forwarder carrying IP packets. For TAP, carry whole Ethernet frames, including neighbor discovery, through an isolated virtual switch or a two-port forwarder. Keep each pair on its own segment. Closing the forwarder must break that link. A pair of named devices alone provides no path.
- [x] Keep interface creation and packet forwarding in the lab. The runtime uses ordinary UDP sockets on the configured addresses. Also accept preconfigured interfaces in isolated guests. Record who owns each device, validate its addresses and routes and leave externally managed devices intact.
- [x] Run the full suite with veth, TUN, TAP and a mixed topology with A on TAP, B on veth and C on TUN. Allow the tester to replace one link at a time without changing a scenario, service pin, assignment or player. Report the requested and actual medium for every link.

### Prove the path before testing Trust Network

1. Probe namespace creation, `ip`, `tc`, the selected device drivers and required traffic controls. Keep `/dev/net/tun` out of TN processes. Attach no physical interface, host bridge, NAT or default route. Explicitly disable and read back IPv4 and IPv6 forwarding inside each machine. Wait for carrier on both ends of each enabled veth pair with a deadline. Repeat after a cut and restore. Stop if isolation fails or a requested medium is unavailable. Never substitute loopback or report an unrun case as passed.
2. Send numbered UDP probes in both directions on each enabled link. Verify the receiving interface, source address and per-interface counter deltas. Check that disabled links, non-neighbors and other machines' local IPC endpoints are unreachable. Repeat with one link down, then up. Exclude probes from the measured run.
3. Apply [`tc netem`](https://man7.org/linux/man-pages/man8/tc-netem.8.html) on individual sending interfaces for directional delay, jitter, loss, duplication and reordering. Vary MTU and rate separately. Test both a link-down event and a silent black hole with the device still up. Record the seed, actual settings and transition times. Inject a duplicate TN frame separately to exercise the meter even when QUIC discards duplicate packets.
4. Save a redacted run report with topology, selected sockets, per-direction packet and byte counts, route decisions, failure times, verified blocks and charges. Keep the control channel out of the data path. On exit, timeout or interrupted setup, stop children, close descriptors and release only lab-owned resources. Verify cleanup and immediately rerun with the same names.

**First lab check** — Run the UDP probes before the QUIC adapter exists. Bring all three links up, stop the TUN or TAP forwarder for one link and show that the other two still work. Repeat the same cut with veth. Reset C to the scenario's starting state before launching TN. A probe report establishes the wiring. Each later step still needs its own end-to-end result.

## 1. Remove filesystem assumptions from routed calls

**Local checks verified** — [Typed methods](../docs/architecture/transport.md), [decision](../docs/decisions/0050-routed-destinations.md), [signed Python vectors](../interop/identity_resources.py) and [device scenarios](../features/network/devices.feature). The routed tests use two local contacts. The direct calculator separately exercises QUIC. The offline launcher passed the five network feature files below, collection exit, architecture and the [personal note baseline](../experiments/network/local.py). Run the latter with `tn-ipc-test experiment experiments/network/local.py` to check the same note, signature and receipt across restart and the outside SDK's deadline and zero spending limit.

- [x] Start with the [two-profile calculator](../tests/acceptance/service_registration.rs). Run its existing signed introduction, query and refusal through FIFO and an in-memory duplex stream. Split reads and writes explicitly so a caller needn't clone a pipe. Carry one deadline through opening, reads, writes and cancellation. Test fragmented lengths, truncation, timeouts, peer close and a blocked writer.
- [x] Preserve a typed connection method from bootstrap or verified resolution to the adapter. Keep installation paths separate. Cover public questions, private lookups, provider admission callbacks, [public reads](../crates/trust-client/src/public.rs), preferences, invitations and service advertisement. Keep [recovery](../docs/decisions/0027-recovery-service.md) local until its separate bootstrap policy is tested. Audit direct uses of `Pipe`, `try_clone`, `with_timeout` and endpoint path operations.
- [x] Verify [signed methods and locators](../crates/trust-protocol/src/resolution.rs) in their original representation. Choose the first installed method allowed by local policy for this network, destination and profile. Restrict bare paths and `local-fifo/1` to trusted local configuration. A remote advertisement must never select a local file, subprocess or arbitrary network address. Fail closed on invalid evidence or refusal. Report unsupported, disallowed and unreachable separately.
- [x] For the trial, give a routed service a stable, opaque destination within a network. Put that destination in a versioned method, including the serialized method in an assigned IDS locator. Map it to approved link contacts locally, then through authorized route setup in step 4. Keep the physical next hop out of the assignment. An [IRS service registration](../docs/decisions/0035-irs-service-registration.md) can advertise reachability but cannot override the [assigned IDS](../docs/decisions/0005-collection-resolution.md).
- [x] Keep the [SDK](../src/lib.rs) call in terms of actor, pinned network, service and profile. Let the caller inherit or narrow a delivery policy with a deadline, required service level and spending ceiling. Default to zero new spending. Keep routing tables, provider journals and QUIC handles out of applications.

**Check** — The same SDK client obtains 42 for 19 + 23 over both adapters. Mixed method lists, an unsupported method, a wrong profile on a shared listener and a remote offer of a local pipe each exercise the expected selection or refusal. Changing the next hop leaves the signed assignment byte-for-byte intact.

## 2. Make one direct link work across a LAN

**Pre-enrolled calculator verified** — [Three direct runs](../docs/experiments/virtual-links.md#resolve-a-service-and-call-it-across-link-c) and [service authentication](../docs/decisions/0051-service-transport.md). All returned 42 exactly once, with the other calls denied, rejected or stalled as expected. The test uses an isolated host fixture. A separate offline trial passed with both default and [routed IDS placements](../docs/applications/tn-node.md#use-a-stable-ids-destination), preserving the signed note and receipt across restart. The [operator link policy](../docs/applications/tn-node.md#serve-one-reader-on-a-private-lan) and [remote onboarding](../docs/applications/invitations.md#join-over-a-private-lan) work on all three media. The calculator fills eight streams, times out the ninth and recovers under packet duplication. The budget race uses the same port on distinct interfaces. The veth A cut removes a live device pair. See the [recorded adapter comparison](../docs/experiments/virtual-links.md#compare-the-adapters).

- [x] Run the direct exercise from the [virtual lab](#0-build-the-virtual-network-lab) over C. Capture a baseline with the existing local network. The first remote run needs two namespaces, a pre-enrolled actor and a pinned service. It can proceed without remote enrollment.
- [x] Add explicit bind, advertised contact and outbound peer policy to [tn-node](../tools/tn-node/src/main.rs). Start with configured IP literals and UDP ports on a private LAN. No IP sockets, browsing or address probes on ordinary local startup. Keep operator homes, FIFO paths, health checks and interprocess controls private. Separate these from exported contacts in [setup](../tools/tn-node/src/setup.rs) and [standalone providers](../tools/tn-node/src/standalone.rs). Use fresh pilot homes with routed locators. Give the local operator a trusted local mapping to the same destination.
- [x] Bind each listener and outgoing link to its configured local address and interface. Keep device names local to the operator. Enforce the permitted egress and ingress even on a multihomed node. Test a missing device, a wrong interface, identical port numbers on different interfaces and removal during a transfer. Forbid wildcard fallback and automatic QUIC migration to an unapproved path.
- [x] Use a maintained QUIC implementation behind [trust-transport](../crates/trust-transport/). One authenticated link between neighbors can carry several [bidirectional streams](https://www.rfc-editor.org/rfc/rfc9000.html#section-2). Start with one per exchange or active circuit. Define a versioned, length-prefixed link frame and a maximum payload. Preserve the [existing inner framing](../crates/trust-transport/src/lib.rs) of 1 byte to 1 MiB. Split across link frames as needed. Test multiple messages in one read and one message across many reads.
- [x] Keep asynchronous I/O behind the adapter. Bound concurrent handshakes, streams, workers, queued bytes per peer and total memory. Set handshake, idle and operation deadlines. Apply backpressure when the next hop stalls. Limit unauthenticated work before opening a handler. Keep capacity for control traffic. Cancel and reclaim resources on disconnect.
- [x] Protect the whole exchange to the **service** from the first remote trial. Today [`Channel::connect`](../crates/trust-transport/src/lib.rs) sends a signed actor introduction before checking the welcome, and `Authority::ask` sends a directory question outside the circuit. The [Service Host relay](../services/service-host/src/lib.rs) even reads that introduction. Hop encryption alone would expose both exchanges at the relay.
- [x] Trial a library TLS 1.3 session over the routed byte stream, terminated in the selected service process. Pin its transport key separately from the neighbor's. Obtain the bootstrap pin through the independently checked invitation or test configuration. For subsequent services verify a time-limited binding of the transport key to the network, destination and profile signed by the expected service credential from the verified registration or assignment. Renewing that binding should require no collection handoff. Test key replacement and expiry.
- [x] Keep credentials and identifying requests out of [Initial packets](https://www.rfc-editor.org/rfc/rfc9001.html#section-5) and disable [early data](https://www.rfc-editor.org/rfc/rfc8446.html#section-8). Verify the service before sending a question, signed introduction or private proof. Measure the extra handshake and encryption cost of this design on a direct link and through a relay.
- [x] Inside that session keep the nonce-bound IRS answer, signed `Connect` and `Welcome`, encrypted sequences and [circuit checks](../services/circuit/src/lib.rs). Expose only selected operations and exact profiles in [directory dispatch](../services/service-host/src/directory_host.rs) and [service dispatch](../services/service-host/src/endpoint.rs). Keep provider-to-IRS checks local on this host. Preserve the narrow [public Directory lease](../docs/decisions/0048-public-query-admission.md).

**Check** — With a pre-enrolled test actor and a standing allowance, run the calculator from the other machine. Verify both allow and deny, a wrong transport key, a wrong service credential, replay on a fresh session and revocation on an open circuit. Stall one stream while another completes. Disable remote exposure and repeat the local exercise.

## 3. Join from an empty laptop and read one note

**Direct read verified** — [Recorded veth, TUN and TAP runs](../docs/experiments/virtual-links.md#read-one-signed-note), [reader attachment decision](../docs/decisions/0052-reader-attachment.md) and [independent vectors](../interop/attachment.py). Two different agent-held credentials raced for one offer, the winner recovered the same receipt after restart, and withdrawing the item stopped the next request on the open circuit. The trial uses a preconfigured LAN peer and zero-price carriage. Blocking the local IDS port during join produced a saved attachment with delivery pending. The subsequent operation succeeded without another join.

- [x] Extend [invite and join](../runtime/tn/src/invitation.rs) to carry the network issuer, attachment service, approved first contact and independent verification information. Inspection stays offline. Compare the fingerprint before dialing. Keep [endpoint replacement explicit](../docs/decisions/0024-invitations.md) and [suspend conflicting pins](../docs/decisions/0049-irs-resource-store.md). The laptop can attach to several networks without founding one.
- [x] Give the first link a short, rate- and byte-limited allowance to the attachment service alone. For the pilot, host that profile with the NCS under the network credential. Open a restricted encrypted circuit with a temporary session identity before ordinary IRS recognition is available. Use the [restricted bootstrap precedent](../docs/decisions/0027-recovery-service.md). Answer the live network challenge inside this circuit so installation needs no prior route to the IRS. Permit only that challenge, a request for terms and scoped access, and optionally one enrollment application. Close the allowance on completion, exhaustion or timeout. Require no permanent device ID.
- [x] Return signed access scope, expiry, relevant claims and references for IRS, IDS and NCS. Arrange onward carriage separately. Surface **attached, delivery pending** if it fails. A retry of route setup must neither consume a second invitation nor repeat enrollment. On the direct LAN the operator can preconfigure all approved destinations on one link.
- [x] The [existing offer ID](../crates/trust-client/src/invitation.rs) is public. Keep any private one-use credential separate and present it only inside the verified circuit. For a later `tn network enroll --offer` request, reopen the restricted circuit under a fresh allowance. Reuse the [offer reservation and receipt](../tools/tn-node/src/requests/offers.rs) for a narrow remote submission with bounded pending requests and local operator approval. Preserve the signed application, recovery consent, expiry, withdrawal race and exact retry after a lost reply. Never export the [general apply socket](../crates/trust-client/src/local_operator.rs), agent, wallet, shutdown or approval console.
- [x] Repeat [Friday's note](../docs/applications/invitations.md#share-fridays-note-with-a-separate-reader) across machines. Mira approves the two circuit permissions and lookup visibility locally, then grants one item. Jo uses his own agent, selected context and the original address. Check the signature and receipt. Keep enrollment, permissions and grants independently inspectable.

**Release gate** — A copied public invitation attaches an empty client. It cannot read a note. Race two claims for one offer and recover exactly one enrollment receipt across a restart. Omit each permission in turn. With all present, Friday opens and Monday stays private. Withdraw Friday on the open circuit. Restart both hosts with the Internet disconnected and verify the withdrawal survives. Document the [operator setup](../docs/applications/tn-node.md), [reader-only setup](../docs/applications/tn.md#start-with-an-existing-network) and exactly what crosses between them.

## 4. Carry the same exchanges through one relay

**Relayed reader verified** — [Four measured runs](../docs/experiments/virtual-links.md#carry-the-note-through-the-relay) used the fixed management agreement with no packets on C. [Provider tests](../features/network/transit.feature) check durable quota, rejected frames and withdrawal separately. The trusted neighbor's substitute service fails the laptop's first attachment. The [screening](../docs/experiments/virtual-links.md#change-carriers-during-playback) exercises a second signed agreement and withdrawal with both cables up.

Run the laptop, cooperative relay and workshop host with separate homes and keys. Block the direct path. The host runs IRS, NCS, IDS and a zero-price Archive. The relay starts from local instructions with only a bounded bootstrap path and its own management path. Keep [queued delivery](../services/relay/) and its pull receipts separate from live forwarding.

```text
Laptop                    Cooperative relay              Workshop host
  |--- QUIC link A ------------>|--- QUIC link B ------------>|
  |<============ encrypted actor-to-service circuit ==========>|
  |                                                           |
  |----- independent link C, disabled at startup ------------->|
```

- [x] Model nodes, resources, allocations, directional links, routes and frames in the infrastructure runtime. Keep identity, claim, circuit and message as the protocol objects. A route is a contiguous sequence of links in one direction. Record frame limits, ordering, loss and protection per link. Start with provider-selected paths. One route may serve many circuits.
- [x] The workshop requests carriage under a standing agreement. NCS coordinates with the provider. Each operator authorizes only its own allocation and installs its own rules through a scoped node management circuit. Bind the laptop's temporary link key to the authorized use through that instruction. The relay never needs the enrollment claim. Hold capacity briefly, confirm both directions before reporting ready, then release or time out every partial installation on failure.
- [x] Bind the authenticated incoming link session, direction, local label and lease generation to the permitted sender, allocation, next link and outgoing label. Exercise `42 → 17` outbound and `23 → 81` on return. Authenticate, reject replay and check quota **before** forwarding or charging. Check both transport duplicates and a repeated frame sequence within a binding. A label alone conveys no spending authority. Reject unknown, stale, wrong-link and withdrawn bindings. Drop queued work no longer authorized.
- [x] Renew, release, expire or revoke the allocation independently of service permissions. Deliver withdrawals to [each enforcing operator](../docs/decisions/0007-service-revocation.md), track missing receipts and bound disconnected reliance by lease expiry. Establish fresh link sessions and bindings after restart.

**Check** — Read Friday and retrieve a verified block with direct access disabled. Substitute the attachment service behind a valid relay. The client sends no private proof to the substitute. Inspect what the relay can see after hop decryption, including neighbors, labels, timing and volume. It must receive no actor introduction, invitation secret, directory question, title, block request or content key in clear. Refuse the return leg, replay a metered frame and withdraw transit midstream. Check for stranded holds, duplicate forwarding and duplicate charges.

## 5. Change paths during playback without resetting the budget

**Controlled accounting verified** — [Delegation and provider journals](../docs/decisions/0053-transit-authority.md) and [concurrent buyer checks](../tests/acceptance/transit.rs). The simulated readings use decimal GB. The five-byte frame trial checks actual admission decisions. The [Kerux network source](../capabilities/media-delivery/src/indexed/network.rs) verifies the original dispatch after interruption. [All twelve screening runs](../docs/experiments/virtual-links.md#reconcile-one-viewing) recover the same output and reconcile the bill.

- [x] Add an explicitly authorized network source behind [Kerux's indexed source interface](../capabilities/webm/src/indexed.rs). Keep the [cache-only source](../tests/fixtures/tn-source.rs) offline. Use one signed fixture and the same player across direct, relayed and fallback runs. Check the signed edition, pass and reader material. Fetch missing ciphertext by hash through the [Archive client](../crates/trust-archive-client/src/lib.rs). Keep application credentials, spending decisions and routes outside the [player workers](../docs/decisions/0030-local-application-authority.md).
- [x] On path loss, select only an independently authorized alternative meeting the requested delivery terms. Open fresh sessions and recheck necessary evidence. Resume at verified blocks and [output checkpoints](../capabilities/webm/src/progress.rs). Compare decoded output with uninterrupted playback. A hop acknowledgment cannot settle an order. Reconcile ambiguous commands by original request and receipt before retrying. Report unavailable, expired, over budget and unknown outcome separately.
- [x] Simulate offers and a meter locally. Trace a resource pool through a versioned offer, signed acceptance, allocation and usage observations. Pin the direction, units, measurement point, exclusions and dispute evidence. The provider records the beneficiary, pool, rights, lease, limits and shared accounting scope. Keep transit separate from [Archive purchases](../docs/decisions/0041-archive-payment-evidence.md) and [screening credit](../services/metering/).
- [x] Have the workshop serialize reservations against one durable delegation across devices and carriers before accepting a purchase. Spending authority grants no node administration. Use exact integer accounting. Deduct settled usage and outstanding commitments once. Retain uncertain holds until reconciled. Disconnected buyers can use only previously partitioned allowances.

| Class budget trial | Expected result |
| --- | --- |
| Authorize 20 cents total at 5 cents per decimal GB of accepted downstream payload, prorated by byte, excluding link retransmissions | At most 4 GB across all laptops |
| Settle 3 GB, restart the buyer, then switch to 10 cents per GB | 15 cents earned, 5 cents left, at most 500 MB more |
| Race two laptops for the last five cents, lose a receipt and restart | No overspend or duplicate settlement. Show any blocked amount and its reason |
| Exhaust the budget with the film still authorized | Pause, use an eligible free path or request new authority |

Use controlled counters for the GB examples. Record actual wire, metered and verified bytes separately for the small film. Keep the original price and meter evidence after an offer changes.

**Path check** — Start with an empty laptop cache. After the first verified block, bring C up but withhold purchase authority. Cut A while more blocks are needed. Playback must pause once buffered data runs out, with no film traffic on C. Authorize fallback and verify the next missing block arrives over C. Repeat with C authorized in advance and B failing. Check per-link traffic and the final bill against the same playback timeline. Keep unrelated management traffic separate.

## 6. Explain the missing 18 Mbps

**Controlled scheduling verified** — [Aligned interval tests](../services/transit/src/capacity.rs) check 100, 50 and 20 Mbps, 2/18 and 12/8, five results of 8 Mbps against 10 Mbps promises, the monitoring gap and binding ratio. The [five-sender trial](../docs/experiments/virtual-links.md#measure-the-shared-line) compares signed departures on one shared line to verified arrivals and simulated playback deadlines on all four topologies. The screening tests real decoded output separately.

Count a shared bottleneck once even if several links or routes cross it. Schedule by allocation within each pool, direction and interval. Serve eligible floors first, then divide spare capacity by weight up to each ceiling. Let each workshop divide its share among its circuits. Use a controlled clock and payload rate for [the five-workshop trial](../docs/experiments/virtual-links.md#measure-the-shared-line). Measure eligible departures at the relay in aligned one-second intervals with continuously backlogged queues. Report player throughput separately.

| Trial | Expected observation |
| --- | --- |
| Five grants on 100 Mbps, each with a 10 Mbps floor, 100 Mbps sustained ceiling and equal weight | 50% reserved, 5:1 oversubscription. One, two and five busy workshops get 100, 50 and 20 Mbps each respectively |
| One workshop opens nine restore circuits and one player | Its share stays 20 Mbps. Local priority changes video/restore from 2/18 to 12/8. The other four retain 80 combined |
| Reduce capacity to 40 Mbps with equal reductions | Each gets 8 Mbps. Retain five 10 Mbps promises and record five misses |
| Stop monitoring for a minute, then add a sixth customer at restored capacity | Show the gap. Distinguish a dated 5:1 observation from a binding ceiling that would prevent 6:1 |
| Restart and reroute with 1 GB left | All devices together consume at most 1 GB more |

Show demand, entitlement, delivered bytes, queue delay, stalls and known constraints together. Record issuer, terms, measurement point, interval, units, sample counts and missing evidence. Keep details private to the parties. A 12 Mbps player still exceeds a 10 Mbps guarantee even after the scheduling fix.

Repeat with five independent workloads behind A. Put one shared downstream limit on the relay's `west0`. Drive it from 100 to 40 Mbps. Keep exact payload assertions in the controlled-clock trial. In the virtual lab report measured rates and tolerances over stated intervals, accounting for protocol overhead and host scheduling. Compare the relay's eligible payload with interface counters and the player's verified bytes.

## Verification and handoff

- [x] Add draft cases above to [network features](../features/network/) and [acceptance tests](../tests/acceptance/) as each step lands. Keep deterministic link, clock, fault and meter tests runnable without IP. Add independent [wire vectors](../interop/) for new methods, invitations, signed grants and framing. Follow [workspace boundaries](../docs/decisions/0001-workspace.md) and update both Cargo lockfiles, including the [outside SDK consumer](../tests/architecture/consumer/).
- [x] Keep the [installed IPC launcher](../tests/sandbox/README.md) unchanged. It denies even loopback UDP. Use it for the local regression suite below. Use the separately isolated network lab for automated QUIC trials. Never rerun a failed sandbox check unrestricted.
- [x] Publish one-command interactive and unattended runs for each topology, with prerequisites, preflight, fault controls, expected results and cleanup. Exercise direct attachment, relay, fallback, cold start, revocation, accounting and contention on each medium. Use a capable Linux test host for any missing device coverage. Record in-memory, virtual network and physical trials separately.
- [x] Cold-start all three machines in the wrong order without Internet. Restore local authority, bootstrap rules, valid allocations, outstanding commitments and usage from [owner journals](../docs/decisions/0002-ddd-cqrs-event-sourcing.md) before reopening metered forwarding. Start the IRS without a directory lookup. Refuse affected operations when time or evidence is uncertain. Old sessions and labels must fail. Restore the independent path, cut the relay, then repeat with the budget exhausted.
- [x] Compare FIFO, direct and relayed runs for setup exchanges, time to first verified block, resume delay, peak queue bytes, memory and forwarding entries per allocation and per circuit. Replace the cache, then the carrier. Record approvals, lost state, costs and outstanding credits. Cancel the association feed and verify the independent follow still works.
- [x] Record lasting choices about endpoint authentication, attachment authority and allocation accounting as [ADRs](../docs/decisions/) when selected. Update [transport](../docs/architecture/transport.md), [operator](../docs/applications/tn-node.md), invitation, SDK and service guides with shipped behavior. Publish reproducible trials and redacted results under [experiments](../experiments/README.md). Retire this plan when a second operator can reproduce the screening and reconcile the bill.

The [interruption check](../docs/experiments/virtual-links.md) ended a live mixed lab and immediately recreated all six interfaces under the same names. The lab uses a fixed command selector for the operator, agents and reader in one terminal. The [offline IPC launcher](../tests/sandbox/README.md) stayed unchanged.

From the repository root on this checkout, the existing local checks are

```sh
/home/dragon/.local/bin/tn-ipc-test spec features/network/transit.feature features/network/collection_exit.feature features/network/devices.feature features/network/service_registration.feature features/network/networks.feature features/network/collection_resolution.feature features/network/federation.feature
/home/dragon/.local/bin/tn-ipc-test spec features/applications/personal_network.feature features/applications/publications.feature features/applications/indexed_media.feature features/services/public_mirrors.feature
/home/dragon/.local/bin/tn-ipc-test architecture
/home/dragon/.local/bin/tn-ipc-test workspace
```
