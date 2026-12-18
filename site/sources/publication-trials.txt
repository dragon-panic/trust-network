# What a publication costs per reader

One hundred readers opened a grower's home and selected the same recording. With one shared Directory, two cold lookups reached each origin. With a different cold Directory for every reader, each origin received 200 lookups. A second poll through the shared Directory sent **zero bytes to either origin**. Downloading the recording still sent about 2.24 MB to and from the Archive and 657 kB to and from the network authority.

## Reproduce the trial

Run the [offline launcher](../../tests/sandbox/README.md) from the repository root.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/publications/load.py
```

The [supervisor](../../experiments/publications/load.py) emits one JSON row per run. Each [reader](../../experiments/publications/participant.rs) has a fresh wallet, working directory and process. There are no simulated readers. Each run uses a new network with one IRS, one IDS, one zero-price Archive, a 1,000-byte synthetic recording and a one-entry inline journal at home. Readers start with the network attachment, the grower's identity and their delivery and Directory choices. The recording has two encrypted objects totaling 4,140 bytes. Random identities and encryption change exact wire sizes. This measures discovery and the cost of small transfers. It does not predict video throughput.

The publisher verifies stock and exits before the first reader arrives. Push seeds both proofs at one Directory. Shared and independent start with empty mirror caches. Direct contacts both authorities without a Directory. Registration and admission approvals are scripted. Each reader opens its Directory and Archive circuits before the discovery barrier. Direct readers open only the Archive circuit in advance. A cold read verifies both selections. A warm poll checks only home. Readers then buy the recording. For mirrored paths the supervisor stops the IRS and IDS and repeats the poll on the same circuits. No new admission is possible during that outage.

## Results

[Raw results](../../experiments/publications/load.json) include counters by stage, wall time and per-reader median, 95th percentile and last completion time in microseconds. Below, each latency triple gives those three times in milliseconds. Each cold origin count is the number of explicit public observations **at each** of the IRS and IDS. Authorizing a circuit and checking placement at the IDS also cost IRS calls.

| Readers | Route | Cold observations per origin | Cold ms | Warm ms |
| ---: | --- | ---: | ---: | ---: |
| 1 | Shared | 2 | 575 / 575 / 575 | 37 / 37 / 37 |
| 1 | Push | 0 | 71 / 71 / 71 | 40 / 40 / 40 |
| 1 | Independent | 2 | 584 / 584 / 584 | 40 / 40 / 40 |
| 1 | Direct | 2 | 472 / 472 / 472 | 242 / 242 / 242 |
| 10 | Shared | 2 | 593 / 606 / 606 | 45 / 55 / 55 |
| 10 | Push | 0 | 91 / 108 / 108 | 46 / 59 / 59 |
| 10 | Independent | 20 | 747 / 787 / 787 | 44 / 60 / 60 |
| 10 | Direct | 20 | 581 / 671 / 671 | 290 / 323 / 323 |
| 100 | Shared | 2 | 1,145 / 1,198 / 1,206 | 300 / 355 / 360 |
| 100 | Push | 0 | 625 / 721 / 732 | 293 / 353 / 372 |
| 100 | Independent | 200 | 5,848 / 6,161 / 6,234 | 318 / 365 / 368 |
| 100 | Direct | 200 | 5,044 / 5,365 / 5,402 | 2,563 / 2,813 / 2,830 |

All cold readers received one introduction. No repeat poll produced an alert, including the offline polls. No reader accepted an expired observation. The reader limit was 240 seconds and the issuer limit 300 seconds. The [admission window](../decisions/0048-public-query-admission.md) was 60 seconds. These short waves fit inside both windows. Independent operators pay separately to refill their caches. A single direct visitor saved a Directory hop.

| 100 readers | IRS bytes at circuit setup | Cold IRS bytes | Cold IDS bytes | Cold Directory bytes | Delivery Archive bytes | Delivery IRS bytes |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Shared | 823,222 | 18,245 | 21,200 | 1,615,724 | 2,239,002 | 656,788 |
| Push | 822,772 | 0 | 0 | 1,617,624 | 2,236,361 | 656,256 |
| Independent | 818,059 | 1,812,884 | 2,124,424 | 1,625,559 | 2,239,822 | 651,525 |
| Direct | 408,402 | 1,804,565 | 2,112,316 | 0 | 2,232,968 | 652,828 |

For 100 readers, release, attachment, circuits, discovery, one repeat poll and payload delivery together cost 7,485,140 measured bytes through one shared Directory, 7,456,362 with push, 12,492,624 through independent mirrors and 10,093,973 with direct polling. These totals exclude the additional outage poll. The 100 independent cold reads and the 100 direct cold reads each required 2,000 signatures. The payload stage required 800 signatures in every route.

Count framed bytes once on each service's side. Sum the service columns within a stage for total measured traffic. The publisher paid for 16,456 Directory bytes at push time in the 100-reader run. Shared demand filled both keys once, with 20 signatures, four admission checks and two additional private IRS lookups. A direct warm poll by 100 readers consumed 902,808 IRS bytes. The Directory sees each lookup key and reader. During a shared fill the IDS sees the Directory operator. The Archive sees its own buyers and requested hashes. Free storage and delivery quotes make fees zero here. Bootstrap, storage, signing and bandwidth still require work.

The [baseline](../../experiments/publications/baseline.json) repeats signature verification while holding a lock for every cache hit. Its 100-reader shared warm 95th percentile was 2,813 ms. Verifying immutable evidence on admission and checking the deadline at each hit reduced that figure to 355 ms in this run. Each reader still verifies its own answer. These are single runs on local IPC. A thousand independent installations would require thousands of simultaneous processes and threads. The separate [audience experiment](merkle-archives.md#reconcile-a-thousand-readers) simulates that larger population.

See the [public mirror scenario](../../features/services/public_mirrors.feature) for rotation, forged evidence, suspension, replay and offline verification, the [publication move](../../features/network/public_placement.feature) for a verified cutoff and [collection exit](../../features/network/collection_exit.feature) for an uncertain cutoff.

## A hundred readers return together

Run `"$HOME/.local/bin/tn-ipc-test" experiment experiments/publications/expiry.py` to repeat the [expiry trial](../../experiments/publications/expiry.py). The readers let five seconds pass, then require home observations no more than four seconds old. The issuer windows still allow the previous observation. The same 100 processes poll again on their established circuits.

| Directories | Origin refreshes per authority | IRS bytes | IDS bytes | Cache hits | Discovery ms (median / p95 / last) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 9,048 | 11,156 | 99 | 591 / 672 / 688 |
| 2 | 2 | 18,122 | 22,259 | 98 | 670 / 734 / 747 |

In [both runs](../../experiments/publications/expiry.json) the immediate repeat had 100 hits, zero origin bytes and zero new entries. The refresh count follows the number of active operators and expired keys. An operator with no interested reader has no timer to renew. The [breaker tests](../../services/record-directory/src/breaker.rs) use a controlled clock and two independent operators. A signed first refusal prevents retries. Each operator admits one probe when each authority returns, in either recovery order. Those probe counts come from tests, separate from the live timings.

## A quiet journal

At five-minute intervals a publisher renewing each listing continuously would need 288 updates per day per key and mirror. A durable seed costs one initial write and a refresh on demand when the proof expires. A continuously busy journal can still require 288 fresh observations from each authority per day at each mirror, more with a stricter reader limit. A [signed test](../../src/publications/tests.rs) advances the clock by a day and a second. The old observation expires, a fresh bundle for the same publication produces no alert, and a signed fork at the same sequence fails.
