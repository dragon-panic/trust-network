# Buying a recording by hash

A release build on local Linux pipes reconstructed the same 33,554,432 bytes from a full supplier, competing partial suppliers and local verified ciphertext. The encrypted inventory contained 129 data blocks and one index block of 256 KiB each. The publisher was offline during retrieval. The [driver](../../experiments/storage/cas-paid-swarm.py) checks the reconstructed digest and reconciles postings. Run from the repository root with the [offline launcher](../../tests/sandbox/README.md).

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/measure-market.py
"$HOME/.local/bin/tn-ipc-test" experiment experiments/storage/cas-discovery.py
```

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
