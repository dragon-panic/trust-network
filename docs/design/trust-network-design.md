# The Trust Internet

This document describes the design and its open questions. For the Rust implementation, start with the [Linux build](../../GETTING_STARTED.md#build-on-linux), [file transfer](../../tools/trust-share/README.md#run-a-transfer) and [workspace boundaries](../architecture/workspace.md). The [service profile guide](../protocols/service-profiles.md) describes what callers and providers agree on. [Service composition](../architecture/service-composition.md) follows a file inspection from Mira’s order to the runner’s payment.

[Documentation map](../README.md) · [Architecture decisions](../decisions/) · [Experiment guide](../../experiments) · [Verified milestones](../../MILESTONES.md)

## Introduction

The Trust Internet is an environment for voluntary cooperation among independently governed participants. Its purpose is to make sophisticated distributed applications and institutional arrangements economically accessible to individuals and small groups.

The **Trust Protocol** defines the common semantics, interfaces and wire formats through which participants identify one another, exchange claims, establish authority and communicate. A **Trust Network** is an independently governed arrangement of cooperation: a domain of trust within which participants recognize particular authorities, claims and rules for interaction. It provides or procures the services needed to make those relationships operational. The **Trust Internet** emerges through the voluntary federation and interoperation of these networks and their participants.

The architecture separates identity from credentials, authority from connectivity, agreements from their fulfillment, and logical communication from physical transport. It standardizes the observable behavior of services rather than their internal implementation, governance or business models.

The objective is to minimize the total cost of justified trust and cooperation, including the cost of being wrong, while preserving autonomy, competition, continuity and meaningful exit.

That includes the freedom to replace the software through which I participate. A [Trust Network application](../decisions/0087-application-builds.md) is a signed WebAssembly bundle. It runs in a sandbox on my side of the relationship. Every request for a device, private resource or service goes through my chosen runtime. The [desktop](trust-network-desktop.md#choose-your-own-home) follows the same rules as an editor. A [common interface](../architecture/host-interface.md) lets an independent host run either one.

I install the [native participant programs](../../runtime/) separately. The host enforces my choices for each application. The signing agent recognizes the program that asks it to sign. A service operator chooses its own identities, implementation, connectivity and terms, subject to the profiles and networks it joins. An IDS on my laptop still answers under its own authority.

## 1. Institutional and economic architecture

### Design principles

- **As much mathematical trust as possible, but no more.** Use cryptography wherever it reduces the cost of justified trust. Use explicit institutional relationships where authority, continuity, recovery and dispute resolution cannot be established mathematically.
- **Intended global uniqueness without global discoverability or authority.** Identifiers can be generated independently. Recognition, registration, resolution and reachability remain governed activities.
- **Local invariants, voluntary federation.** Do not impose a global invariant to solve a local coordination problem. Networks may establish stronger requirements for identity, evidence and recognition, and condition federation on compatible assurances, without imposing those requirements on the wider Trust Internet.
- **Zero implicit trust.** Connectivity confers no general authority. Permissions are explicit, scoped and revocable.
- **Private networking by default.** Global connectivity is an optional service, not a property of every identity or endpoint.
- **Portability and exit.** Identities, credentials, claims and relationships should survive changes in providers wherever the applicable authority and continuity policies permit.
- **Internalize resource costs.** No participant is inherently entitled to another's bandwidth, storage, computation or attention. Gratuitous access and subsidies are voluntary arrangements.

### Networks as arrangements of cooperation

Networks are defined by the relationships and rules that govern cooperation, not by the physical infrastructure carrying their messages. A network establishes a domain within which particular identity authorities, evidence, permissions and terms of participation are recognized. Shared participation does not imply blanket trust between participants or unrestricted access to their services.

Networks may arise from applications, communities, institutions or infrastructure providers. Social platforms such as Facebook and messaging applications such as Signal already organize participants around identity, services and rules of interaction. Tailscale organizes cooperation around authorized connectivity. A village cooperative, professional association or regional connectivity provider could likewise establish a Trust Network around its own purposes. These are examples of organizing arrangements, not claims that existing systems implement the Trust Protocol.

Networks can overlap, share participants, consume one another's services and federate selectively. Their trust boundaries need not correspond to physical topology, organizational boundaries or a universal hierarchy. A community network might procure connectivity from an infrastructure network, recognize credentials from a professional network and consume messaging from an application network, retaining its own governance throughout.

### Identity, authority and continuity

An identity is a GUID with associated claims. The identifier is not itself a cryptographic credential. Cryptographic keys can be replaced without necessarily changing the identity or the relationships associated with it.

Authority operates through two institutional services:

| Authority | Responsibility |
| --- | --- |
| Identity Resolution Service (IRS) | Recognizes the signing key, administers rotation and recovery, and assigns each collection to a storage provider. |
| Identity Data Service (IDS) | Hosts signed records and retains evidence of the key and assignment it checked when it accepted a publication. |

The network publishes its registration, recovery, reassignment and dispute-resolution rules out of band. The [reference directory](../services/directory.md) asks both the previous and replacement keys to sign a routine change. For a lost key it accepts approval from the recovery signer agreed at enrollment, together with proof of control of the new key. A change affects every collection in that network. It leaves the assignments alone.

The operator can [suspend a local identity](../applications/tn-node.md#suspend-a-local-identity). Jo can lose access on Monday while Friday’s signature remains verifiable. Services recheck the local status at [admission](../services/directory.md#freshness-and-history). Reinstatement leaves each provider to apply the grants that still hold. Permanent expulsion reserves that subject’s GUID.

When Mira [moves one collection](../services/identity.md#move-a-collection-and-reopen-it), the old host freezes it, the replacement verifies the signed history and the network checks both attestations before changing the assignment. Her signing credential stays the same. A backup without a final cutoff leaves writes suspended because a later edit or removal could be missing. A storage outage can leave records inaccessible while key lookup and rotation continue. A directory outage stops fresh authentication. Each verifier relies on the selected network's recognition decision. A storage provider can supply historical evidence of acceptance but cannot decide which key the network recognizes today.

After [losing every participant installation](../applications/recovery.md), Mira can contact a recovery provider directly through a pinned bootstrap endpoint. It releases encrypted bytes to the approved recipient. Restoring signing ability, establishing an authoritative final cutoff and obtaining recognition from a peer remain three independent decisions. A surviving peer can still recognize Mira even if she must start a fresh personal network.

For [private collections](../services/directory.md#route-two-private-calendars), even the association with a host can be sensitive. The reference client chooses a destination locally and requests one assignment over an encrypted circuit. The [combined view](../services/identity.md#choose-a-destination-and-combine-results) retains separate cursors and reports unavailable sources. A grant to discover the provider confers no access to the records.

A participant can start with a [personal operator](../applications/tn-node.md) and keep signed records at the local IDS. The directory decides placement. A participant decides which software keys to entrust to another installation. The [private collection format](../protocols/private-collections.md) lets a host verify evidence without seeing the encrypted fields. An independent reader needs both service permission and the selected decryption key. [Password vaults](../applications/passwords.md) require separate local authorization even when a program can already sign records. A provider move preserves addresses and history. A rollover changes the collection address and verifies the replacement at an explicit cutoff.

Networks and IDS providers can compete on reputation, collateral, insurance, independent audits, transparency logs, replication, recovery procedures and other assurances. A logically authoritative system of record may be operated by multiple parties or implemented across many machines. Authenticated third-party claims remain attributable to their original issuers; neither hosting nor authenticating an assertion makes its substantive content true.

Identity is fundamentally relational. The continuity of an actor, organization, network or service exists through the recognition of other participants, not through an invariant mathematical property. Cryptography provides evidence upon which recognition can be based, but it does not determine which evidence participants must recognize or which relationships and obligations should survive a change of credentials.

An IDS or network directory may employ cryptographic inception records, Bitcoin-anchored commitments, KERI-style key event histories, independent witnesses or other mechanisms to provide stronger assurances of identity continuity. These are competing means of producing trust, not requirements of the protocol. Participants ultimately rely on the network to honor its published recognition and reassignment policies. Cryptographic evidence can make violations independently detectable without necessarily making them impossible.

### Identity scope, federation and conflict

GUIDs are intended to be globally unique, but their authority and discoverability are network-scoped. An actor or service may maintain several identities, or seek recognition of the same GUID in multiple networks. Resolve each GUID under the complete pin of its network authority. Independent local registrations can use different keys even for the same GUID.

If two operators claim the same network GUID, each community [chooses one current peer authority](../decisions/0100-peer-authority.md) for that GUID. The choice applies across both directions of federation and all sponsorships. Another community can choose differently. A participant who receives a conflicting invitation can keep working with the installed authority. Replacing that attachment leaves the community’s decision unchanged. A GUID-qualified link still requires the selected network context.

[Scoped federation](../applications/federation.md) lets one operator disclose a single credential or placement to another pinned authority. Only locally issued records qualify. The recipient can review that revision through its deadline. Its own IRS alone supplies the credentials and assignments used by services. A [sponsored visit](../applications/federation.md#sponsor-a-visit) gives Lee a local registration and a time-limited group seat under explicit workshop authority. Reading requires no call to his sponsor. Voluntary identity links convey no rights.

A participant can [choose a separate persona](../applications/tn.md#choose-a-persona) for each native client. A persona names an independent identity locally. The agent selects a program’s remembered identity under the full network pin before disclosing any subject to that network. The [signing agent](../applications/signing-agent.md) keeps the mapping private and grants a native client access to the chosen credential under local policy. A network sees ordinary subjects and makes its own admission, recovery and authority decisions. Sharing an identity or a public relationship can make the parties recognizable. No parent identity or proof of common control is part of the network contract.

A contradictory foreign claim cannot veto a local registration or placement. A GUID can be deliberately reproduced elsewhere. Two networks may recognize incompatible claims to the same GUID, and absent a mutually recognized rule, no mathematical property of the GUID establishes which network's recognition is legitimate. Signed records and historical evidence can inform the dispute; institutional conflict-resolution mechanisms and relying parties' trust policies determine its outcome.

Identity conflicts need not be prevented or resolved universally. They become economically relevant when previously independent relationships intersect, creating incompatible claims that affect cooperation. Resolution occurs among affected participants and the institutions whose authority they recognize. The costs of investigation and reconciliation can be incurred where the value of the affected relationships justifies them.

This is the principal trade-off of non-self-certifying identifiers: institutional continuity and recoverability are purchased at the cost of reliance on registration authorities. Portability is a matter of explicit policy, agreements and recognition rather than an unconditional cryptographic guarantee.

Federation is a negotiated relationship through which networks can recognize selected directory records, facilitate circuits and procure connectivity from one another. It does not imply transitive trust, unrestricted reachability or delegation of internal governance. Networks can aggregate transit arrangements without requiring every upstream provider to register or recognize every downstream identity.

A network is free to impose stronger identity assurances and to peer exclusively with networks that satisfy them. For example, a network could build its IRS registration and recognition policies around Worldcoin-style biometric proof of personhood, requiring compatible attestations from its federation partners. Another network could rely on personal recognition, reputation or other evidence and permit multiple identities per person. Neither model is privileged by the protocol. Communities can adopt common identity invariants where they serve their purposes without making them universal conditions of cooperation. The freedom to adopt a stringent identity regime is as important as the freedom not to participate in one.

### Claims and agreements

A claim is an authenticated assertion made by an identity. Claims can describe credentials, permissions, facts, offers, obligations, capabilities or relationships. Their interpretation depends on the applicable schema, issuer authority and trust policy.

An agreement is a collection of mutually recognized claims, not a separate fundamental protocol object. An offer and a corresponding acceptance can constitute an agreement. Acceptance should reference the specific terms accepted; subsequent amendments are expressed through additional claims. An identity may publish a composite claim summarizing an agreement or referencing its constituent claims without replacing their original provenance.

Delegation is a claim granting specified authority to another identity. Membership, ownership, reputation and governance can likewise be expressed through claims and agreements. Groups are arrangements for the collective exercise of authority, composed from identities, rules, delegations and services rather than requiring a separate protocol-level identity type.

### Authorization

The [authorization protocol](../protocols/authorization.md) gives issuers a common way to express intent. A signed GRANT names a pinned network authority, subject, service, profile version, scope, permissions and deadline. A role groups permissions in a signed definition pinned by the grant. A signed REVOKE identifies one exact grant. Withdrawing Jo's editor role can leave his independent right to read a collection intact.

A workshop can grant a role to [the direct members of Editors](../protocols/authorization.md#check-a-group-before-delivering-an-edition). Jo still calls under his own identity. The group's assigned IDS checks the signed roster. Removing Jo stops his next dependent submission and subscription poll. A service that can already honor a personal grant has no reason to tell the roster provider that Jo asked to read.

In a [private channel](../protocols/channels.md), the workshop signs the rules and each author signs a separate stream. Jo can answer Mira while their providers hold different histories. His reply names the exact post. When Mira withdraws the attached picture, her provider refuses new requests for its bytes. Lee can still verify who withdrew the picture and read Jo’s answer. A signed withdrawal cannot reach the copy Jo saved on Friday.

The workshop can separately accept responsibility for [keeping a film](../decisions/0099-workshop-screenings.md). It needs the author’s permission, complete storage and a way to supply the screening material under its own authority when the author is offline. A reader can distinguish a missing supplier from an author’s withdrawal.

Every [service profile](../protocols/service-profiles.md) declares its permission vocabulary. It identifies commands, queries, subscriptions, the resources they concern and the public events subscribers may receive. The receiving service decides whose authority it recognizes, which evidence it requires, when a withdrawal takes effect and whether its own rules permit the action. The network separately decides whether the actor can reach that service.

The issuer [sends each withdrawal](../protocols/authorization.md#deliver-a-withdrawal) to every service that can act on the grant. Each service enforces it locally from the point of acceptance and signs a receipt. Filing the claim in an IDS preserves evidence. Only a withdrawal addressed to that IDS as the relying service changes its own access decisions.

### The economics of infrastructure and cooperation

Networks choose their own admission, resolution, connectivity and resource policies. They may provide infrastructure directly, purchase it from other providers, or share it through cooperative arrangements. The boundaries of a network, like those of a firm, can evolve in response to the relative costs of internal coordination and external procurement. A network may outsource its infrastructure without surrendering its governing authority, subject to its agreements with providers.

Discovery records are non-rivalrous information, but publishing, verifying, replicating, resolving and maintaining them consumes scarce resources. Publication fees, subscriptions, reciprocal contributions, commercial replication, sponsorship and cooperative stewardship are all possible models. No native token, universal ledger or global directory is required.

Subsidized access can be useful, but dependence on a dominant provider can produce market power. Competitive infrastructure, explicit reassignment policies, concurrent providers where authorized, portable claims and meaningful exit reduce that leverage. The aim is to make maintaining useful infrastructure profitable without granting infrastructure providers automatic control over all relationships that depend on them.

Payment, settlement, clearing, resource accounting, insurance, reputation, escrow, governance and arbitration are ordinary application services. They may adopt interoperable claim schemas, but none is required to participate in the communication protocol. Resource consumption takes place under agreements, whether commercial, reciprocal, membership-based or gratuitous.

Mises supplies subjective value and economic calculation; Hayek supplies distributed knowledge and discovery; Coase supplies transaction costs and organizational boundaries; Ostrom supplies polycentric governance of shared resources. Bitcoin illustrates incentive-aligned shared infrastructure and the separation of narrowly scoped mathematical verification from wider economic trust. Together these suggest an architecture that reduces the cost of coordination without prescribing a single institutional arrangement.

## 2. Protocol architecture

### Minimal ontology

The protocol has four fundamental objects:

| Object | Responsibility |
| --- | --- |
| Identity | A persistent GUID to which claims, credentials and relationships can be attached. |
| Claim | An authenticated assertion attributable to an identity. |
| Circuit | An authorized communication context between an actor (or its delegate) and a service. |
| Message | An authenticated and encrypted unit of information communicated through a circuit. |

Three architectural roles compose these objects:

| Role | Responsibility |
| --- | --- |
| Actor | Makes decisions and initiates interactions under an identity. |
| Service | Offers and fulfills interactions through a defined interface under an identity. |
| Network | An independently governed domain of trust and cooperation that provides or arranges identity resolution and circuit establishment. |

These are compositional roles rather than subtypes of identity. A service can act as an actor when consuming another service. A network has an identity and descriptor and can expose its own services. An application provider, community, institution or infrastructure provider can assume the network role by establishing its own domain of recognition and governance and providing or procuring the requisite service profiles. A service can also participate in an existing network. A node is a resource-bearing execution, storage or communication environment that may host many actors, identities or services. A device or disposable workload need not possess its own persistent identity if it operates under delegated authority.

Nodes, addresses, ports, routes, packets and physical topology belong to the realization of connectivity. They may be standardized where useful without becoming mandatory objects in the logical communication protocol.

### Infrastructure service profiles

To make its trust domain operational, a network supplies or arranges access to three logical infrastructure service profiles:

| Profile | Responsibility |
| --- | --- |
| IRS — Identity Resolution Service | Resolve signing credentials and individual collection assignments, with independent revisions. |
| IDS — Identity Data Service | Host signed identity records, verify publications against fresh directory evidence and retain acceptance history. |
| NCS — Network Circuit Service | Facilitate the authorization, establishment, coordination and management of circuits. |

In the [personal network](../applications/tn-node.md) one operator supplies all three. Mira can start the directory, circuit authority and storage while her signing agent stays locked. Registration requires her signature and a separate operator decision. An offline home can authenticate new writes because its own directory can answer both the key and placement questions.

These are interfaces, not required server processes. A single executable may implement all three; a network may instead procure them from independent providers. The IDS can be external to the network operator. Multiple access points or replicas may expose one logically authoritative IDS for a collection.

A credential lookup reveals the subject's recognized key, credential revision and current signed public service registrations. An authorized collection lookup also includes the selected provider and assignment revision from the same snapshot. Resolution of a known identity is distinct from searching for services by their attributes, which can be offered by competitive discovery services. Actor, service and network descriptors are claims available through their respective IDS providers. Federation can supply evidence for a local enrollment decision.

Applications choose any additional services they need. For example, a file-sharing client can use the [Archive service](../services/archive.md) to retrieve encrypted blocks from different hosts. Its profile defines how a buyer accepts a quote and retries a dispatch. That rule applies only to participants who adopt the profile.

### Attachment and bootstrap

An identity can be created locally. A network operator provisions its infrastructure profiles and makes its attachment mechanism and institutional terms available to prospective participants.

**Attachment** is the implementation-specific process that supplies sufficient initial communication and trust information to access a network's bootstrap services. This may involve an invitation, prior relationship, local configuration, physical link or existing Internet connection. The network's initial trust anchor and applicable policies must be established independently of the resolution machinery they bootstrap.

After attachment, a participant can resolve identities, obtain credentials and claims, register identities or services where authorized, and establish further circuits. Membership is a possible set of permissions established through claims; it is not a prerequisite for every interaction. A network may explicitly provide bounded public or anonymous bootstrap capabilities.

A participant can [remember services and programs](../applications/tn.md#remember-services-and-programs) independently for each subject and network. Remembering a credential narrows a choice. The client checks the signed profile and route when using it, and a storage choice must agree with the directory's assignment. Portable preferences convey no execution or signing permission.

The architecture is recursive after attachment. Infrastructure services are ordinary services consumed through circuits, not a privileged class of interaction requiring a separate application protocol.

### Circuits and messages

A circuit is an authorized interaction context between an actor and a service. Its endpoint roles are asymmetric, but its message flow need not be directional: an actor can initiate commands, queries and subscriptions, and the service can return their results, responses and events. The ability to return messages does not itself authorize the service to invoke unrelated operations on the actor. A service wishing to consume a capability offered by the actor can establish a circuit with their roles reversed.

The minimum logical inputs to circuit establishment are the actor identity and service identity. Network context, claims, credentials, delegation, authorization and delivery terms are supplied by existing context or obtained as required. A conceptual interface is:

```text
EstablishCircuit(actorIdentity, serviceIdentity) -> circuit
SendMessage(circuit, message) -> receipt/status
CloseCircuit(circuit)
```

Messages implement common interaction patterns:

| Pattern | Meaning |
| --- | --- |
| Command | Request an action and receive its outcome as applicable. |
| Query | Request information and receive a response. |
| Subscription | Establish an interest in information and receive subsequent events. |

Message authentication establishes provenance within the applicable security context. A delivery receipt is not necessarily evidence of application processing or fulfillment. Correlation, ordering, delivery guarantees, capacity, expiry and other terms depend on the applicable protocol profile and agreements.

Connectivity authorization is distinct from application authorization. A storage subscription may authorize the establishment of circuits without granting unlimited operations or use of resources. A single agreement may authorize many circuits, and fulfilling one circuit may require multiple providers operating under separate agreements.

### Circuit state and fulfillment

Circuit authorization, active circuit state and realization are distinct:

- **Authorization:** claims and agreements permitting the communication relationship.
- **Active state:** the interaction and cryptographic session context maintained by the participants during communication.
- **Realization:** the underlying routes, transports and resources used to deliver messages.

A dormant relationship may retain its authorizing claims without requiring an active session. Participants can reestablish communication with fresh cryptographic state when necessary. The exact continuity and identification semantics for reestablished circuits remain a protocol design question.

A network can facilitate discovery, introductions, authorization, negotiation, routing and delivery without performing every function or carrying messages itself. Circuits may be fulfilled directly, over TCP/IP or Tailscale, through relays, aggregated transit arrangements, or asynchronous store-and-forward systems. A change of transport or route need not change the actor-service relationship. Global routability and universal addresses are unnecessary.

### Cryptography and security

The selected IRS supplies the current credential. The IDS checks the recognized signer before accepting a publication. Messages are cryptographically authenticated and encrypted for their authorized participants. Participants may establish shared session keys for efficient subsequent communication using authenticated encryption. Delegated participants act under explicitly granted authority.

Circuit message authentication and portable claim authentication serve different purposes. Session authentication can establish that a message originated with an authorized session participant and has not been altered; portable claims require authentication that remains verifiable independently of the session through which they were received.

Cryptographic agility is essential. Identity GUIDs and their relationships should not have to change when algorithms or credentials are replaced. Hash-based signatures, symmetric authenticated encryption and previously established trust relationships can support environments where conventional asymmetric key exchange is unavailable. Trusted intermediaries may help establish symmetric keys under explicit trust arrangements; some initial secure relationship remains necessary.

The protocol does not inherently guarantee metadata confidentiality, anonymity or application-specific security properties. These must be provided by the relevant profiles, services or application compositions.

### Protocol boundary and remaining specification work

A minimal interoperable implementation needs common semantics and representations for GUIDs, authenticated claims and their references, credentials and delegation, circuits, messages and their interaction patterns, cryptographic negotiation, and the IRS, IDS and NCS service profiles. Attachment must supply an initial trust and communication context, but need not use a universal attachment mechanism.

The protocol does not require a global ledger, global directory, universal addressing system, monetary system, governance model, particular transport, database, replication algorithm or fixed cryptographic algorithm.

The [reference contracts](../protocols/authorization.md) specify signed references, lookup freshness, acceptance history and handoff evidence. The [directory guide](../services/directory.md) describes how this network handles enrollment, conflicts and recovery. Independent networks still have to agree on which evidence they accept from each other and how to resolve a disputed history.

## 3. Distributed applications and architectural fitness tests

### Applications as compositions

The purpose of the protocol is to make useful infrastructure available as independently provided, replaceable capabilities. Applications should be able to compose identity, authorization, discovery, connectivity, storage, replication, resource accounting and economic services without recreating them for every project.

Consider a ledger sold to a grower. The author could distribute a signed application and publish the record format. The grower could choose an Identity Data Service (IDS) to hold the books and hire a different provider to keep a recoverable copy. The author would still have to get the accounting right. Running a permanent account service for every customer would become a separate business choice. The test comes when the author closes shop. Can the grower still obtain the application, read the records, verify their meaning and hand them to another bookkeeper?

A group can start by offering a service within an existing network. As its relationships grow, it may publish its own recognition policies, admit other providers and federate with neighboring networks. The group can assume the network role while users keep running the same application.

For example, a developer might build a marketplace service within a village's network. If neighboring communities begin using the marketplace, the developer and its participants could establish a marketplace network with its own governance, while procuring infrastructure from existing providers and federating with the village networks. Conversely, an application network could outsource infrastructure or operate its application services within another network where the terms permit, without necessarily losing its established relationships.

This creates an incremental path to adoption: the Trust Internet need not exist at global scale before useful applications can be built. Applications and communities can themselves give rise to networks, and the wider Trust Internet can emerge from their interoperation.

Three existing systems illustrate different demands on the protocol.

| System | Reusable capabilities | Application-specific work |
| --- | --- | --- |
| Signal | Identity, device delegation, key distribution, asynchronous circuits, message queues | Conversation semantics, device synchronization, end-to-end encryption protocols and messaging-specific privacy guarantees |
| Tailscale | Identity, membership, authorization, circuit establishment, direct and relayed connectivity | Private-network governance, access policies and connectivity experience |
| BitTorrent | Peer and content discovery, parallel circuits, storage, integrity verification and resource accounting | Swarm coordination, piece selection, replication strategy and exchange incentives |

Signal tests whether a logical actor-service relationship can persist across several devices and cryptographic sessions, including asynchronous delivery. Tailscale tests whether authorized communication can be established independently of globally accessible endpoints. BitTorrent tests decentralized discovery, many-to-many resource sharing and coordination without requiring a common application operator.

The architecture should enable comparable applications, not require existing applications to adopt its terminology or reproduce their implementations exactly. Application-specific privacy and security guarantees must survive composition rather than be assumed from generic protocol properties.

### A minimal executable experiment

Start with a small network implementing IRS, IDS and NCS in one process, a client actor and a calculator service. The actor attaches, registers or selects an identity, resolves the service, establishes an authenticated circuit and submits a query.

Then vary the composition: move the service to another machine, introduce an independent IDS provider, replace credentials, reestablish a dormant circuit, connect a second network, federate selected identities, and add payment, metering or insurance services. Test a provider migration and a conflicting directory record as well as successful communication. Finally, let the calculator application establish its own network, procuring existing infrastructure services and federating with the original network. Check whether its established service relationships and application interfaces can be retained under the participating networks' recognition and continuity policies.

Each additional capability should be introduced through existing interfaces and claims rather than requiring the original application to be redesigned. A small independently governed network must be useful before a global federation exists. The logical protocol can initially operate over today's Internet; native circuit-based infrastructure can evolve separately beneath it.

### Architectural fitness criteria

Reference applications are executable design criteria, not merely analogies. Identify the infrastructure each implementation must recreate and decide whether it belongs in the common protocol, an independently provided service or the application itself.

Evaluate the architecture against:

- **Development cost:** How much supporting infrastructure and application code must a developer build and maintain?
- **Operational cost:** How many components, administrative relationships and resources must the developer operate directly?
- **Composability and exit:** Can providers be replaced without rewriting applications or unnecessarily losing established relationships?
- **Device independence.** Can a participant [replace the underlying operating system](trust-network-os.md), run the same signed application on a compatible host and reach the same records with fresh local authority? What was tied to the old device?
- **Security and privacy:** Do authorization boundaries, trust assumptions and application-specific guarantees survive composition?
- **Scalability:** Can discovery, circuit establishment, session state, delivery and resource allocation be amortized or aggregated?
- **Institutional resilience:** Are authority, reassignment, recovery and conflicts explicit, and can participants choose different assurances or dispute-resolution arrangements?
- **Network emergence:** Can an application or community establish a distinct trust domain, procure or replace its infrastructure, and selectively federate without redesigning its application protocol or unnecessarily losing established relationships?

The architecture moves costs rather than eliminating them. Directory authority, identity recovery, circuit state, authorization, retained records and potential intermediary gatekeeping must be evaluated against the benefits of reuse, continuity and explicit agreements.

The economic objective is Coasian: reduce the transaction costs of assembling distributed services so that individuals and small groups need not internalize the production of every supporting capability. Connectivity, compute, storage, capital and trust services should be things participants can procure and compose rather than infrastructure they must own and operate.

Success is not measured by how much functionality the Trust Protocol contains, but by how little infrastructure an individual must recreate to build something useful.

**The Trust Internet should make sophisticated cooperation available at human scale.**

## Private values

[Private collections](../protocols/private-collections.md) separate the power to sign, permission to obtain ciphertext and access to an independent decryption key. Each assignment has one authoritative IDS. An offline edit stays pending until a conditional write succeeds. [Local preferences](../applications/private-collections.md) can travel as selected encrypted fields without exporting the application policy.
