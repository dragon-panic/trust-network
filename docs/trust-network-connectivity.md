---
title: Connectivity in the Trust Network
date: 2026-12-19
status: proposal
tags: [trust-network, connectivity, infrastructure, transport, federation, resource-allocation]
---

# Connectivity in the Trust Network

*An architecture proposal to accompany [The Trust Internet](trust-network-design.md) and [Communities, markets and services](trust-network-communities.md).*

The workshop in Oaxaca has a new laptop and a class starting in ten minutes. The laptop can hear the neighborhood relay. The teacher has an invitation from the workshop. The relay operator has agreed to carry a little traffic for anyone who wants to attach. Can the class watch the grower’s video? Who pays to bring it across the rooftops?

We can manage connectivity through the same services, claims and agreements we use for everything else. Give each operator just enough local authority to start the machinery and reach the first service. From there the workshop can buy, share or supply its own infrastructure.

**Nodes link to nodes. A participant attaches to a network through a node. An identity can belong to a community. An actor opens a circuit to a service.** Each relationship has its own terms. The workshop can replace its carrier without enrolling the class again.

## What the application sees

The player asks for a circuit to a service that can supply the grower’s video. It can specify delivery requirements and a spending limit, or inherit them from the workshop. It sends messages and receives results. The runtime reports when delivery is unavailable, a budget runs out or an authorization expires. The player needs no rooftop address or map of the neighborhood.

A **circuit** is the authorized context for communication between an actor and a service. Its participants keep the active session state, including encryption keys. A **route** describes how the infrastructure can carry traffic. One route can serve many circuits. One circuit can use several routes, concurrently or over time. A local circuit can run entirely inside one machine.

Changing routes may interrupt delivery or require a fresh session. The existing authorization stays useful for as long as its terms allow. A claim permitting access to the video says nothing about who has agreed to pay the carrier.

Consider a [phone](trust-network-os.md) that goes to sleep on the workshop Wi-Fi and wakes on a metered cellular connection. The phone handles the radio. The workshop still decides whether its allowance covers that carrier. If the old route failed just after a provider accepted a paid request, recover the outcome under the original instruction before buying again. If nobody can yet establish the outcome, keep the commitment against the allowance and tell the viewer why playback is waiting.

## Six infrastructure concepts

The Trust Protocol keeps its four objects — identity, claim, circuit and message. The Trust Network (TN) runtime uses six additional concepts to manage delivery.

| Concept | Meaning |
| --- | --- |
| **Node** | An environment that provides resources under an operator’s authority. It can host actors and services, forward data or do both. |
| **Resource** | A scarce capacity such as compute, memory, storage or connectivity. |
| **Allocation** | A grant to use specified resources under limits and terms. It can cover one transfer, a standing reservation or a share of best-effort capacity. |
| **Link** | A point-to-point relationship through which two adjacent nodes can exchange data. Its properties may differ by direction. |
| **Route** | An ordered sequence of contiguous links in one direction. The return path can differ. |
| **Frame** | The unit a node sends across one link. A message may span many frames. A relay can change framing as it forwards the encrypted data. |

Two nodes might have both a fiber link and a radio link. A single access point might have twenty links drawing on the same radio. If it can supply 100 Mbps in aggregate under current conditions, twenty clients capable of 100 Mbps each still share that 100 Mbps. Account for the scarce capacity once. Model an access point that forwards traffic as a node. Where radios communicate directly, the links can share a resource without inventing a forwarding node.

An address is contact information in the context of a particular interface or link technology. It may be known before a link exists. A dedicated wire can make the other end implicit. A switch is a role a node performs. Routing chooses a path, forwarding moves data along it, and transport supplies agreed delivery behavior between specified endpoints.

## How the first network starts

Install the runtime on one machine. Its operator establishes local administrative authority, chooses the resources to make available and saves enough configuration to start the essential services after a power failure.

- **Create a network.** The operator provisions the founding identity and initial authority, then starts or arranges the Identity Resolution Service (IRS), Identity Data Service (IDS) and Network Circuit Service (NCS). All three can run in one local process. The founding operator can now attach locally.
- **Attach to an existing network.** The operator supplies contact and trust information for that network. The runtime can skip provisioning a new directory and its associated services.

An idle node can remain unattached. A configured relay can start forwarding under its operator’s standing instructions, including a path to its own management service. One laptop can maintain attachments to several networks, and one network can rent resources from many operators. A second laptop needn’t found a second institution.

With those services hosted locally, the group in Oaxaca can run the entire arrangement while disconnected from the public Internet. A group in the US can do the same. Neither needs to register with, discover or recognize the other. Later they can buy transit from each other, recognize selected claims, or do both under separate agreements.

## The first encrypted circuit

The apparent circle is that the laptop needs a working network to ask for access to the network. Two small decisions made in advance break the circle. The relay operator agrees to carry a limited exchange to one destination. The workshop gives the teacher a way to recognize that destination independently.

1. **Introduce the service.** The teacher scans an invitation supplied directly by the workshop. It identifies the network and its attachment service, gives contact information and supplies a trusted way to verify the service key. A private invitation may also carry a one-use admission credential. Keep the credential separate from public discovery information.
2. **Reach the service.** The laptop establishes a link to the relay. A preconfigured forwarding rule permits a small, rate-limited exchange with the attachment service, which can be part of the NCS. The relay can forward this exchange across an existing route. It need not run the service.
3. **Authenticate the destination.** An attachment agent on the laptop acts under an existing delegation or creates a temporary identity and credentials. It establishes an encrypted session directly with the attachment service, checking the service against the invitation. If verification fails, stop before disclosing a credential. A key advertised by the same unknown relay offers no independent assurance.
4. **Request access.** The service permits a restricted first circuit for attachment. Inside it, the actor presents the required proof or invitation and requests terms. The service checks the evidence, limits and expiry. It may allow anonymous access to a narrow set of operations. The workshop can refuse admission even after the secure exchange succeeds.
5. **Use the grant.** On acceptance, the service supplies the scope and lifetime of access, relevant claims and references to the IRS, IDS and NCS. Under a standing agreement, the workshop authorizes the relay to carry traffic to those services against the workshop’s allocation. The relay receives its own scoped instruction over a management circuit. The relay never needs the teacher’s admission credential.

The relay’s initial allowance ends on completion, timeout or exhaustion. It grants no general transit. If the workshop cannot secure onward connectivity, the runtime reports that admission succeeded and delivery is still pending. Otherwise a perfectly good directory can spend the morning handing out addresses nobody can reach.

The teacher’s laptop needs no permanent device identity. A cooperative can still require a credential for a particular rented radio if it has a reason to track that equipment.

## Who manages the infrastructure?

A node operator can expose a **node management service**. Its local administrator can use the same underlying operations at installation and during recovery. Remote callers need an authorized circuit and permission for the requested operation. A single delegation can cover a class of operations.

| Decision | Who makes it | What changes |
| --- | --- | --- |
| Offer resources | Operator | Publishes selected capacity, limits, terms and availability to chosen parties. |
| Procure connectivity | Workshop or its purchasing agent | Accepts an offer against a defined budget and records the agreement. |
| Allocate capacity | Provider | Checks shared resources and grants, limits or declines the request. |
| Select and install a route | Authorized routing agent and participating operators | Select a qualifying path. Each operator installs only the forwarding state it has agreed to support. |
| Carry traffic | Forwarding nodes | Enforce local limits, schedule frames, count eligible usage and report failures. |
| Renew or release | Parties to the allocation | Renew terms or remove the associated state and return capacity to the pool. |

The workshop can delegate permission to spend ten dollars on transit without giving its purchasing agent authority to deploy software on a relay. A provider can sell six months of connectivity under one agreement and serve thousands of circuits out of that allocation. No one has to hold an auction every time a student presses play.

## From a service request to a working route

The player names a service. The runtime uses the network’s resolution and circuit services to find an authorized way to reach a suitable instance. A connectivity provider can offer a path to that instance without publishing its internal topology. The workshop can also assemble a path from separate offers where the providers permit it. Either way, the runtime checks the path against the required delivery behavior, authority to spend and terms of carriage.

A route offer should say what the provider will deliver in each direction, for how long, at what price and where usage is measured. Distinguish measured throughput, latency, jitter and loss from any guarantees the provider is willing to make. An idle radio capable of 100 Mbps this morning may have very little capacity to sell at six tonight.

For the prototype, let the cooperative choose the path within its own infrastructure. Have it arrange forwarding in both directions before reporting the route ready. If a required operator declines, release provisional allocations or let their short leases expire. A failed attempt must leave neither a permanent reservation nor an open-ended bill.

### One relay on the roof

Suppose the laptop reaches the relay by radio and the relay reaches a cache over a leased line. The relay installs two local rules for an exchange with the cache.

| Incoming link | Label | Outgoing link | New label | Allocation |
| --- | ---: | --- | ---: | --- |
| Laptop radio | 42 | Leased line | 17 | Workshop evening plan |
| Leased line | 23 | Laptop radio | 81 | Workshop evening plan |

For a frame arriving on the laptop link with label 42, the relay checks that the sender can use the allocation, enforces its limits and forwards the encrypted bytes on the leased line under label 17. Unknown or expired bindings are dropped. The relay needs no student directory, video title or globally routable destination in each frame. This borrows the idea of [locally significant labels from MPLS](https://www.rfc-editor.org/rfc/rfc3031.html#section-3.1).

A label selects a rule. **Possession of the number 42 proves nothing about who should pay.**

### One design across different media

| Deployment | What supplies a link |
| --- | --- |
| Native | A driver exchanges frames directly over a local medium such as Ethernet. |
| Internet overlay | Two runtimes carry TN frames over an existing transport, initially QUIC over UDP/IP. |
| Mixed | The rooftop relay receives frames on a local radio link and sends them through an Internet tunnel. |
| Nested | A provider exposes an entire lower-level route as one link to a customer, subject to its resale terms. |

Each link driver describes what it can carry, including frame size, ordering, loss behavior and protection. The runtime can use transport packets internally without defining a universal TN packet. A provider exposing a route as a link remains responsible for what it promises if the path underneath changes.

For the first overlay implementation, use [QUIC streams](https://www.rfc-editor.org/rfc/rfc9000.html#section-2) with explicit frame lengths. Keep queues bounded and slow incoming traffic when the outgoing link stalls. A hop acknowledging bytes establishes only local progress. The player tracks verified video blocks so it can ask for missing ones after a break. Other services may need their own receipts or rules for retrying commands.

## What encryption buys at each layer

**Every circuit authenticates and encrypts messages end to end, including the first attachment exchange.** Keep admission secrets and sensitive identity claims out of discovery and early handshake traffic. Use an established authenticated key exchange and verify the expected service before sending them. [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html#appendix-C.5) describes external verification of a service key. [QUIC Initial packets](https://www.rfc-editor.org/rfc/rfc9001.html#section-5) offer no confidentiality for that material.

A secure link to the rooftop relay ends at the relay. The attachment circuit ends at the workshop. The relay can see its local labels, neighboring endpoints, timing and volume. Link encryption can conceal the enclosed TN labels and control traffic from a bystander. It cannot conceal them from the relay itself.

Suppose a bystander records a valid frame on a shared radio and sends it again. The player can discard duplicate data, but the relay may already have bought upstream capacity. **Authenticate the incoming traffic, bind it to the allocation and reject replays before forwarding or charging on a metered shared link.** Use the protection the transport already supplies where it meets those requirements. [IPsec ESP](https://www.rfc-editor.org/rfc/rfc4303.html#section-1) illustrates how integrity, replay protection and confidentiality can be specified separately.

Default to authenticated encryption on exposed links. A provider can rely on physical control of a dedicated connection where the parties accept that risk. A link that already meets the agreed requirements needs no extra TN encryption layer. Link checks also cannot establish that a carrier’s invoice is honest. The agreement still needs a meter and a way to challenge it.

## When the radio goes down

Give the workshop a standing plan that includes the rooftop route. For Thursday’s class the treasurer also permits **20 US cents total** in fallback charges. An alternative carrier offers an independent Internet path at **5 cents per GB**. For this example the carrier meters accepted downstream payload in decimal GB, prorated by byte, excluding link retransmissions. There is no minimum charge.

The radio dies. The purchasing agent can buy up to 4 GB. After several students have received 3 GB between them, the carrier has earned 15 cents. The fallback fails too. A third provider offers service at 10 cents per GB. The remaining five cents will buy **500 MB**. The student still has permission to watch the whole film.

The spending limit belongs to the delegation covering the class. A new route, a second laptop or a restarted agent cannot reset it. Reserve against that shared limit before authorizing concurrent purchases. Keep unsettled commitments charged against the limit until reconciled. In this example the first fallback carrier has already confirmed the final charge. If only a costlier path remains, reduce consumption where the application permits, pause or obtain new authority.

The example uses money to expose the accounting rule. The cooperative could instead allocate a nightly quota or exchange capacity with a neighbor. In each case the operator needs to know which promises draw on the same resource.

## The cold-start test

Turn off every machine in the workshop and the cooperative. Disconnect the public Internet. Start the machines in the wrong order.

Local operators must be able to restore the essential services, bootstrap paths and still-valid allocations from durable configuration. A machine hosting the directory cannot require a live directory lookup to start it. Restore spending commitments and usage records before reopening paid forwarding. Establish fresh sessions and forwarding bindings. If a permission has expired or its required evidence is unavailable, restrict the affected operation until authority can be restored.

Build the first experiment with three machines — a laptop, a relay and a host running the workshop services and cache. Give the laptop and host a second path over the Internet for the fallback tests. Simulate the carrier offers and meter locally. Keep the same player throughout.

| Test | What should happen |
| --- | --- |
| Start offline and attach through the relay | The laptop authenticates the workshop and plays a cached block. The relay sees no admission secret. |
| Substitute a different attachment service | The laptop refuses to disclose the invitation credential. |
| Replay a captured metered frame | The relay neither forwards it twice nor increases the bill. |
| Restore Internet access and pull the radio link | The player resumes from verified blocks over an eligible independent path, or reports why it paused. |
| Restart the purchasing agent with five cents left | New purchases across all devices together cost at most five cents. |
| Withdraw the cooperative’s transit grant | Forwarding under that grant stops. The workshop’s class list and the grower’s permissions survive. |

### Questions for the prototype

- When is it worth letting the buyer assemble individual hops instead of buying reachability from a provider? Compare setup time, disclosure of topology, price and recovery time.
- Which state can be shared across many circuits? Measure forwarding entries, memory, setup traffic and the cost of enforcing one customer’s limit.
- What evidence is worth keeping for a disputed bill? Compare the value of the charge with the cost and privacy consequences of retaining traffic records.

The first milestone is a Thursday class that can start offline, change carriers halfway through the video and finish with a bill the treasurer can explain.
