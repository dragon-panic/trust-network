# Two applications compete for one budget

The game asks to drop its picture cache. The editor still has to wait. The host can lend those bytes when it has the buffer back. A promise to free 256 MiB and an observed return of 128 MiB leave two different amounts available for the next scene.

Run the [eleven allocator checks](../../crates/trust-app-runtime/src/resources/tests.rs) from the checkout root.

```sh
cargo test --locked --offline -p trust-app-runtime --lib resources
```

The checks supply the clock, pressure readings and resource counts. Compare the [restricted workers](runtime-resources.md) for actual scheduling and memory measurements and the [shared media trial](graphical-applications.md#give-the-editor-the-map-texture) for physical reuse of one image buffer.

## Who gets the next turn?

The [allocator](../../crates/trust-app-runtime/src/resources/mod.rs) takes the smallest of the installation, participant and device budgets in each dimension. It sets aside the host reserve first. The editor and game each have a floor of 20 ms of CPU time per interval. Both can use up to 100 ms. The participant gives the editor twice the weight of the game.

| Demand | Available CPU | Editor grant | Game grant | Missed eligible floors |
| --- | ---: | ---: | ---: | ---: |
| Both busy | 100 ms | 60 ms | 40 ms | 0 |
| Ten game workers, one editor | 100 ms | 60 ms | 40 ms | 0 |
| Game paused for a full interval | 100 ms | 100 ms | 0 | 0 |
| Both busy again | 100 ms | 60 ms | 40 ms | 0 |
| Supply cut | 30 ms | 15 ms | 15 ms | 10 ms |

The [scheduler](../../crates/trust-app-runtime/src/resources/schedule.rs) serves eligible floors first. When those exceed supply it shares what remains equally among unmet floors. Otherwise the editor receives two thirds of the 60 ms surplus. A capped caller leaves more for the others. Whole units left over from rounding go in admission order with a rotating start. Each of the ten workers consumes 4 ms against one game allocation. A restarted worker inherits the release's consumption for the interval. Pausing after those ten turns lends no more CPU until the next interval.

## When can the host say yes?

The host tries up to sixteen agreed modes in order. It takes one exclusive turn to check every minimum, counting both committed floors and any larger holds. Two threads racing for the last reservation got one grant. A request short one job slot held back no memory. A pressure cut can leave a shortage against existing reservations. New reservations then wait. A lower device reading takes effect immediately. Raising capacity takes two consecutive samples.

- A parent identifies the release, instance, persona and context. The host checks that identity and the lease generation before applying a reply. Helpers and windows charge the same parent. Another active lease for that release is refused. The host limits demand changes and renewals together to eight attempts per release per interval. Only the host can change the weight.
- A lease expiring with outstanding buffers stops accepting work. The bytes stay occupied until the host retires the owner. Repeating a release has no effect. A fresh admission of the same release gets a different handle.
- With 768 MiB available, the game uses 192 MiB for its world and 256 MiB for pictures. The editor needs 512 MiB or can accept 448 MiB. Returning 128 MiB admits only the smaller mode. The [scaled replay](../../experiments/graphics/pool.md) checks what happens to the selection and the picture during actual reuse.

The combined pressure check fills the guest CPU and pipe allowances while reducing available memory. A cancellation passes the host's input check, but cannot activate a new Save. The host retires the unresponsive game and observes a return from the editor. A fresh activation passes the Save proposal check. Provider acceptance is a separate step.

## What survives a restart?

The pool checks each charge as a unit. One exhausted dimension refuses the whole charge. Scheduled CPU microseconds, pixels, rendered audio microseconds and network bytes reset each interval. Held memory, storage and in-flight bytes and active jobs persist until returned. A measured CPU overrun remains visible for the interval. The [desktop](../decisions/0104-desktop-budgets.md) uses CPU pacing and worker slots. Its operating system, pipe and fuel bounds stay in force.

The [quota trials](../../crates/trust-app-runtime/src/resources/quotas.rs) exercise two other accounting boundaries.

- Six ten-byte blocks fill a 60-byte store. Two owners pin the same block, which is also a cache entry. Each sees ten logical pinned bytes. Only the unprotected scratch and cache blocks qualify for eviction. The host needs a fresh inventory showing their removal before granting 20 bytes. The pin, draft, confirmed save and pending evidence remain. The [installation cache](../../crates/trust-local-storage/src/cache.rs) enforces its own quota and access checks.
- A transfer can use 10 bytes per interval, borrow a burst of five and consume 28 in total. A paid background job needs separate delivery, background and spending approval. The test commits 15 bytes, restores the serialized debit, then permits 10 and finally three. A job still in flight occupies its slot. A failed commit leaves the request undispatched. The test uses an in-memory journal. A live adapter would need durable, exclusive accounting and reconciliation at the original provider before retrying a disputed operation.

These are local accounting trials. They supply no machine-wide reservation, permission to contact a service or guarantee of provider throughput.

A [second test](../../runtime/tn-app/src/desktop/capacity/tests.rs) takes an exclusive lock and commits the debit to encrypted private storage. It reopens that scope with a new pool on every call. After 10 bytes the same interval refuses another byte. The next interval permits the remaining two. A later interval cannot replenish the 12-byte total. This exercises recovery of local accounting without sending a request.

## What runs on the desktop?

The [desktop controller](../../runtime/tn-app/src/desktop/capacity.rs) serializes launches in the event loop. It counts Home, the current worker and workers behind other pages. It checks for room before loading a private draft. The worker's owner kills and waits for its child on drop. The controller reconciles the live owners before the next allocation. The one local playback session names its page and context. Decoder and display CPU remain outside the worker CPU figures.

The [restricted runs](runtime-resources.md#wait-for-an-editor-turn) put Notes near 17 MiB resident with about 55 ms of quiet startup and under 200 µs for a normal quiet exchange. We chose a planning estimate of 32 MiB per additional worker, 64 MiB left for host work and other needs, and a 1 ms first share per active release. Automatic allows ten workers and 80 ms per 100 ms interval. This leaves room for a cold launch on the measured desktop. Economical fits Home, a caller and an editor. Performance can fill the page stack. The CPU target never exceeds 90 ms, leaving at least 10 ms outside guest scheduling. These are local policy choices. Linux schedules the actual processes.

The host samples available memory and battery on demand at most once a second. A rising device limit takes two samples to apply. Available memory can be a system-wide estimate. The host cannot infer container limits or actual future resident growth from it. It measures Linux scheduling counters across a call and attributes the turn to the interval in which it started. If counters go missing, wall time supplies an estimate. Replies can exceed the target. The independent worker, message and execution limits remain in force.

The [desktop regression](../../tests/application-runtime/resources.py) held Home and Notes open in two processes. Only the first desktop refused Quill at two workers. Raising that limit admitted Quill. Reducing it again left the original Notes page intact. With two workers against a limit of one, a 20 ms CPU target and both desktops pinned to one processor, we delayed reading a review larger than the 4 KiB pipe. The other editor took 64 turns. After draining the review the participant could cancel, reject a stale answer and save on a fresh approval. The test drains the stalled display. An unresponsive display cannot take keyboard input while it remains stopped.

The [compatibility comparison](../../tests/architecture/compat/compare.py) ran the same twelve signed cases on Automatic and Economical. All outcomes, reads, writes and returned references agreed with the independent host, including the read-only editor and an unsupported required feature. The [installed release test](../../tests/application-runtime/releases.py) also denied Letter a worker before its private draft appeared. Restoring Automatic reopened the same draft.

The [separate native build](../../tests/architecture/separate_builds.py) installed an empty desktop from a source tree without experiments, application packages or the starter list. On a separate text installation with starter applications, opening Notes from Sidebar showed two of ten workers in use under Automatic.
