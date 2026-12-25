# Measure competing workers and live data

Use a disposable checkout on Linux x86-64. Follow the [restricted graphics setup](../graphics/restricted/#reproduce-the-comparison) through building the application programs, software renderer and Valley workload. Keep its two runs for the review, idle, sustained demand and fault baselines. The commands below add a [synthetic tile component](tiles.rs) and two timing builds. They use the same pinned guest compiler, system host compiler, test signing key and offline dependencies.

Run from the checkout root with assertions enabled. Choose an eligible CPU for the last command. Keep the machine otherwise quiet.

```sh
r=experiments/resources
PATH="$PWD/target/tn-rust-1.89/toolchain/bin:$PATH" python3 -B "$r/prepare.py"
sh "$r/workers.sh"
python3 -B "$r/measure.py" > target/graphics/resources.json
taskset -c 1 python3 -B "$r/measure.py" > target/graphics/resources-one-cpu.json
```

The [driver](measure.py) uses anonymous pipes and disposable copies. It checks the package digests, process policy markers and results. Only run with the reviewed fixtures. Do not install the test components, public key, inventory or timing binaries. The [build](workers.sh) reuses the graphics observer target directory. Finish it before starting either comparison.

## Read the trace

The [ordinary](quiet.json) and [one CPU](one-cpu.json) runs give nanoseconds and bytes unless the field specifies KiB. See [interpretation and limits](../../docs/experiments/runtime-resources.md).

- In `contention`, the stock signed Notes workload opens the editor, lists one synthetic item, edits 256 times and cancels eight save proposals. The competitor uses an independent driver, stock Valley worker and software renderer. It repeats the last event from a fixed checkpoint until the editor ends. Each result must match the recorded world, batch and picture. `competing_frames` counts pictures verified while the editor is taking turns, excluding editor startup. The competitor totals also include the time spent waiting for the editor to launch. There is at most one outstanding request per pipe.
- `active` gives Linux scheduled and runnable wait time for the single worker thread between readiness and the last reply. The top-level CPU figure for a worker also includes startup. Display CPU uses its main thread. The drivers use the process clock within a trace and the Linux scheduling counter for the overall driver report. The overall peak includes measurement buffers and binary digests. RSS and mapped peaks may occur at different times.
- `write_ns` includes flushing. `wait_and_read_ns` includes worker processing and receipt. Together these make up `round_trip_ns`. The [observer](../graphics/restricted/timing.patch) adds elapsed times inside the worker. Subtracting them from the round trip leaves `pipe_and_other_ns`. Scheduling, cleanup and measurement overhead remain in that figure. The resident build resets fuel in the interval labelled `instantiate_ns`. All components are import-free. `call_and_lift_ns` includes the Wasm call and canonical ABI conversions. Host-call fuel limits result lifting.
- Byte counts are logical payload copies across each pipe. To count framing add eight bytes per worker turn, plus forty per timed turn. For the display add a four-byte length, one acknowledgement, two one-byte signals and sixteen timing bytes per picture. No instrumentation counts internal allocator copies or kernel buffers. `longest_ns` measures the slowest complete worker exchange. `longest_with_display_ns` adds the matching display exchange and excludes hash checks.
- `loss` kills a worker during review of a revision to a synthetic note. A new process opens the private draft, then receives a separate Save activation. The checks require intact text and no reference to the original item. No write is dispatched. `blocked` stops a worker before writing an 81,939-byte request to a 4 KiB pipe. The driver enforces the same 250 ms deadline as for reads.
- Every `worlds` case starts a new confined process. The two fresh-instance runs use the observer. The [resident copy](resident.patch) retains the initially checked instance and resets both fuel counters before every turn. It has the same Linux policy and Wasm memory limit. The checkpoint has seven little-endian words holding world size, page sum, three edit positions, pending edit and edit count. The paging adapter temporarily appends at most 4,096 bytes to the state field in transit. Only the checkpoint carries forward. The host keeps a bounded array for the page trial, copying back changed pages only. The other modes send no pages.
- The byte at position i starts at (73i + 42) modulo 256. Each run inverts the first, middle and last bytes in three turns and scans all pages. A fresh instance can regenerate one tile and reapply the recorded edits. The checks compare every page sum with an independent calculation. `wall_ns` includes host preparation and processing of pages, while `total_ns` sums the worker exchanges. The scan excludes checking sums and the initial population cost. The 16 MiB resident case must lose its worker on the first allocation.
