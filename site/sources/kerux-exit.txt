# One screening after the organizer leaves

Jo has a half-watched film on his machine. Its publisher has gone home, the catalog he used is down, and the household about to sell him the next block has left. His old credential no longer works. The useful question is what Jo has to buy again.

[The release trial](../../experiments/kerux/kerux-exit.py) gives Jo a membership, a delivery ceiling and a local receipt journal. He pays once for access. His second purchase of any kind is delivery of the encrypted index. A second member later buys that same index and the opening payload from him. His earnings increase his balance. His delivery ceiling stays put.

## What happened

The recorded comparisons use the MPEG-TS fixture. New runs use [AV1 and Opus in WebM](../applications/kerux-streaming.md#webm-cut-format). Stored bytes include initialization in each cut. The expected playback digest covers the continuous stream with one header. Encoded size affects the number of paid blocks.

In the [recorded runs](../../experiments/kerux/kerux-exit-measurements.json), Jo paid 100 credits for membership and spent exactly 8,960 credits on 35 verified blocks of the paced edition. He earned 512 from the opening range. Bob disappeared after earning 768 of Jo's credits. Alice earned 2,048 and Carol 6,144. The custodian held Bob's separate 12-credit retention installment pending resolution of the inconclusive audit. There was no second membership fee, extra delivery, unacknowledged dispatch or call to the publisher or a fixture administrator.

| Paced case | Decoded video frames | First frame | Long gaps | Committed credits |
| --- | ---: | ---: | ---: | ---: |
| One route, healthy | 3,000 | 18.69 s | 0 | 10,476 |
| One route, interrupted | 1,050 | 18.72 s | 0 before stopping | 4,076 |
| Three routes, healthy | 3,000 | 19.06 s | 1 of 0.48 s | 10,476 |
| Three routes, interrupted | 3,000 | 19.06 s | 1 of 0.49 s | 10,476 |

One route finished one of two attempts at 14,552 committed credits per completion. Three routes finished two of two at 10,476 each. The extra completion cost 6,400 credits across the matched attempts. Of those credits, 5,632 funded the rest of Jo's screening and 768 funded the concurrent reader's additional deliveries. The reader's first cold seek took 27.33 seconds during the swarm interruption. Repeated cached seeks took about 14 milliseconds. The one-route interruption left a 3,145,052-byte playable prefix. Failed seeks there are marked unsuccessful in the measurements.

The short trial recovered all 20,942,636 bytes and decoded 1,000 video frames plus audio. The verifier matched 100 signed postings, including Jo's 20,736 delivery credits and 1,280 of independent seed income. Alice's 12-credit retention installment remained held. On copies of this report, the verifier rejected an altered balance, a repeated delivery proof and an additional unmatched dispatch.

## Direct IRS recognition trial

The [directory trial measurements](../../experiments/kerux/kerux-directory-measurements.json) cover five isolated installations. Jo enrolled with both networks and submitted a separate change signed by his old and new keys to each. The two multi-provider screenings finished. The single-provider screening lost its remaining source in the interrupted case. Across two attempts per configuration, the providers committed 20,952 credits for two completions with multiple routes and 14,552 for one completion with a single route.

The [independent verifier](../../experiments/kerux/kerux_verify.py) reconciled 44 postings in the interrupted multi-provider screening. Jo spent 8,960 delivery credits and earned 512 for serving the second viewer. Bob's audit was inconclusive, leaving 12 retention credits held. All four paced cases rebuilt their account projections. This trial exercises directory continuity. It does not measure collection transfer costs.

## Reproduce the trials

To run the short case with independent evidence verification in the [offline sandbox](../../tests/sandbox/README.md), use `"$HOME/.local/bin/tn-ipc-test" experiment experiments/kerux/verify-exit.py`.

Run from the checkout on Linux with Rust, Python 3.11 or later, FFmpeg, libsodium and `setpriv` with Landlock support. Build both binaries. The experiment needs writable space for its media, balances, custody journals and reports. Keep the work directory private. It contains participant wallets and playback keys.

```sh
cargo build --release --locked --offline
export KERUX_REQUIRE_ISOLATION=1
work=$(mktemp -d)
python3 experiments/kerux/kerux-exit.py "$work" --suite
KERUX_EXIT_RUN="$work" cargo test --locked --offline --test spec -- --input experiments/kerux/kerux-exit.feature
python3 experiments/kerux/kerux_verify.py "$work/swarm-interrupted/report"
```

The suite launches five independent installations. The short film is about 20 MiB. The four paced runs play the same ten-minute programme in parallel. The retention periods are 45 and 700 seconds respectively. The trial waits for their actual close. To run just the short case, omit `--suite` and use a fresh directory. To run just the paced exit, add `--paced`. A single run places its report directly inside the specified work directory. The [Gherkin feature](../../experiments/kerux/kerux-exit.feature) runs the full suite itself when `KERUX_EXIT_RUN` is absent.

The summary goes to `measurements.json`. Each `report/` directory retains the public evidence for the [independent verifier](../../experiments/kerux/kerux_verify.py). It uses the Python archive interoperability implementation of Ed25519 verification. It needs only that report and the repository code. It accepts the public credentials in the bundle as the trial's trust anchors. To check the media again, run the driver with `--suite --existing` on the complete work directory. The driver compares the retained output digest and decodes audio and video. The verifier checks the financial evidence independently of the media player.

## Sequence and checks

1. Mira signs a single indexed WebM release. Three households sign inventory receipts under funded agreements. The society and library list byte-identical copies. Every index page has three copies and every payload has at least two. No household in the swarm case has the whole release.
2. Jo buys membership for 100 cooperative credits and approves one credit per stored KiB up to the exact cost of the edition. The reader has an independent 100-credit membership and delivery cap. Jo plays through the nearest segment boundary to one third whose successor needs another block. He offers the encrypted index and opening payload from his cache. The second member buys those blocks through Jo's endpoint.
3. The driver takes the studio, source, staging area, publisher wallet and first catalog offline. It identifies the cheapest eligible household for the next absent block, breaking ties by provider identity. It stops that process and checks that the other inventories cover the suffix. A relay drops exactly one posting reply across the competing file transfers. The control with only one route must lose its reply before that route goes down.
4. Jo deletes his retained key, rotates at the society and library directories and opens the original edition at the library. A fresh introduction with the former credential fails. The delegate confirms the original activation and the remaining households quote the missing hashes. Reconciliation files the verified order again. Both the original bill and the signed posting remain unchanged.
5. Jo resumes into the original output. The second member seeks concurrently in another session. A separate FFmpeg process reads the growing output. The driver compares every output byte to the fixture, including the recoverable prefix of a failed attempt. After two more reconciliations across service restarts, the observer challenges every household. At period close a passed audit pays 12 credits. An inconclusive audit holds the 12 credits for later resolution. The driver deletes projections, rebuilds from journals and compares state digests and signed account statements.
6. The verifier recomputes signed references. For each reservation, it checks that exactly two counterparties report the same order. It matches delivery quotes, orders, dispatches, acknowledgments and postings to the measured inventory. The signed membership posting, each household fee, seed income, audit payment and hold have different obligations. An unrecognized debit, unexpected duplicate, repeated paid block, unexplained dispatch or change in total credits fails verification.

The [operator walkthrough](../applications/kerux-operators.md) describes the named-pipe transport, command sequence and wire decisions. The [recovery walkthrough](../applications/kerux-indexed.md#when-a-block-goes-missing) covers the harder case where an unacknowledged dispatch may require Jo to approve another fee.

## What the comparison measures

The control gives Alice the full film and selects her offer alone for delivery. Both cases retain the three funded agreements required for this publication. This isolates the effect of delivery alternatives and keeps the price of retention fixed. It does not estimate the market cost of storing just one copy. The single-host control carries extra dormant inventory. The per-period tariff is flat.

Each paced case has its own aggregate ciphertext queue shared by households, seed and seeker. Its rate in bytes per second is twice the continuous film size divided by 600. Provider lookup, quote, fetch and acknowledgment replies carry an application delay of 80 ms with seeded jitter of up to 20 ms. Seed 457 and the shared message ordinal determine each delay. The queue charges the actual stored ciphertext length. JSON framing, service discovery outside the household protocol and the local accounting services are outside that bandwidth model. The test is a local link simulation. It does not measure a physical network.

Time to first frame runs from decoder launch to the first observed decoded video frame. Stalls count wall-clock gaps exceeding the corresponding presentation-time advance by more than 300 ms. The driver inserts no deliberate playback pause. It records the first member's output separately from the second member's seeks. The seed sale and identity rotation can run while the decoder consumes an already acquired prefix. The interrupted single-host case attempts the seeks and records their failure. The failed screening contributes all its costs, even when no later block can be bought.

The cost measure is gross cooperative credits committed across both memberships, both viewers' deliveries and all funded retention installments. Paid totals exclude holds. A seed payment appears once, as part of the second member's delivery. The cost per completed screening divides both attempts' commitments by the number of completed main screenings. The incremental cost divides the difference in total commitments by additional completions. Equal completion counts leave a direct difference. These are transfers within a cooperative. CPU, storage hardware and labor have no assigned exchange rate in this trial.

The command log distinguishes provisioning, viewer approvals, scheduled faults, reconciliation and local operator checks. Service restarts, retention close and projection rebuilds are automated. Zero manual minutes describes this run. Estimating labor savings requires a repeat with a human operator.

## Four purchases and longer histories

The [cost experiment](../../experiments/kerux/kerux-cost.py) runs four cold purchases of identical 32 MiB input in each of four fresh networks. Each read opens a new viewer session. To separate the two histories, the driver adds either zero or 256 small credit issues to another account and independently adds zero or 256 changes to the household exposure setting. It sets the same effective byte ceiling in all runs. The prefixes measure additional event count. A credit issue is smaller than a signed delivery posting.

```sh
cost=$(mktemp -d)
for mode in replay snapshot batch
do
  python3 experiments/kerux/kerux-cost.py "$cost" --mode "$mode"
done
python3 experiments/kerux/kerux-cost.py "$cost" --summarize "$cost/summary.json"
```

`KERUX_COUNTERS` collects stream-lock waits, replay counts, writes and circuit openings. Wait times are sums across workers and can overlap. The driver also counts the bytes occupied by verified evidence. `KERUX_REPLAY=1` disables projections. Normally payment and custody save a disposable projection every 64 committed events. A digest, file metadata for the covered prefix and event continuity checks guard reuse. Deleting or damaging the file forces replay. `kerux operator rebuild HOME payment` and `kerux operator rebuild HOME swarm` compare the current model to full replay and return the digest.

`KERUX_BATCH=1` groups up to four fresh orders for the same host on one circuit. Each block still requires its own reservation, verification, acknowledgment and posting. Hosts retain their own unacknowledged-byte limits. Batching stays opt-in because it serializes those transfers within each group. See the [raw readings](../../experiments/kerux/kerux-cost-measurements.json) and [exit measurements](../../experiments/kerux/kerux-exit-measurements.json).

### Observed purchase costs

In the recorded run each mode delivered 16 byte-identical files. The busiest payment and custody histories each began with 256 additional events. The fourth purchase in that cell fell from 2.96 seconds under full replay to 2.23 with snapshots. In the cell without either extra history it fell from 2.73 to 2.12 seconds. Loading the projection and checking the journal still take time as the history grows.

| Mode | Median purchase time | Median events replayed | Median aggregate lock wait | Circuits per file |
| --- | ---: | ---: | ---: | ---: |
| Full replay | 2.033 s | 537,798 | 1,055 ms | 425 |
| Snapshots | 1.665 s | 194,502 | 725 ms | 425 |
| Snapshots and bounded batches | 3.270 s | 174,054 | 1.7 ms | 329 |

Grouping deliveries on one circuit cut aggregate wait because workers rarely contended for the same lock. The buyer spent longer waiting for sequential deliveries. The default therefore uses snapshots and keeps transfers concurrent. These timings include instrumentation, with other trials running on the same machine. The acceptance suite checks recovery and accounting independently of machine speed.

## Original archive and purchase baselines

The first archive handoff used the [four-second fixture](../applications/kerux-hardening.md). The viewer arranged two offers before playback, played two segments and then lost access to the primary archive and publisher wallets. The second archive supplied the rest. The joined 629,424 bytes matched the source and FFmpeg decoded both tracks. At the time, status queried the archive first. A failed query left the output empty even though reconciliation could still account for the primary’s 394,704 bytes. [Outage tests](../../features/applications/media.feature) cover independent status reporting.

The two plays fetched 394,704 and 303,192 ciphertext bytes. Uninterrupted play fetched 631,072. The extra 66,824 bytes came from a second manifest and a repeated boundary block. The offers charged different rates, so the byte difference alone cannot price the handoff.

The repeated-read baseline used three fresh local networks with one provider apiece. Each reader bought the same 32 MiB object four times, starting a new session for each purchase and keeping provider and payment histories. Every copy matched. Each read used 130 dispatches and 34 quote queries and posted 33,280 credits.

| Read | Prior payment events | Prior custody events | Elapsed seconds in three trials | Median seconds |
| --- | ---: | ---: | --- | ---: |
| 1 | 3 | 3 | 1.520, 1.537, 1.491 | 1.520 |
| 2 | 263 | 133 | 1.904, 1.982, 1.938 | 1.938 |
| 3 | 523 | 263 | 2.461, 2.319, 2.419 | 2.419 |
| 4 | 783 | 393 | 3.019, 2.954, 2.987 | 2.987 |

Each session wrote 651 JSON files occupying about 1.56 MB before filesystem overhead. The [download history](../../capabilities/swarm/src/download.rs) included one opening and five events per purchase. Each purchase added a reservation and posting to the [custodian’s history](../../services/payment/src/lib.rs). At this baseline each decision replayed the entire stream under lock. Both histories grew together and concurrency varied. The [later comparison](#observed-purchase-costs) varied those histories independently over 48 purchases.

The baseline followed the single-provider setup in the [paid trial](../../experiments/storage/cas-paid-swarm.py) with a release binary, 500,000 credits for one reader, a 600-second term, zero retention installment, one credit per KiB and an 80,000-credit session cap. Each timer ran from CLI launch through capture of stdout in memory. Byte comparison, spending queries and counting files under the new session directory occurred outside the timer. Reusing the session would measure cached reads. To investigate replay with the current implementation use the [full replay mode](#four-purchases-and-longer-histories).

The baseline suite passed 106 scenarios with 416 steps across 12 features, three unit tests, range and vector checks and a separate 32 MiB recovery trial. The [paced playback measurements](../applications/kerux-hardening.md#measure-playback-under-delay) came from an independent run. The automated trials leave two costs unmeasured. One is the cost of limiting unpaid traffic for viewers with intermittent connections. The other is actual operator time. In the [fictional season](kerux-experiments.md#the-fictional-lake-street-film-society), assumed labor accounted for $70.40 of $74.58 in fallback costs.
