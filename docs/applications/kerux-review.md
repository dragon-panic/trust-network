# Kerux screening plan baseline

Planning notes from December 12, 2026. The observations and proposed work below describe the starting point for the [screening plan](kerux-screening-plan.md). For the running system see [recovery](kerux-hardening.md), [indexed playback](kerux-indexed.md) and [operator exit](../experiments/kerux-exit.md).

The next demonstration should put a film society in charge of a screening while the studio is closed. Jo should be able to finish Mira's film, see what the interruption cost, and pay the households that served it. Count how often somebody has to call Mira or the network administrator. That is a direct test of the [project's economic objective](../trust-internet-design.md#architectural-fitness-criteria).

## What holds up

The strongest result is the distinction between what each party knows and what it can decide. A lost reply can consume the archive's final allowance, leave the viewer with no usable bytes and earn the host zero. All three records can be correct. Preserve that distinction through every change to billing and recovery. [Recovery scenarios](../../features/applications/media.feature) · [Signed observations](../../applications/kerux/src/media/meter.rs)

The [Rust and Python archive trial](../services/archive.md) is the best test of replaceability so far. Two implementations make their own custody and delivery decisions, and the reader keeps the same ticket. The [calculator network](../../features/network/networks.feature) demonstrates selective recognition and independent admission. The [swarm](../architecture/cas-swarm-walkthrough.md) demonstrates a viewer earning and spending credits as a provider. Each result is worth preserving as a regression test.

## Where the examples stop connecting

| Question | What the current implementation requires | Consequence |
| --- | --- | --- |
| Can a household earn credits by serving the film I play? | [Playback](../../applications/kerux/src/media/mod.rs) uses the 16 MiB archive format. Its [offer](../../applications/kerux/src/media/meter.rs) selects one archive and accrues picodollars. The [paid file reader](../../tools/trust-cli/src/swarm_cli.rs) takes a private indexed share and posts cooperative credits. | The player cannot buy a missing segment from the paid swarm. The two statements use different units and different evidence. |
| Can I rotate my credential after the studio closes and keep watching? | The [membership](../../services/keydesk/src/lib.rs) names a viewer identity and one key service. [Renewing spending terms](../../tests/acceptance/media/hardening.rs) after credential rotation calls publisher admission again. A [household permit](../../capabilities/swarm/src/custody/transfer.rs) also binds a specific credential. | An existing membership can survive while the ability to buy more delivery lapses. A fresh player also depends on the designated key service. |
| Can another society run the service? | [Catalogs](../../applications/kerux/src/media/catalog.rs) and archives have fixed role lists. [Identity lookup](../../services/directory/src/lib.rs) uses a local access point. A [swarm endpoint](../../capabilities/swarm/src/service.rs) launches a local process with a directory path. [Delivery clearing](../../capabilities/swarm/src/delivery.rs) loads the clearer wallet inside the lab. | Distinct signatures and journals establish who decided what. Independent operation still needs service interfaces that work without shared storage or another party's wallet. |

## Two checks from this review

**Archive handoff.** I used the [four-second fixture](kerux-hardening.md), arranged both offers before the first play, played two segments, then took the primary archive and publisher wallets offline. The fallback finished the cut. The joined 629,424 bytes matched the source and FFmpeg decoded both tracks. With the primary still offline, its [status query](../../applications/kerux/src/media/meter.rs) exited with empty output. Reconciliation still matched 394,704 bytes at the primary. The archive query runs before the local receipt scan and clearer query, so its failure hides information that remains available.

The two plays fetched 394,704 and 303,192 ciphertext bytes. One uninterrupted play of the same edition fetched 631,072. The extra 66,824 bytes equal a second manifest and a repeated boundary block. Both hosts did work. A viewer choosing a fallback should see the additional cost and how much of the original budget remains. This comparison measures bytes. The two offers charged different rates.

**Cost of repeated paid reads.** I ran three fresh local networks with one provider each. Within each network I bought the same 32 MiB object four times using fresh reader sessions, keeping provider and payment histories. Every output matched, with 130 dispatches, 34 quote queries and 33,280 credits posted per read.

| Read | Prior payment events | Prior custody events | Elapsed seconds in three trials | Median seconds |
| --- | ---: | ---: | --- | ---: |
| 1 | 3 | 3 | 1.520, 1.537, 1.491 | 1.520 |
| 2 | 263 | 133 | 1.904, 1.982, 1.938 | 1.938 |
| 3 | 523 | 263 | 2.461, 2.319, 2.419 | 2.419 |
| 4 | 783 | 393 | 3.019, 2.954, 2.987 | 2.987 |

Each viewer session wrote 651 JSON files totaling about 1.56 MB before filesystem overhead. The [download journal](../../capabilities/swarm/src/download.rs) records one session opening and five events per purchase. Each purchase also adds a reservation and a posting to the [custodian's shared history](../../services/payment/src/lib.rs). The [store](../../crates/trust-store/src/lib.rs) reads the entire stream under lock for each decision. Both histories grew together and concurrency varied. Isolate those costs before selecting an optimization.

To repeat the timing check, follow the single-provider setup in the [paid trial](../../experiments/storage/cas-paid-swarm.py) with the release binary. Issue 500,000 credits to one reader. Use a 600-second term, zero retention installment, one credit per KiB and an 80,000-credit cap per session. Time each full CLI read from process launch through capture of stdout in memory. Compare the bytes and query spending outside the timer. Count JSON files under each new session directory. Reusing a session measures the cache instead.

## Improvement plan in order

1. **Make interruptions intelligible.** Read local evidence first. Give archive and clearing queries independent deadlines and show each result or its absence. Distinguish unknown, expired, refused and zero. Track the last complete output segment separately from signed delivery receipts. Test a missing archive, missing clearer and a player stopped during output. A status check must never initiate a purchase.
2. **Play one indexed edition.** Add a versioned edition identifying the object format, length and segment ranges. Stream publication into [indexed storage](../../capabilities/content-addressing/src/lib.rs) and use [range reads](../../capabilities/content-addressing/src/read.rs) for playback. Keep existing signed editions readable. Start with a film over 16 MiB, one rendition and a local cache. Require byte equality, cold seek, bounded memory and no new request for a cached boundary block.
3. **Put paid delivery behind that player.** Use the membership to obtain the indexed share. Let hosts issue delivery offers under their own rules. Start with creator compensation covered by membership and one delivery budget in cooperative credits across all hosts. Count outstanding reservations against it. Persist verified bytes before acknowledgment. Drop one host and one posting reply during playback. Require exact recovery, no duplicate posting and a statement reconciling posted, reserved and available amounts. Show unmatched dispatches separately. A new purchase after an uncertain dispatch needs explicit consent.
4. **Repeat across independent operators.** Provision a society and a library with separate storage and selected mutual recognition. Replace local paths and fixed role names with resolved service descriptions and independently configured routes. Give clearing and payment their own endpoints. Test a third catalog, a moved provider and conflicting directory answers. Then rotate Jo's credential while Mira is offline. Test both a previously authorized delegate issuing fresh terms and the absence of that authority. The latter should explain precisely which decision is missing. Keep earlier receipts verifiable.
5. **Measure the cost of keeping the promise.** Vary payment and custody history independently. Compare full replay with rebuildable snapshots, then compare per-block purchases with bounded batches. Delete the projections and require identical balances after replay. Run a paced screening with bandwidth limits, jitter and a disappearing peer. Track time to first frame, stalls, repeated paid bytes, held funds, operator minutes and cost per completed screening. Compare a single host and a swarm at equal tariffs and equivalent failure conditions.

## Who bears the cost of a lost acknowledgment?

In this baseline the host can send a block and earn nothing if the viewer disappears before acknowledging it. The viewer can have credits tied up until the claim expires. Neither party can infer intent from silence. Give each host a limit on outstanding unacknowledged bytes per viewer, and let it pause further delivery when it reaches that limit. Test the effect on honest viewers with intermittent connections. Measure unpaid traffic, temporarily unavailable credits and the cost of resolving disagreements. A larger batch saves paperwork at the price of more work at risk.

For the first society trial, keep the offer simple. The [fictional season](../experiments/kerux-experiments.md#the-fictional-lake-street-film-society) attributed $70.40 of $74.58 in fallback cost to operator time. That assumption deserves a field measurement. Record how often a member needs help and who supplies it before adding referral disputes, subscription pools or more discovery machinery.

## Verification

The ordinary offline suite passed 106 scenarios and 416 steps across 12 features, plus three unit tests and the range and signed-vector regressions. The separate 32 MiB paid recovery feature also passed. The [ten-minute screening](kerux-hardening.md#measure-playback-under-delay) is an earlier recorded run at 128 × 96, five frames per second with added delay. This review reran the short film and paid recovery experiments.
