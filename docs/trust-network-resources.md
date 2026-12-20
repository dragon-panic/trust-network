---
title: Resources and allocations in the Trust Network
date: 2026-12-19
status: proposal
tags: [trust-network, infrastructure, resources, resource-pools, allocations, oversubscription, observability]
---

# Resources and allocations in the Trust Network

*An architecture proposal to accompany [The Trust Internet](trust-internet-design.md), [Communities, markets and services](trust-network-communities.md) and [Connectivity in the Trust Network](trust-network-connectivity.md).*

On Thursday evening the teacher in Oaxaca presses play. The grower gets as far as pointing to the ditch he dug across the hillside. Then he stands there with his finger out.

The workshop bought a connection advertised at 100 Mbps. The cooperative says it’s delivering 20. The player says it’s getting 2. The video needs 12.

The advertisement, the relay and the player can all be telling the truth. Before the workshop buys a faster connection, someone ought to be able to find the other 18 Mbps.

## What can an operator grant?

A **resource** is a capacity under someone’s control. Diana can put a drive, a few hours of processor time or the use of a rooftop radio at the disposal of the neighborhood cooperative. She can keep the rest of her machine to herself.

A **pool** is a resource managed as a common supply. It tells us which demands compete and which promises draw on the same capacity. A dozen links may share one radio. Two apparently independent routes may cross the same leased line. Count that line once when deciding what the operator can promise.

An **allocation** is a scoped grant of authority to consume or control a resource under specified conditions. Diana might grant the cooperative 100 GB of storage, allow it to divide that space among members and reserve the right to reclaim it with 30 days’ notice. The cooperative can give the workshop 20 GB without giving it permission to erase anybody else’s files.

Allocation is a first-class concept in the infrastructure runtime. The Trust Protocol keeps its four objects — identity, claim, circuit and message. An operator can express a grant in a claim. A purchasing agent can request it over a circuit. The storage service still has to count bytes and decide whether the next write fits. Copying the claim onto a second laptop doesn’t buy another 20 GB.

The same machinery works on one laptop. Its owner can give a photo editor 5 GB of scratch space under a standing local policy. A separate permission lets it read the selected photos. Neither decision requires a listing, a price or a remote service.

## From an offer to a working allocation

The cooperative buys connectivity from Diana and sells evening delivery to five workshops. A customer should be able to follow the purchase from the terms on offer to the service delivered.

| Record | What the workshop can learn |
| --- | --- |
| Resource description | Which traffic draws on the cooperative’s shared downstream capacity, and where does the operator measure it? |
| Offer | What could we buy tonight, at what price and on what terms? |
| Agreement | Which version of those terms did we accept? Who owes a credit if delivery falls short? |
| Allocation | Which traffic may draw on our share, for how long and within what limits? |
| Observation | What did someone measure, where, when and by what method? |

One agreement can authorize many allocations. One allocation can serve thousands of circuits. A provider can change tomorrow’s offer without changing yesterday’s agreement. A relay can stop forwarding today and still owe the workshop compensation on Friday.

Here’s a possible grant for one evening. The names stand in for identifiers. The proposed connectivity profile defines the units, measurement rules and scheduling behavior.

```yaml
allocation:
  id: workshop-thursday
  grantor: neighborhood-cooperative
  beneficiary: hillside-workshop
  resource: rooftop-downstream
  profile: tn.connectivity.v1
  agreement: evening-plan-v3
  valid_from: "2026-12-24T18:00:00-06:00"
  valid_until: "2026-12-24T21:00:00-06:00"
  rights:
    consume: true
    subdivide: true
    transfer: false
  entitlement:
    committed_mbps: 10
    sustained_ceiling_mbps: 100
    excess_weight: 1
  accounting_scope: workshop-thursday
```

The cooperative binds authorized traffic to the allocation when it installs a route. The Network Circuit Service can arrange additional routes under the same grant. A local forwarding rule is enough to handle each frame. The operator needn’t consult a directory or negotiate a price whenever the grower moves his hand.

A provider can hold capacity briefly while the parties arrange the rest of a route. If the route fails, release the hold or let it expire. Once active, a grant can be renewed, amended, exhausted, released, revoked or allowed to expire under its terms. Keep enough history to settle outstanding obligations after the forwarding rules are gone.

## Five workshops on one line

Suppose the cooperative has 100 Mbps of usable downstream capacity at the rooftop relay. Each workshop buys the same plan. For this example the cooperative promises to send at least 10 megabits of eligible payload in each aligned one-second interval during which the workshop’s queue stays backlogged. We measure departures at the relay, excluding transport overhead. The promise covers that part of the trip. The player counts the video payload it receives.

For each pool, direction and period, compare commitments that can be called on at the same time.

| Quantity | Calculation | Result |
| --- | --- | ---: |
| Aggregate floor | 5 × 10 Mbps | 50 Mbps |
| Aggregate sustained ceilings | 5 × 100 Mbps | 500 Mbps |
| Reservation ratio | 50 Mbps ÷ 100 Mbps | 50% |
| Oversubscription ratio | 500 Mbps ÷ 100 Mbps | 5:1 |

Here we use sustained ceilings for the oversubscription ratio. Report temporary peaks separately. Name the capacity used in the denominator and when it was measured. A radio’s usable capacity can change during the evening.

Give each workshop as much of its floor as it can use. Divide the remainder among those still asking for capacity in proportion to their weights, respecting their ceilings. Lend idle capacity until its holder needs it again. Under equal weights one busy workshop can get 100 Mbps, two can get 50 each and five can get 20 each.

That’s a useful bargain. A workshop can occasionally move a large archive at the full speed of the line while paying for a fraction of it. The bargain gets less attractive when all five schools decide that six o’clock on Thursday is a fine time to run a class.

**Schedule the shared resource against the allocation.** If the cooperative gives every circuit an equal vote, the quickest way to improve your service is to open another hundred circuits. Charging all of a workshop’s circuits to its share lets the workshop decide how to divide it.

### The missing 18 Mbps

All five workshops are busy. At the hillside workshop a laptop is restoring an archive from the cooperative’s cache. The restore program opened nine circuits. The player opened one. The workshop had left its share on the default setting of equal service per busy circuit.

| Traffic at the relay | Equal per circuit within the workshop | Give the class first use of 12 Mbps |
| --- | ---: | ---: |
| Video, one circuit | 2 Mbps | 12 Mbps |
| Restore, nine circuits | 18 Mbps | 8 Mbps |
| Other four workshops combined | 80 Mbps | 80 Mbps |

The teacher changes the workshop’s policy for the duration of class. The restore runs a little longer. The grower finishes explaining the ditch.

The workshop can give the relay two local labels and a scheduling rule. Only the workshop needs to know which label belongs to the video and which to the restore.

There’s still a risk next Thursday. **The class needs 12 Mbps and the workshop bought a floor of 10.** The teacher can ask for a stronger commitment, select a lower bitrate or put a copy on the classroom side of the bottleneck before the students arrive.

### When the radio loses capacity

Now cut the usable rate to 40 Mbps with all five queues backlogged. Leave the promises in force. The aggregate floor still comes to 50 Mbps. The reservation ratio is now 125%. With equal reductions each workshop gets 8 Mbps. Each falls 2 megabits short in a full second.

Another agreement might protect the clinic first or let the operator preempt discounted backups. Specify who bears the shortage, what counts as a missed commitment and what follows. Keep the promised floor in the record when capacity falls. Otherwise the operator can achieve perfect compliance by lowering the promise every time the radio gets wet.

## What does “up to” buy?

A buyer should be able to distinguish four numbers. What may I use? What will you supply on demand? What am I likely to get at the hour I care about? What did I receive? The grant, agreement and observations together can answer them.

On a faster line a provider might offer a 20 Mbps floor, a 100 Mbps sustained ceiling and a temporary peak of 250 Mbps. Suppose the buyer can accumulate 9,000 megabits of burst credit. The balance falls by the excess above the sustained rate and refills by the unused allowance below it, up to the limit. A full balance permits 60 seconds at 250 Mbps because the excess costs 150 megabits per second. At idle it takes 90 seconds to refill from empty.

Does the provider promise to honor the burst when everyone presents a full balance at once? In this offer the answer is no. Credit gives permission to compete for spare capacity. A provider willing to reserve the peak can sell a different plan.

The details belong in resource-specific profiles.

| Resource | Useful terms | What the buyer might observe |
| --- | --- | --- |
| Connectivity | Direction, floor, sustained and peak rates, burst rules, transfer quota | Payload delivered, queue delay, loss, time below floor |
| Compute | Processor class, scheduled time per interval, parallelism, preemption | Runnable time, time scheduled, throttling, longest stall |
| Memory | Resident capacity, reclaimable excess, notice or eviction policy | Resident bytes, bytes reclaimed, time stalled |
| Storage | Reserved bytes, logical limit, retention, read and write service | Occupancy, write refusals, operation latency, retrieval failures |

A drive can have plenty of space and a queue of reads a mile long. Report contention separately for capacity and for the ability to serve requests. If somebody reserves 100 GB, explain what happens to accepted files when the operator needs the space back. A video cache and the only copy of the class photographs deserve different answers.

## Who carries the risk?

Suppose the cooperative relies on Diana for traffic that has to come in from outside the neighborhood. She commits 20 Mbps, with permission to use up to 100 Mbps. What can the cooperative do with that grant?

- **Delegation.** The treasurer can administer the cooperative’s allocation. The grant still belongs to the cooperative.
- **Suballocation.** If Diana permits it, the cooperative can divide its 20 Mbps commitment into five simultaneous 4 Mbps shares. Keep the shares within the parent grant and count the commitment once at Diana’s pool.
- **Provision.** If resale is permitted, the cooperative can issue its own five 10 Mbps commitments. It has promised 50 Mbps against 20 Mbps assured upstream. It bears the risk on the other 30. It might buy standby capacity, serve content locally where that satisfies the contract, or accept the cost of missed deliveries.

The cooperative can also sell a different product. “Have Thursday’s selection ready to play in this classroom by six” leaves it free to fill a cache at dawn. The workshop can verify the result without learning how many disks the cooperative owns.

For a consumable allowance the accounting rule is tougher. Give two laptops a shared 4 GB transfer budget and then disconnect them from the accounting service. They can keep spending safely if each has already received a separate 2 GB allowance. Either can seek a larger share when they can coordinate again. A second route, a copied grant or a restart must preserve the amount already spent or committed. Restore that state before reopening metered service.

## Observability from the customer’s side

A developer rents a virtual machine with eight virtual CPUs. A build that usually finishes before the coffee is ready runs through lunch. Is there any point in buying a larger machine?

The plan promises the equivalent of two processors’ worth of scheduled time, measured over each clock minute with sufficient demand. All eight virtual CPUs can run concurrently. Here’s one minute according to the host.

| Observation | Result |
| --- | ---: |
| Eligible demand, eight virtual CPUs continuously runnable | 480 CPU-seconds |
| Committed minimum | 120 CPU-seconds |
| Delivered | 144 CPU-seconds |
| Runnable but unscheduled | 336 CPU-seconds |
| Average processor time supplied per second | 2.4 CPU-seconds |
| Share of eligible demand served | 30% |

The provider met the minute’s commitment. The virtual CPUs spent 70% of their combined time ready and waiting. The build’s elapsed time depends on which work had to wait. The same 144 CPU-seconds could arrive fairly evenly or the machine could run flat out for 18 seconds and receive nothing for the next 42. Include the longest stall and measurements over shorter intervals when responsiveness matters.

**Show demand, entitlement, delivery and constraint side by side.** A host scheduler may be able to distinguish a tenant hitting a configured cap from a runnable task waiting behind another tenant. The guest can time the build. Either party can report a delay without knowing its cause. Preserve “unknown” when the evidence runs out.

If the cap held the build back, a higher ceiling might be worth buying. If the host was too busy to give the machine even half its existing ceiling, the developer has a good reason to ask what else the upgrade changes.

An operator can expose observations through the node management service. Use ordinary queries for a grant, its usage and its history. Let the consumer subscribe to events such as a missed floor, a shrinking burst balance or a changed pool disclosure. A useful observation identifies its issuer, the resource or grant, the measurement point, the interval, the method and the units. Include the applicable terms and distinguish measured values from estimates.

Keep the counts behind percentages. If a provider reports that it met the floor 99% of the time, how many intervals did it test? Separate idle periods, eligible demand, known outages and missing samples. The agreement says how each affects compliance. If the monitor disappeared along with the radio, we have a gap in the record. We can’t count that hour as successful delivery.

### What the provider chooses to disclose

“4:1” might be a measurement taken at noon, a planning target or a ceiling the provider promises through renewal. A fourth offer could let the customer leave without penalty above 6:1. Give each statement a scope, a date and its actual force. An average across a hundred hosts can hide a very unpleasant afternoon on one of them.

A useful comparison for the workshop might show how often delivery fell below 12 Mbps on recent Thursdays between six and seven, when the workshop was asking for at least that much. Include the longest run of consecutive misses. A pool oversubscribed 10:1 with staggered demand could serve that hour better than one oversubscribed 3:1 where every customer starts at six.

Providers can compete on disclosure. One might publish pool statistics, another might hire an auditor, and a third might disclose only its delivery record and offer generous credits. A community can require more from its suppliers. The reference runtime should make a customer’s own usage, limits, waits and known causes easy to inspect. Label unavailable or withheld information explicitly.

An operator’s claim, a customer’s measurement and an auditor’s finding can coexist with their original attribution. Agree in advance on which measurements settle a bill and how to challenge them. A relay can account for payload it sent while a player counts verified blocks it received. Both can be right about a lost block.

Keep detailed observations close to the parties who need them. In a pool of two households, publishing minute-by-minute totals can tell one family when the other went to bed. Coarser intervals, delayed summaries and limited audiences are choices worth offering.

## What would make another line worth buying?

The cooperative sees a busy radio every Thursday. The teacher sees a frozen picture. The first evening’s fix costs one person a longer wait for a restore. Buying a faster line would have left the workshop’s scheduling problem intact.

After the change, the workshop can record how often it still misses the start of class, compare evening delivery across providers and invite bids for a dependable showing. Include the cost of moving the content, checking the new provider and leaving the old agreement. A cheaper monthly price can take a long time to pay for a Saturday spent moving files.

An operator deciding whether to install another radio can ask which workshops would commit to a better evening service at a stated price. Five high utilization readings may belong to one person who is perfectly happy to wait. Five conditional orders from independent buyers tell the operator something else.

## Try it next Thursday

Extend the relay experiment in [Connectivity in the Trust Network](trust-network-connectivity.md). A single client machine can generate five independent workshop workloads. Use a controlled payload rate, a simulated meter and a fixed set of accepted terms. Keep the player unchanged.

| Experiment | What should be observable |
| --- | --- |
| Run one, two and five backlogged workshops on the 100 Mbps pool | With equal weights, each active workshop gets 100, 50 and 20 Mbps respectively. |
| Open nine restore circuits alongside one player | The workshop keeps its 20 Mbps. Changing its internal policy moves the split from 2/18 to 12/8. |
| Reduce the pool to 40 Mbps for a full measurement interval | Each workshop gets 8 Mbps under equal reductions. Keep the 10 Mbps commitment and record five shortfalls. |
| Stop the monitor for a minute | The history shows the gap. A separate outage report can still be attached. |
| Add a sixth identical customer after restoring capacity | The ratio moves from 5:1 to 6:1. Compare a dated disclosure with a contractual ceiling of 5:1. |
| Change routes and restart a node with 1 GB left | All devices together can spend at most the remaining 1 GB. |
| Move next week’s delivery to another supplier | Keep the class roster, publication permissions, prior measurements and any outstanding credit. |

Give the teacher the workshop’s records. Can she tell whether to pause the restore, buy a better plan or ask for a credit? Give the operator the pool history and the bids for next Thursday. Is there enough business to pay for another radio?

The teacher should be able to find the missing 18 Mbps. The operator should be able to make the investment decision without ever finding out what was on that laptop.
