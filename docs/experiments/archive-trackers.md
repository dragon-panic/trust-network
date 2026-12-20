# Archive tracking under load

A signed item can be readable at the IDS and every encrypted block can exist at X while a new buyer still cannot find a single supplier. A mirror starts with no records. Until X publishes the encrypted index there, Z cannot even name the first data block.

## Operating choices

Start with [tracking disabled](../applications/tn-node.md#run-a-local-tracker). Where the reader approves the hosting disclosure, use one preferred tracker and one admitted fallback. To tolerate the preferred tracker and the nearest fallback both shedding work, arrange admission at two fallbacks. A third costs another disclosure and another possible timeout.

Use individual hashes when adjacent addresses must stay private. If a reader approves a group, start with **32 exact positions** for short seeks. Use 64 for sequential access when twice as many neighboring addresses are acceptable. When the reader explicitly allows linkage across the entire ciphertext stream and mixed partial and complete sellers are common, use **32 ranges with completeness**. These choices apply to data only. Keep every encrypted index page individually discoverable.

Use the default **60-second lease** for quiet holdings that can tolerate a gap of roughly 40 seconds plus processing time. Use 12 seconds for an opening where a gap around eight seconds is preferable to the cheaper renewal schedule. A supplier does no idle failover polling. If an outage begins just after a renewal, the supplier learns about it on the next one. No renewal scheme here promises immediate availability.

## Reproduce the trials

Run from the repository root after [installing the offline launcher](../../tests/sandbox/README.md). The [IPC driver](../../experiments/storage/archive-trackers.py) launches the [distribution fixture](../../experiments/storage/archive_distribution.rs) with release builds, independent operator homes and one fresh [outside SDK process](../../tests/architecture/consumer/src/main.rs) per reader. The [recovery scenarios](../../tests/acceptance/archive_trackers.rs) run in the test profile. Keep those times separate.

```sh
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" spec features/services/archive_trackers.feature
"$ipc" experiment experiments/storage/archive-groups.py experiments/storage/archive-distribution.py
"$ipc" experiment experiments/storage/archive-trackers.py > /tmp/tracker-run.log
python3 -B experiments/storage/archive-tracker-report.py /tmp/tracker-run.log --raw > /tmp/tracker-run.json
python3 -B experiments/storage/archive-tracker-report.py /tmp/tracker-run.json
python3 -B experiments/storage/archive-masks.py > /tmp/masks.json
```

The [signed-frame replay](../../experiments/storage/archive-masks.py) uses Python and system libsodium. It fixes the keys, offers and holdings and has no sockets or clock. Its [raw counts](../../experiments/storage/archive-mask-measurements.json) separate changes in record layout from variation in process scheduling.

## Which eight bytes help a buyer?

One seller has positions 0, 64, 128 and so on. Another holds all 4,096. Both light up every presence bit at either width. Try the sparse seller first on ties and request the first 256 blocks. Count a stock check when quoting and another before purchase. No buyer accepts a bit as delivery evidence.

| Description | Live records including index | Initial publication B | Data lookup B | Coarse misses | Stock queries | Opening coordination B | Idle B/h |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Supplier only | 68 | 155,380 | 3,130 | 252 | 1,016 | 1,161,639 | 15,182,521 |
| Single 32 | 68 | 155,932 | 3,677 | 252 | 1,016 | 1,195,262 | 15,238,273 |
| Double 32 | 68 | 156,081 | 3,837 | 0 | 512 | 948,483 | 15,253,339 |
| Single 64 | 68 | 156,025 | 3,777 | 252 | 1,016 | 1,195,456 | 15,247,661 |
| Double 64 | 68 | 156,253 | 4,011 | 0 | 512 | 948,836 | 15,270,739 |
| Exact 32 | 258 | 494,999 | 20,857 | 0 | 512 | 1,306,680 | 48,614,225 |
| Exact 64 | 194 | 384,377 | 13,239 | 0 | 512 | 1,185,912 | 37,806,270 |
| Individual hashes | 4,226 | 9,731,300 | 643,578 | 0 | 512 | 11,130,965 | 960,114,344 |

Opening coordination adds one initial publication for each record, lookup of three index pages, data lookups, descriptions and data stock exchanges. At one opening an hour, add the entire idle column. At ten, divide that column and the initial publication by ten for an hour starting cold. The sizes use compact signed JSON and service frames with a length, nonce and authentication tag. They omit circuit setup, IRS calls, the common index purchases and payload delivery. The IPC measurements below include these costs. Supplier-only is a comparison with a list of candidates and no data hints.

The ordering here isolates the information in the masks. The live operator also uses recent successful dispatches and speed to break ties. A buyer already favoring the complete seller can avoid the same misses without completeness. A different inventory reverses the result. Give the first seller only positions 0, 128, 256 and so on, the second only positions 64, 192, 320 and so on. Ask for the second set. No 128-block range is complete. Single 64 avoids all 32 misses and reduces stock traffic from 124,368 to 93,010 bytes.

| Workload | Single 64 stock B | Double 32 stock B | Exact 64 stock B | Double 32 description B |
| --- | ---: | ---: | ---: | ---: |
| Four-block seek | 15,508 | 11,596 | 11,596 | 8,145 |
| Opening 256 | 990,210 | 743,130 | 743,130 | 32,516 |
| 64 scattered positions | 247,794 | 185,952 | 185,952 | 276,662 |
| One complete copy, full read | 11,958,574 | 11,958,574 | 11,958,574 | 520,802 |
| Eight openings, one rare tail, three requests | 8,814 | 8,814 | 8,814 | 24,418 |

A full position map contains 131,072 raw address bytes before journal encoding. The Archive commits the fragment with the first verified fill and refers to its digest on subsequent fills. It cannot infer a complete range from the positions it happens to know. In the eviction replay the full seller loses 1 and 64. Position 64 survives at the sparse seller. Position 1 has no source. The raw rows distinguish stale listings from coarse false positives.

A hypothetical direct bitmap for 32 or 64 queries, with perfect batching and a signed quote still required on hits, takes the single 64 opening from 990,210 stock bytes to 808,253 or 805,309. For double 32 it raises 743,130 to 775,935 or 774,463. It also reveals a batch to each supplier. Keep the existing stock calls.

## Renewal cost and gaps

Add 64 positions per sweep until full, then remove 64 per sweep. Single 32 changes 63 times, double 32 and both 64-range formats 127 times. All four need one final withdrawal. Exact groups of 32 need 128 publications and 128 withdrawals. Groups of 64 need 64 of each. Hashes need 4,096 of each. These counts exclude lease renewals, unchanged offers and the common index.

The scheduler subtracts one third of the lease and a deterministic offset based on the supplier and key. The [replay](../../experiments/storage/archive-mask-measurements.json) counts one hour after initial publication, using the original framed size for each renewal. It assumes one sweep per second and no transport delay. Each renewal requires a supplier signature. The last column compares the alternative of sending 16 live records per second starting at first failure. It assumes all keys select the same mirror.

| One full supplier | Lease s | Renewals/h | Idle B/h | First to last arrival s | Last with batches s |
| --- | ---: | ---: | ---: | ---: | ---: |
| One hash | 60 | 102 | 236,946 | 35 | 35 |
| Double 32 | 60 | 3,325 | 7,626,760 | 33–40 | 35 |
| Double 32 | 12 | 16,324 | 37,451,724 | 7–8 | 9 |
| Exact 32 | 60 | 15,795 | 29,942,354 | 33–40 | 43 |
| Exact 64 | 60 | 9,555 | 19,045,118 | 33–40 | 39 |
| Individual hashes | 60 | 407,380 | 937,221,932 | 33–40 | 291 |

A batch cannot detect an outage earlier for the idle one-hash seller. On one shared key, staggering 64 simultaneously started suppliers reduces first-cycle peak renewals from 64 to 12 per second. The [64-slot trial](../../experiments/storage/archive-popularity-measurements.json) admitted 64 issuers and refused the 65th. A buyer willing to read only two pages saw only 32 offers.

In the rare-tail replay at 60 seconds with double 32, the opening becomes visible at second 33, the root at 34 and the final required index page and sole tail at 35. Prepositioning just the root or just the rare position leaves the earliest full read at 35. The raw `cold` curves give the number of requested positions covered at each change and both selective-copy bounds. Ordinary supplier renewal suffices for this workload.

## What each operator handled

The [IPC observations](../../experiments/storage/archive-tracker-measurements.json) cover one local Directory, one preferred tracker and a zero-capacity primary with a working fallback. These runs use an admitted origin and free offers. Each Archive independently verifies every purchase. Operators agree on allowed callers and available work in advance. No tracker charges a credit. The [report reader](../../experiments/storage/archive-tracker-report.py) checks the byte and signature totals against the individual operators.

For the small recording, each of the four blocks, including the index, occupies 4,096 bytes. These are cold ciphertext waves with 32-position exact groups. The same process can reuse unexpired discovery results across waves. The shared Archive has already seen a one-reader wave before the ten-reader wave. Ten of the hundred separate Archives have already seen earlier readers. This explains the 180 lookups instead of 200. The Directory uses the same coalescing and cache rules.

| Readers | Archives | Directory B/read | Primary B/read | Busy primary and mirror B/read | Origin payload B for the wave |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 350,487 | 346,717 | 357,580 | 16,384 |
| 10 | 1 | 172,969 | 157,247 | 166,619 | 16,384 |
| 10 | 10 | 347,357 | 343,218 | 353,527 | 163,840 |
| 100 | 1 | 147,279 | 144,796 | 144,804 | 16,384 |
| 100 | 100 | 347,454 | 343,374 | 362,640 | 1,638,400 |

Count each framed byte once, at the server handling it. The network column includes IRS work and circuit admission. The tracker columns include refusals and probes. X is the sum of the serving Archives. The original supplier has already been seeded. In this 100-reader, 100-Archive wave each route made 800 stock requests.

| Route | IDS B | Network B | Directory or primary B | Mirror B | Supplier B | X B | Signatures |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Directory | 605,589 | 15,525,452 | 734,078 | 0 | 10,224,060 | 7,656,219 | 16,360 |
| Primary | 610,044 | 15,102,444 | 743,894 | 0 | 10,193,280 | 7,687,727 | 16,100 |
| Cascade | 611,264 | 16,541,941 | 498,791 | 743,412 | 10,170,067 | 7,698,498 | 17,485 |

With a busy primary, 90 ordinary attempts and 83 health probes reached it. The mirror handled 180 lookups. A single breaker at each operator still means many probes from independent operators. One shared Archive saved much more origin and registry traffic than choosing between the two healthy discovery services. An operator agreeing to act as a mirror needs enough capacity for both lookups and incoming announcements.

### One reader and 65 data blocks

The reader verified 260,040 signed bytes after the seed left. The table gives two runs with the preferred tracker. Publication counts all tracker traffic in the seed window, including any intermediate masks. Read coordination counts tracker traffic while reading. Whole-read bytes include Archive, IDS and network frames. Some sweeps coincide with the read, especially when another build slows it down.

| Data format | Initial tracker B | Lookup calls | Read coordination B | Whole read B |
| --- | ---: | ---: | ---: | ---: |
| Hash | 276,861 / 276,071 | 66 / 66 | 288,533 / 288,415 | 5,748,230 / 5,789,682 |
| Exact 32 | 15,289 / 15,332 | 4 / 4 | 15,982 / 16,012 | 4,851,040 / 4,860,405 |
| Exact 64 | 11,587 / 11,726 | 3 / 3 | 12,182 / 12,157 | 4,837,970 / 4,843,137 |
| Single 32 | 8,082 / 8,162 | 2 / 2 | 8,457 / 8,494 | 4,825,566 / 4,851,657 |
| Double 32 | 20,613 / 22,543 | 2 / 3 | 15,901 / 19,895 | 4,859,758 / 4,872,522 |
| Single 64 | 8,183 / 8,028 | 2 / 2 | 8,556 / 8,387 | 4,828,979 / 4,804,515 |
| Double 64 | 8,229 / 8,219 | 2 / 2 | 15,982 / 8,580 | 4,848,590 / 4,814,786 |

The first series began each wave after an acknowledgment for each key. A separate repeat exposed a race. Acknowledging the first partial mask left a position undiscoverable during a read. Retrying the whole read produced extra downstream dispatches and failed the evidence check. The complete-stock fixture now waits for every advertised position. The outage trial deliberately starts before coverage arrives.

### Repeated load and latency

The [second series](../../experiments/storage/archive-tracker-repeat.json) has another 272 observations and records opening latency and queue peaks. The two double 32 seed windows consumed 8,166 and 8,171 tracker bytes. Each read took two lookups. Across all formats and sizes, one small shared cascade reader retried in the first series and none retried in the second. Both series found zero duplicate upstream purchases. Each signed dispatch is checked against the seller, buyer, order and block.

For 100 readers with exact groups of 32, times below are milliseconds. Opening includes fresh collection resolution and the authorized IDS item reply. First output follows block authentication and decryption. Only completion verifies the entire signed item. Each percentile is taken across the 100 independent processes, with the successful retry time used for a retried reader. Batch time in the raw data covers the initial wave. Builds ran concurrently on this host. The latency spread matters more than a small difference in rank.

| Route | Archives | Completion p95, run 1 | Completion p95, run 2 | Fresh open p95, run 2 | First output median, run 2 | Peak waiting at X, run 2 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Directory | 1 | 788 | 1,144 | 390 | 1,065 | 88 |
| Primary | 1 | 2,081 | 925 | 301 | 847 | 86 |
| Cascade | 1 | 970 | 1,238 | 428 | 1,178 | 83 |
| Directory | 100 | 1,802 | 2,098 | 295 | 2,019 | 0 |
| Primary | 100 | 2,702 | 1,999 | 264 | 1,951 | 0 |
| Cascade | 100 | 2,303 | 3,346 | 509 | 3,261 | 0 |

The shared operator admitted eight concurrent upstream tasks. In the separate-Archive cascade the primary deliberately refused work throughout the 3.363-second second wave. It saw 90 ordinary attempts and ten probes. The mirror peaked at two active calls against capacity 32. Trackers have no waiting queue. No result here estimates the throughput of a saturated last mirror. This trial tests shedding and recovery, with no peer replication or tracker billing.

## Recovery on local IPC

The [scenario](../../features/services/archive_trackers.feature) stops the original supplier and removes Jo's wallet. Z has an empty cache, no preset seller and no decryption key. Its first attempt through the empty mirror fails with the actual index hash. X alone renews. The observer reads the trackers' local journals without generating requests. The next outside process must accept the exact pinned revision, authenticate and decrypt the index and reproduce the entire signed payload. Time starts when the primary begins shedding work. The workspace rows come from running the same feature alongside the rest of the offline suite. The root and mask times are observations of live records at 100 ms polling intervals plus local journal access.

| Reader and route | First offer s | Index s | All data positions s | Verified s | Calls to primary | Calls to first busy mirror |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Owner, one mirror, exact 32 | 5.183 | 5.183 | 7.388 | 11.232 | 4 | — |
| Owner, two mirrors, exact 32 | 5.396 | 5.396 | 8.503 | 12.516 | 3 | 3 |
| Owner, two mirrors, double 32 | 5.397 | 5.397 | 7.502 | 11.428 | 4 | 3 |
| Lee, one mirror, exact 32 | 3.155 | 3.155 | 7.465 | 11.089 | 4 | — |
| Lee, two mirrors, exact 32 | 5.332 | 5.332 | 7.437 | 11.374 | 4 | 3 |
| Lee, two mirrors, double 32 | 5.290 | 5.290 | 7.495 | 11.376 | 4 | 3 |
| Lee, workspace, one mirror, exact 32 | 5.246 | 5.246 | 7.453 | 11.138 | 4 | — |
| Lee, workspace, two mirrors, exact 32 | 3.352 | 3.352 | 8.669 | 12.356 | 4 | 4 |
| Lee, workspace, two mirrors, double 32 | 4.359 | 4.359 | 7.667 | 11.307 | 4 | 4 |

The [recovery observations](../../experiments/storage/archive-tracker-recovery.json) include both the owner as a new outside process and Lee with a separate credential. The scenario gives Lee access to the network, the assigned IDS and Z. Lee has no permission to connect to X, the original supplier or any tracker. In the raw counts A is the primary, B the nearer fallback and D the serving mirror. Subtract `a_baseline` from cumulative primary calls to exclude preparation.

X uses a 12-second lease and the trackers signal four-second cooldowns. The one-mirror run counts the operator's initial health call. Its signed reply travels with the item and Z skips the primary lookup. In the two-mirror runs each busy tier sees a lookup, an announcement and only health probes after that. Each signed cooldown admits at most one observation per operator. The [controlled-clock test](../../tools/tn-node/src/breaker.rs) submits 100 attempts at the same deadline, admits one probe, reopens on failure and, after success, admits 1, 2, 4, 8 and 16 requests in successive seconds under constant demand.

The exact group run restores the first fallback before the primary. The linked run restores the primary first. A restarted tracker can still have valid records from before the outage. The [recovery check](../../tests/acceptance/archive_trackers/renewal.rs) waits for each of X's keys to advance beyond its revision on the previously serving tracker. The [boundary check](../../features/services/archive_boundaries.feature) covers overlapping leases, partial renewal and the exact expiry second. The [supplier scenarios](../../features/services/tracker_time.feature) drive real publication cycles under a controlled clock. See the [timing and process comparison](offline-tests.md#controlled-tracker-time). After X repopulates the primary both fallback counters must stay flat for 13 seconds and their old leases must expire.

A warm Z still serves after every tracker and X stop. A fresh read fails when the assigned IDS stops. In the partition trial a denial produced zero extra lookups. After admission, Z consulted its additional empty peer twice before finding X. The serving mirror made two predecessor probes and stayed idle through the next cooldown.

A single quiet hash with a four-second lease used 12,672 tracker bytes for three acknowledged renewals over 8.368 seconds. There were no fallback requests. With the primary shedding immediately after the third renewal, X detected overload and obtained an acknowledgment from the mirror in 3.253 seconds with one primary attempt. The repeat took 3.147 seconds after three renewals using 12,566 bytes. An unanswered write requires a different test. The [publisher journal tests](../../tools/tn-node/src/listings.rs) lose acknowledgments after acceptance, reopen the supplier, retry identical signed bytes and check that eviction and replay cannot restore either copy.
