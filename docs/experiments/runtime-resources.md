# When Notes and the valley compete

The editor spent almost the same CPU time on its work before and after the game started drawing. On one logical CPU, **wall time more than doubled**. The editor was often ready to run while something else had the processor. A display showing CPU time alone would have given Mira little reason to pause the game.

The [trial](../../experiments/resources/) ran on 25 December 2026 on an AMD Ryzen AI 7 350, Linux x86-64, Python 3.14.8, Rust 1.99.1 and Rust 1.89.0 for the guest build. Compare the [ordinary desktop](../../experiments/resources/quiet.json) and [one logical CPU](../../experiments/resources/one-cpu.json). Each is one replay. Process startup includes confinement, admission, compilation and a first instantiation with the file cache uncontrolled. These are workload measurements before desktop scheduling.

## Wait for an editor turn

Unchanged signed Notes listed one item and accepted 256 edits. Every 32nd edit led to a Save request and a scripted cancellation. All eight kept the draft. A second process drove [the valley](graphical-applications.md#the-restricted-worker) as fast as it could, checking state, command and picture digests. Six pictures finished during the editor's 275 calls in each competing run.

| Stock Notes | Ordinary, alone | Ordinary, competing | One CPU, alone | One CPU, competing |
| --- | ---: | ---: | ---: | ---: |
| Startup, ms | 55.69 | 54.04 | 75.87 | 163.76 |
| Elapsed after startup, ms | 8.60 | 9.41 | 12.25 | 25.92 |
| Worker CPU after startup, ms | 4.81 | 5.01 | 6.65 | 6.42 |
| Worker runnable wait after startup, ms | 0.00 | 0.002 | 0.87 | 10.72 |
| Longest worker exchange, µs | 199 | 157 | 277 | 1,697 |
| Longest cancellation, µs | 35 | 73 | 46 | 315 |
| Peak resident, KiB | 17,364 | 17,356 | 17,360 | 17,008 |
| Peak mapped, KiB | 39,816 | 37,740 | 39,812 | 37,648 |

The ordinary timing copy spent 52.62 ms compiling and checking Notes. Across the 267 calls excluding cancellations, median instantiation took 4.63 µs, Wasm plus lowering and lifting 3.75 µs and worker JSON encoding 1.70 µs. No imports ran. On the ordinary competing run, the stock Valley worker sent 41,307 bytes per reply. The software display took a median 170 µs to paint and the driver took 256 µs to request and receive 1,440,000 RGBA bytes. Each pipe allowed a single outstanding exchange. Byte totals cover payloads crossing the pipes. Internal copies, a separate kernel wait time, GTK presentation, scanout and human reaction time were not observed. See the [field guide](../../experiments/resources/#read-the-trace).

## Which data need to stay live?

The [tile fixture](../../experiments/resources/tiles.rs) uses a cheap repeating pattern and three sparse edits. Each method keeps a 28-byte checkpoint. The host can send a 4 KiB page to a fresh instance, the guest can regenerate one from the checkpoint, or a [test-only worker](../../experiments/resources/resident.patch) can keep the whole array in one instance. Each call has its own fuel and time limits. Every successful scan agreed with the independent page sums.

| Live bytes | Regenerate, ms | Host pages, ms | Resident, ms | Regenerate, one CPU, ms | Host pages, one CPU, ms | Resident, one CPU, ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 28 | 0.037 | 0.044 | 0.025 | 0.087 | 0.080 | 0.040 |
| 16,384 | 0.170 | 0.588 | 0.085 | 0.248 | 0.866 | 0.125 |
| 16,385 | 0.167 | 0.589 | 0.119 | 0.269 | 0.916 | 0.156 |
| 1 MiB | 7.70 | 40.56 | 4.30 | 11.14 | 49.74 | 6.04 |
| 8 MiB | 64.37 | 302.31 | 35.43 | 85.98 | 392.55 | 51.44 |
| 16 MiB | 115.12 | 592.03 | refused | 167.75 | 790.32 | refused |

Each cell gives wall time for a **full scan** after population and edits. A 16 MiB scan takes 4,096 exchanges. The ordinary 8 MiB case took 0.33 ms for all three edits by regeneration, 1.09 ms with host pages and 0.08 ms resident. Population added 1.82 ms for host pages and 41.81 ms resident. The first resident scan plus population cost more than regenerating once. Repeated scans could earn that cost back. The resident worker peaked at 25,656 KiB RSS against 17,556 KiB for regeneration. Its first failed size in the sweep was 16 MiB. The pipe closed on the first turn reserving the array. The guest also needs stack and allocator space within its 16 MiB linear memory limit. A 500 MiB resident guest would exceed even the worker's 256 MiB address-space ceiling.

The 8 MiB host page scan sent 30,170,866 request bytes. The Python driver spent 155 ms encoding requests and the worker 66 ms parsing them, against 11 ms executing and lifting. Regeneration needed 220,913 request bytes. Test bounded binary transport before making residency a requirement for data that cannot be regenerated cheaply. The trial supplies no estimate for a costly terrain generator or a world with millions of edits.

## What survives a failure?

The [ordinary baseline](../../experiments/graphics/results/restricted.json) and its [one-CPU repeat](../../experiments/graphics/results/restricted-one-cpu.json) used the same stock worker digest. The two workers consumed no measured CPU during a 100 ms review wait. The state boundary accepted 16,384 bytes and closed on 16,385. A non-yielding component lost its worker. A stopped reader in the new trial and a stopped responder in the baseline each cost about the full 250 ms deadline.

The baseline lost its busy worker after 123,857 replies and 9.94 measured CPU seconds. A replacement produced the identical reply and aggregate usage reached 10.10 seconds. The process limit starts over. Keep consumption with the parent allocation and include compilation. Separately, killing Notes during review left a draft of a change to item 11. On reopening, the next Save proposed a new note with the same text and no previous reference. The driver sent no save to a provider. The [desktop budget decision](../decisions/0104-desktop-budgets.md) keeps scheduling local and retains the per-turn interface and independent deadlines.
