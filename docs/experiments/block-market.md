# Buying a recording by hash

A release build on local Linux pipes reconstructed the same 33,554,432 bytes from a full supplier, competing partial suppliers and local verified ciphertext. The encrypted inventory contained 129 data blocks and one index block of 256 KiB each. The publisher was offline during retrieval. The [driver](../../experiments/storage/cas-paid-swarm.py) checks the reconstructed digest and reconciles postings. Run from the repository root with the [offline launcher](../../tests/sandbox/README.md).

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/measure-market.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/cas-discovery.py
```

See [Archive tracking under load](archive-trackers.md) for local trackers, shared lookup costs, coverage masks and gaps during failover.

## Verified output and costs

| Run | First output (s) | Elapsed (s) | Sampled peak KiB | Upstream blocks | Delivery credits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Single supplier | 0.470 | 9.031 | 19,740 | 130 | 33,280 |
| Cold swarm | 0.243 | 6.656 | 20,792 | 130 | 33,280 |
| Warm replay | 0.056 | 0.686 | 7,216 | 0 | 0 |
| Interrupted | 0.220 | 12.122 | 20,356 | 129 | 44,032 including resume |
| Resume | 0.011 | 0.341 | 12,016 | 1 | included above |
| Warm eight-byte range | 0.011 | 0.021 | 268 | 0 | 0 |

[Measurements by supplier](../../experiments/storage/cas-paid-swarm-measurements.json) include index and data bytes. The cold run used four simultaneous gets across two suppliers. Bob sold the index and 87 data blocks, Alice sold 42 data blocks. The warm run reused all 130 verified blocks. No duplicate purchases occurred within the interrupted session. One lost supplier and missing tail coverage left 33,548,672 verified output bytes. The client identified the absent hash. Recovering that block let the restarted client produce the entire recording. Bob supplied the index and four data blocks across these attempts, Carol supplied 42 and Alice supplied 83.

Each household also earned 12 credits for audited retention. An independent tail probe cost 512 credits for the index and one block. A reader offering those same two cached blocks under its own terms earned 1,024 credits from another buyer. The original reader's costs stayed on its own account.

These are individual wall-clock samples on a shared machine with other builds active. Timing includes process startup. The first bytes on stdout have passed block verification. The full digest is checked at completion. Short runs can end between memory samples. The cold swarm issued 102 quote queries against 34 for the single supplier. Concurrent reads saved time in this run, while recovery took longer and used a more expensive supplier.

In a [second run](../../experiments/storage/market-repeat.json), the single supplier finished in 1.586 seconds, the swarm in 2.730 and replay in 0.227. The interrupted session cost 43,264 credits. Randomized encryption changes which hashes each supplier receives. The two runs disagree on which cold route was faster. Both avoided all 130 purchases on replay.

## Directory lookup

A separate debug-build [trial](../../experiments/storage/cas-discovery.py) made the same SDK lookup against a standalone operator and a forwarding operator. The [recorded results](../../experiments/storage/cas-discovery-measurements.json) count framed traffic at each Directory endpoint, excluding IRS traffic and block transfer.

| Route | Time (ms) | Internal hops | First provider bytes | Second provider bytes | Credits |
| --- | ---: | ---: | ---: | ---: | ---: |
| Local | 236.118 | 0 | 4,275 | 0 | 0 |
| Forwarded | 384.594 | 1 | 4,158 | 4,228 | 0 |

Forwarding cost one extra provider exchange. The client could keep its original relationship and disclose its identity to one Directory. These measurements give little reason to ask every client to manage referrals.

## Seeking across a gap

Three suppliers held overlapping parts of a seven-block stream. A reader asked for 18,768 bytes starting inside the stream after the only supplier of position 3 lost that block. Each trial identified the missing hash, then completed the read after the block returned. The [driver](../../experiments/storage/archive-groups.py) runs the [scenario](../../tests/acceptance/archive_groups.rs) in a debug build.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/archive-groups.py
```

| Discovery | Directory bytes to find gap | Time (ms) | Directory bytes to resume | Time (ms) | One description (JSON bytes) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Per hash | 52,745 | 3,813 | 17,370 | 2,064 | 0 |
| 32 | 25,456 | 2,749 | 11,277 | 1,702 | 958 |
| 64 | 25,631 | 2,774 | 11,437 | 1,702 | 978 |

The [samples](../../experiments/storage/archive-groups-measurements.json) count framed traffic at the Directory during each read, including concurrent listing updates. IRS and Archive traffic are outside those counters. Description size depends on the decimal encoding of the hashes. Each width covered the same seven addresses in one short group. Both cut Directory bytes by more than half while finding the gap and by about a third during recovery. The small difference between widths tells us little about longer streams. A second mask for complete groups would have saved no lookups here.

## More suppliers than Directory slots

The [popularity trial](../../experiments/storage/archive-popularity.py) started 65 Archive processes. Each had a verified copy of the popular block and its own neighboring block. One local Directory accepted 64 advertisements. The 65th supplier could still sell directly. The [debug run](../../experiments/storage/archive-popularity-measurements.json) used 272,089 framed Directory bytes for the publication attempts. A two-page search returned 32 offers in 62,277 bytes and reported an incomplete result. A separate four-page search returned all 64 in 120,847 bytes. After the first listed supplier stopped, trying it and buying from the next cost 271 ms.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/archive-popularity.py
```

## Distribution through ordinary reads

**Use individual hashes by default.** This preserves the reader's choice about disclosing adjacent addresses. Use 32 for a long sequential read when the Archive must discover stock. Going from 32 to 64 saved one lookup on the longer recording. Use 64 when the reader already intends to disclose that much of the stream and minimizing Directory traffic matters. Both widths need the [reader and operator to opt in](../services/archive.md#grouped-discovery).

The [release driver](../../experiments/storage/archive-distribution.py) runs the [signed recording scenario](../../experiments/storage/archive_distribution.rs) and prints the [raw measurements](../../experiments/storage/archive-distribution-measurements.json). Run from the repository root.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/archive-distribution.py
```

A publisher submits the encrypted recording to its assigned IDS. One read through the supplier seeds its inventory from the original Archive. The original Archive then stops. The supplier advertises verified holdings at one record Directory. The direct case buys from this supplier. In the other cases a reader selects a shared Archive or its own separate Archive. These intermediaries discover the supplier through the Directory. They keep their acquisitions private so that other intermediaries in the same run cannot use them as additional suppliers.

Each reader starts in a fresh [outside SDK process](../../tests/architecture/consumer/src/main.rs) with a separate home and credential, opens the item through the IDS and checks the exact signed revision. The driver compares every delivered byte with the submitted ciphertext. Within a trial, the same readers and revision serve each route. A barrier releases the readers together. The driver evicts optional holdings between cold runs. Separate trials use fresh keys and encryption. The launcher's local pipes carry every service call.

### A short recording with 100 simultaneous readers

The 9,040-byte encrypted item needs one index and three data blocks of 4,096 bytes each. Origin bytes count payload leaving the advertised supplier during that wave. Total payload counts every delivery hop. One shared Archive made four purchases and served 400 blocks. A separate Archive for each reader made 400 purchases. Independent purchases at different operators are intentional. No operator bought a hash twice in a wave.

| Route | Origin bytes | Total payload | Directory lookups | Directory bytes | Last completion (ms) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Direct | 1,638,400 | 1,638,400 | 0 | 0 | 636 |
| Shared, per hash | 16,384 | 1,654,784 | 204 | 895,238 | 1,041 |
| Shared, 32 | 16,384 | 1,654,784 | 201 | 823,911 | 1,119 |
| Shared, 64 | 16,384 | 1,654,784 | 201 | 822,732 | 1,166 |
| Separate, per hash | 1,638,400 | 3,276,800 | 800 | 3,518,381 | 2,618 |
| Separate, 32 | 1,638,400 | 3,276,800 | 300 | 1,255,510 | 2,162 |
| Separate, 64 | 1,638,400 | 3,276,800 | 300 | 1,252,828 | 2,097 |

The lock combines accepted fills. Concurrent requests for a quote can still trigger independent lookups before the first fill finishes. Every reader asks for the index by ordinary hash. Describing the three neighbors on 100 circuits added 51,700 JSON bytes at width 32. The shared Archive saved 99% of the supplier's payload with any discovery method. At this scale the grouped routes through one shared Archive spent more framed bytes overall than the plain route.

With the supplier stopped, the shared Archive served the same 100 fresh readers with zero upstream payload and zero Directory lookups in each mode. With the supplier back and the Directory stopped, a cold shared Archive given the supplier GUID bought each block once. A new customer could read from warm holdings with both services stopped. The [independent resource trial](../../features/services/archive_resources.feature) also stops the assigned IDS and checks the resulting refusal of a fresh read.

### One reader and 65 consecutive data blocks

The 260,040-byte encrypted item needs 66 blocks including the root. The first two columns measure the supplier's publications before the wave. The description column counts JSON sent by the reader to the selected intermediary. The last two columns time the first verified output and completion.

| Discovery | Advertisements | Ad bytes | Lookups | Lookup bytes | Description bytes | Signatures during read | First (ms) | Done (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Per hash | 66 | 276,844 | 132 | 577,722 | 0 | 3,647 | 87 | 1,042 |
| 32 | 4 | 15,265 | 5 | 20,335 | 8,043 | 2,126 | 62 | 703 |
| 64 | 3 | 11,624 | 4 | 16,548 | 7,881 | 2,113 | 69 | 685 |

Per hash, the intermediary looked up each block for quotation and again for acquisition. With grouping it reused one discovery answer per group and still looked up the index twice. Both masks cut Directory read traffic by over 96%. Each upstream fill was still a verified purchase. The warm read used no Directory traffic. The plain warm read took 126 ms and sent no descriptions. A second mask for complete groups would cover at most three groups here and would introduce another discovery step for partial holdings. These runs give little reason to add it.

The [32 MiB comparison](#verified-output-and-costs) used a reader's local cache and 256 KiB blocks. Here a warm intermediary still transmits the recording to each reader. Both workloads eliminate repeated upstream payload. The different layouts, signing costs and process boundaries make absolute times specific to each run.

### What the counters cover

The [raw rows](../../experiments/storage/archive-distribution-measurements.json) include waves with 1, 10 and 100 readers. The standalone Archive admits 128 live circuits. A simultaneous start of 1,000 readers would exceed admission on the shared route. Timings are individual samples on a shared Linux host. Small differences between widths can change with scheduling.

- `wire_bytes` sums framed service endpoint traffic, including the IRS, IDS, Directory and Archives. `directory_bytes` counts the Directory part. `description_bytes` measures serialized commands before framing. It is already carried in the Archive traffic.
- `first_us` is the earliest verified output observed at stdout. The reader still verifies the complete item. `last_us` measures the slowest reader, including process startup. `batch_us` includes the barrier and joins. The two measured items fit one index page apiece. Signed dispatches accounted for one index per transfer hop, with no extra page reads. A seek spanning pages can cost more.
- `peak_cache_bytes` sums distinct ciphertext at the intermediary homes. Holdings grow monotonically within a cold wave. This excludes journals and process memory. Cache hits count downstream blocks served without a fresh upstream fill. The operator records the signed order and dispatch independently of other buyers. Signature counters count signing operations on the instrumented endpoints and readers.
- Every operator used zero-price terms for the load comparison. The [credit scenarios](../../features/services/archive_trade.feature) check signed account statements separately. An intermediary starting with 10 credits ended with 11 after buying once for 3 and selling twice for 2. With one missing customer acknowledgment it ended with 9. The unused customer reservation cannot pay the upstream seller.
