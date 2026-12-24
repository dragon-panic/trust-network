---
title: Communities, markets and services
date: 2026-12-19
tags: [trust-network, federation, governance, markets, infrastructure, transaction-costs]
---

# Communities, markets and services

*Companion to [The Trust Internet](trust-network-design.md), [Publishing on the Trust Network](trust-network-publishing.md) and [A network of your own](trust-network-relationships.md).*

The grower’s four-minute video about managing water on a hillside has become popular in Oaxaca. Every Thursday evening a class at a neighborhood workshop watches it. Every Thursday evening the workshop pays to bring the same hillside across the mountains.

Someone has a spare drive in the back room. Who can put a copy there? Who will keep it available? What would make it worth their while? And how much authority over the class should owning that drive buy them?

## Three questions hiding inside “network”

| Concept | Question | Example |
| --- | --- | --- |
| Community | Who cooperates, under whose authority and on what terms? | The workshop lets instructors select material and gives the treasurer a monthly spending limit. |
| Market | How do people discover what others want, what they can supply and what terms they will accept? | Two operators offer local storage. The workshop offers to pay for reliable evening delivery. |
| Service | What can someone actually ask a provider to do? | A cache accepts a request for a block of the video and returns the bytes. |

A **community** gives people a context in which to trust one another for particular purposes. A **market** lets them discover and revise the terms of exchange. A **service** exposes a capability through an interface. The same person can help govern the workshop, bid for its storage business and run the winning cache. It matters which hat she’s wearing when she votes on the renewal.

A listing board is a service. The bids, refusals, substitutions and eventual bargains among participants constitute the market. If the board closes on Friday and the operators take their offers to the workshop on Saturday, the market has moved down the street.

## What counts as an instance?

“Neighborhood connectivity cooperative” describes a kind of community. The cooperative that owns the rooftop radios on three blocks in Oaxaca is an instance. It has actual members, equipment, obligations and a way to decide who can commit it to a deal. A second neighborhood can adopt the same charter, install the same software and elect an entirely different bunch of people.

In the vocabulary of *The Trust Internet*, each independently governed arrangement of this kind is a **Trust Network**. Calling it a community instance draws attention to where decisions get made. One machine can host both cooperatives. One cooperative can spread its services across a hundred machines. Count the independent authorities and agreements when drawing the map of communities. Count the machines when working out what happens if the power goes out.

Communities also form around interests. A hillside growers’ association can span six countries. A grower can belong to the association, teach at the workshop and buy connectivity from the cooperative. Her personal Identity Data Service (IDS) keeps track of those relationships. The association can attest to her standing as a grower. The workshop decides whether that qualifies her to teach. Neither gets to sign a maintenance contract on behalf of the cooperative.

## How the first few links form

Suppose the workshop wants the association’s weekly selection of field videos. The association wants to reach more students. The cooperative wants enough dependable evening business to justify another local cache.

1. **The workshop and the association agree on publication.** The association authorizes the workshop to subscribe to its curated feed. The workshop accepts selections signed by the association’s appointed editor for its agriculture channel. Its instructors still decide what goes into Thursday’s class.
2. **The workshop and the cooperative agree on delivery.** The workshop authorizes its purchasing agent to order local copies within a budget. The cooperative recognizes that delegation for cache orders and agrees to keep selected material available through Thursday evening. The agreement specifies what counts as delivery and when a missed booking earns a credit.
3. **The cooperative finds capacity.** An operator in the back room offers space on the spare drive. A second operator offers a copy across the street on battery power. The cooperative can buy either or both. It can also run its own equipment.
4. **A student presses play.** The player obtains the publisher’s signed description of the video, opens authorized circuits to available sources and checks the blocks it receives against the published hashes. The back room can supply half the video and a peer across the street the rest. For the grower’s paid notebook, the same operators can serve encrypted blocks while a separate service checks the reader’s entitlement before releasing a key.

The workshop participates in two federated relationships. The growers and the radio operators may never have heard of each other. The workshop can arrange delivery of a public video without introducing them, handing over its class roster or giving the editor a vote on where to put the next antenna.

**Federation is selective.** Each instance decides which claims it will honor, which services it will expose, what obligations it will accept and how either side can end the arrangement. A recurring relationship lets the parties settle those questions once for a whole class of transactions.

## How an internet emerges

Now the neighboring cooperative wants access to the battery-backed cache. It can negotiate directly with the operator. Or the first cooperative can sell it spare capacity if its contract permits resale. In the second case the first cooperative takes responsibility for a promise to its neighbor and bears the cost if its supplier lets it down.

That extra promise is what makes the second hop possible. A route across both rooftops only tells us where traffic could go. Each party still needs authority to carry the traffic or fulfill the order. If the original deal covers only workshop use, the neighbor needs another arrangement.

Repeat this across thousands of independently useful communities. Some links carry traffic. Others carry introductions, publication subscriptions, purchasing authority or settlement obligations. Their reach differs. A video may travel around the world while the discussion stays inside a classroom and the storage market extends three blocks.

**The Trust Internet is the resulting federation of community instances.** The Trust Protocol gives them common ways to express and act on agreements. Nobody has to join an additional worldwide community for those agreements to work. Two groups running compatible software in isolation have the means to federate. The internet between them begins when they use it.

## What the price of a spare drive tells us

A workshop can fill a drive with requests for free storage. An operator deciding whether to buy another drive needs to know how much demand will survive a bill.

Suppose ten workshops each offer $8 a month for evening availability. An operator needs $60 a month to cover equipment, power, labor and the return she requires. At ten firm commitments she has $20 of room. At seven she’s $4 short. A service that collects conditional orders can let everyone commit only if eight workshops sign up. That eighth signature can get a drive installed.

The figures are illustrative. The useful information is local and specific. A thousand views scattered over six countries might tell her less than eight customers within reach of one radio. And if all eight need the same hour, she had better price the radio capacity too.

The same community can participate in markets for storage, connectivity, instruction and repair. The same storage market can serve schools, growers and gaming clubs. Their willingness to pay for evening delivery can finance equipment together without requiring them to agree on much else.

## Where to draw the boundary of the firm

A video platform can put publishing, audience relationships, recommendations, delivery and payments under one roof. It saves a great many people the trouble of negotiating five deals before breakfast. A distributed design that hands those negotiations back to the grower has given her a second job.

The economic wager is that reusable agreements, delegated purchasing, verifiable delivery where practical and shared dispute procedures can bring the cost of buying a service below the cost of organizing it internally. That boundary will move with the work. The workshop may gladly hire out storage and insist on choosing its own teachers.

A marketplace can even become a community in its own right. Once operators and buyers jointly decide who may list offers, what evidence settles a dispute and who can change those rules, they have created another locus of governance. They can hire someone else to run the listing board.

## Try it on a Thursday

The [workshop trial](../experiments/channels.md) separates the class roster, the instructor’s office, the students’ posts and the supplier’s copy of the film. Jo keeps his own identity and his reply when he takes over from Mira. The workshop signs the appointment. A visitor from a neighboring cooperative needs [a local seat](../applications/federation.md#sponsor-a-visit) even if the two operators already exchange evidence.

Replace the cache operator on Wednesday. Keep the class list, instructor permissions, subscriptions and paid notebook entitlements intact. Record what had to move, who had to approve it, what it cost and whether the video played on time.

Then let the workshop cancel the association’s feed. New recommendations should stop. Students who followed the grower independently should still hear from her. The operator should still get paid for last Thursday.

If changing the fellow with the spare drive means finding all the students again, we know who owns the school.
