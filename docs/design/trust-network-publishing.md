---
title: Publishing on the Trust Network
date: 2026-12-16
tags: [trust-network, knowledge-gardens, distributed-systems, transaction-costs, governance]
---

# Publishing on the Trust Network

**Reduce the minimum economically viable scale of human cooperation.** A person with something useful to share should be able to publish it, find an audience and get paid with roughly the effort it takes a reader to open a link.

The early web made it wonderfully easy to write a page. The harder part came when the author wanted to make a living. Someone had to keep the site running, absorb sudden traffic, bring readers back, collect small payments and earn the trust of strangers. Platforms bundled those jobs into a good deal for the author. They also acquired considerable power over the relationship between author and reader.

The Coasean question is which of those jobs become cheap enough for strangers to coordinate independently if everyone already has the right tools. Keep consumption easy. Put the next round of design effort into creation, distribution, discovery and getting paid.

## Design principles

- **Give every reader the means to publish.** The same runtime that opens a book can publish an annotated reading list, accept patronage and serve copies under the reader’s resource policy.
- **Separate authorship from delivery.** The publisher signs a statement about the work. Anyone with the right bytes can deliver it. Anyone can compose public references into a new work.
- **Run applications on the participant’s side.** A [signed Wasm application](../decisions/0087-application-builds.md) can ask its host to use a service for shared state, privileged information, durable availability or specialized capital. The service operator chooses how to fulfill the request.
- **Let people delegate narrowly.** A reader can trust a curator on economics, a peer to supply bytes and an agent to spend five dollars. Each relationship has its own scope and terms.
- **Measure the cost of exit.** Changing hosts, players, payment providers or curators should preserve as much of the participant’s work, audience and history as possible.

## How the pieces fit

The Trust Network already gives independently governed networks a way to cooperate through identities, claims, authorized services and circuits. Publishing adds a second way to ask for something.

**“What is the latest edition?”** requires an answer attributable to the publisher. **“Give me the bytes of this edition”** can be answered by any reachable holder. A reader can verify a previously signed answer offline, though freshness requires more information.

| Component | Responsibility |
|---|---|
| Identity and claims | Associate publishers with signing authority, support key rotation and recovery, and express relationships such as membership. |
| Blob and manifest | Identify immutable bytes by hash. A manifest orders chunks or references other objects, including application dependencies. |
| Publication | Bind a publisher, resource name and version to a manifest in a signed record. A previous-version reference lets readers follow revisions. |
| Identity Data Service (IDS) | Maintain the publisher’s catalog, announce updates, retain a complete copy and introduce peers. These publishing functions extend the IDS’s existing role of serving identity data and claims. |
| Swarm and caches | Exchange verified chunks through BitTorrent-style transfers. A distributed hash table (DHT) offers another way to find peers. |
| Application Host | Verify signed bundles, run admitted applications in a sandbox and mediate access to display, storage, identities, services and spending authority. |
| Services and circuits | Carry authorized requests, responses and subscriptions, including membership checks, key delivery and settlement. |
| Contracts and budgets | Describe terms of exchange and limit what an agent may commit on a participant’s behalf. |

The IDS is a service role. A person can run it at home or hire a provider. Readers subscribe to the publisher’s identity and resource name so a host change can be handled through resolution. A pinned manifest keeps a particular edition. Following the name allows updates under the reader’s policy.

Networks decide what to advertise, who may join a swarm and where to peer. Content addressing need not imply global discoverability. A private group can use its own directory and authorized circuits. Even encrypted content can reveal interests through public peer discovery.

## Publish to a class

Mira can choose an identifier for a work before picking a channel. In [a private channel](../protocols/channels.md) her post carries that identifier and revision inside a signed event. Her provider accepts it under the current workshop rules. Jo’s reply pins the event, so a later correction cannot silently change what he answered. A reader combines the signed streams of the authors they follow. The class needs a new decision to change who can participate. It needs no workshop signature on each post.

A [separate screening release](../protocols/channels.md#retain-one-screening) lets the workshop pay for or arrange its own storage. Mira identifies exactly one edition and a deadline. The supplier attests to a complete inventory. The workshop controls the key item and playback grants. This separates the fate of the film from that of the photograph Mira withdraws on Monday.

## One video, from the first viewer to the last

A grower publishes a video about managing water on a hillside. She makes the video public, accepts patronage and offers a paid field notebook.

1. **Publish.** Her runtime chunks the video, builds a manifest, signs the publication and seeds it through her IDS. Subscribers receive a small update. A curator can list the video without hosting it.
2. **First viewer.** The player finds no local copy. The IDS has no peers to recommend, so it supplies the video itself. One interested person is enough.
3. **Sudden interest.** A gardening directory recommends the video. The IDS introduces viewers who exchange chunks as they watch. For public releases, announcing to the DHT early gives clients a fallback if the tracker gets busy. The seed can prioritize scarce chunks.
4. **Local demand.** A neighborhood operator retains the video when avoided upstream traffic or delivery fees justify the disk space. A household can contribute freely on Wi-Fi and contribute nothing on metered data.
5. **Payment.** A viewer’s agent allocates a share of monthly patronage to the grower and another share to the curator. Buying the notebook produces a membership claim that an authorized service can check before releasing a decryption key. Caches can distribute the ciphertext.
6. **Seven quiet years.** The peers have gone home and the caches have evicted the video. The next viewer can still retrieve it if the IDS remains reachable, retains every chunk and has capacity to serve it.

The publisher can start by paying for one persistent copy and seed capacity. Additional viewers can bring additional supply. The decisive variable is how much useful upload they contribute while others need it. A crowd of phones that all stop sharing at the closing credits can still leave the publisher with a substantial bill. Guaranteed durability may justify independent replicas.

The same machinery distributes an essay, software library, application or private archive. Sharing a file amounts to passing a reference and, where necessary, access authority. A viewing order that puts a movie between seasons five and six is itself a publication. Its author needs no control over the episodes.

## Who pays and who decides

An ISP could collect one monthly payment while the customer retains control over allocation. An illustrative $80 bill might cover $45 of connectivity and transit, $5 of distributed infrastructure, $20 of creator support, $7 of applications and $3 of identity and discovery services. The customer should be able to replace the allocator or switch ISPs without rebuilding subscriptions.

| Recipient | What makes the expenditure worthwhile |
|---|---|
| Publisher | Readers value the work, want more of it or pay for access to particular releases. |
| Curator | Subscribers save time and discover useful work they would have missed. |
| Peer or cache operator | A buyer values faster delivery, lower transit costs or availability in a particular place. |
| IDS or storage operator | Someone wants a durable copy even during years of zero demand. |
| Application developer | A tool solves a problem, sometimes in seconds. |

Support can take the form of subscriptions, membership tiers, purchases, tips or automatic patronage. With 10,000 readers allocating fifty cents each month, a writer grosses $60,000 a year. The opportunity lies in making that fifty-cent decision cheap enough to happen. Agents can aggregate small obligations and settle periodically under agreed credit limits.

**Keep each person’s discretionary budget under their own control.** A common pool paid out by global view count gives fabricated views a claim on other people’s money. With individual budgets, a new account has only the purchasing power someone gives it. Manipulating real users remains profitable, especially if time spent determines payment. A utility that saves five hours in thirty seconds deserves a better measure.

Infrastructure payments need a different rule. Paying for every reported upload invites two machines to spend the afternoon sending each other the same file. Start with a buyer who values a particular delivery or availability commitment, a price ceiling and a way to dispute the charge. Free exchange and an ISP’s own cost savings may cover much of the traffic.

## Discovery through knowledge gardens

A Yahoo-style directory can be a signed manifest of resources and other directories. Anyone can maintain a branch, subscribe to another person’s work, pin an edition, annotate an entry or replace a subtree. A garden can publish selected judgments while keeping reading history private.

Suppose Alex delegates a branch on Chiriquí to Carlos. Carlos recommends María’s local agriculture directory, which lists the grower’s video. A reader can see the path, decide whether local agriculture falls within the original delegation and subscribe to María directly. A recommendation of one video carries less authority than permission to maintain an entire branch.

A local search application can index these references before downloading the works. Several paths leading to the same article may indicate broad agreement. If all paths trace back to one review, the reader should be able to see that too. A gardener agent can flag stale links, suggest additions and send proposed corrections upstream.

How far useful recommendations travel is an empirical question. Dense communities produce many repeated paths. A few people who participate in several communities may introduce more new work than another hop within one circle. Readers could reserve some attention for unfamiliar sources, opposing views or open search. An unknown grower still needs a route to her first curator.

## What to test

| Experiment | What to measure |
|---|---|
| Publish from a fresh account, then receive a small payment | Time, fees, outside accounts and manual decisions required |
| Send a burst of viewers to a modest IDS, then let every peer disappear | Publisher traffic, time to playback, missing chunks and eventual retrieval |
| Compare trusted directories, friend-of-friend search, global popularity and a hybrid | Useful discoveries by hop, time to first audience, source diversity and revenue concentration |
| Compare individual patronage with a shared engagement pool | Cost of diverting a dollar, rewards for time-saving work and user effort |
| Replace the IDS, player, curator and payment agent one at a time | Lost subscriptions, broken references, stranded balances and work required to leave |

The strongest test comes after the grower has succeeded. Can she change providers on Friday, publish on Saturday and reach the people who already chose to hear from her? Can a new viewer still find her first video years later? If both are easy, a one-person operation has gained two of the most valuable services a large platform sells.
