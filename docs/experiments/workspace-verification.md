# Workspace migration verification

The original modules and their new owners are mapped in the [migration guide](../architecture/migration.md). The [workspace decision](../decisions/0001-workspace.md) explains the boundary between reusable code, services and installation tools. These checks compare behavior across that boundary.

## Compatibility

The migration retained the versions of every external package in the original lockfile. A byte comparison against the source snapshot matched all 18 Gherkin files, the interoperability kit, the signed vectors and the original JSON and CSV measurements. Only the paths changed for the relocated fixtures.

The [compatibility script](../../tests/architecture/compatibility.sh) ran with the pre-migration release and the reorganized release in both directions. The first executable created an installation and shared 46,080 bytes. The second recovered the exact bytes and produced a signed receipt that the first accepted. A retry left status unchanged. Each run posted 90 credits and released 30. Command help matched for both executables and their operator, swarm and CAS groups.

On private copies of one original payment journal and two household custody journals, the two versions produced identical projection files and identical rebuild digests. Keeping the projection name independent of its current Rust module preserves the original checksum input.

## Architecture

The [metadata rules](../../tests/architecture/check.py) inspected all 43 packages. The SDK resolves to ten local packages including itself. It brings in no service implementations, persistence crate, lab, applications or test support. The [independent build check](../../tests/architecture/verify.sh) built the SDK, identity, payment, archive, tracking, swarm and all three applications in separate Cargo invocations. The [outside client](../../tests/architecture/consumer) called a real calculator subprocess. Mira received 42 and the observer received an explicit circuit refusal.

## Other experiments

These measurements are checks on output and accounting. Several drivers ran concurrently on the same Linux host. The timings do not establish a performance change from the earlier layout.

| Driver | Observation |
| --- | --- |
| [Archive interoperability](../../interop/experiment.py) | Twelve verified reads across Rust and Python SQLite hosts, fresh and reused circuits, three trials per combination. |
| [Content index](../../experiments/storage/cas-index.py) | SHA-256 matched for 32 MiB and 256 MiB. The larger read peaked at 6,276 KiB. |
| [Discovery](../../experiments/storage/cas-discovery.py) | Both runs confirmed nine blocks. Root leases used 27 presence queries and block leases used 11. |
| [Paid swarm](../../experiments/storage/cas-paid-swarm.feature) | Two or more households served concurrent requests. The 32 MiB output recovered without duplicate reads and the final balances matched. |
| [Indexed media](../../experiments/kerux/kerux-indexed-memory.py) | Both 32- and 256-segment plays matched their source hashes. The larger play peaked at 7,252 KiB. |
| [Archive screening](../../experiments/kerux/kerux-performance.feature) | With 80 ms of added round-trip delay, the ten-minute programme decoded 3,000 frames. First frame arrived at 0.573 seconds. The driver recorded zero stalls and four correct concurrent seeks. |
| [Archive history](../../experiments/kerux/kerux-history.py) | Median decision time was 165 microseconds over events 3–19 and 3,644 microseconds over events 271–287. Journal replay still has a cost. |
| [Batch costs](../../tools/trust-bench) and [season](../../experiments/network/season.py) | The batch driver generated its CSV across block sizes and positions. The funded season and near miss passed their original scenarios. |

The [reproduction guide](../architecture/workspace.md) includes the separate long-running inputs. The original experiment baselines remain in their own files.

## Purchase accounting

The [release cost driver](../../experiments/kerux/kerux-cost.py) ran 48 cold purchases of the same 32 MiB content, varying payment and custody history independently. Each verified read required 130 dispatches and posted 33,280 credits. The driver removed the projections and compared balances and signed spending statements against journal replay.

| Mode | Median events read | Median circuit openings | Median elapsed seconds |
| --- | ---: | ---: | ---: |
| Replay | 537,798 | 425 | 2.342 |
| Snapshot | 194,502 | 425 | 1.784 |
| Batch | 174,054 | 329 | 3.450 |

Batching removed 96 circuit openings at the median and still took longer in this run. The [individual observations and binary digest](../../experiments/kerux/workspace-cost-measurements.json) allow the counts to be checked independently of host load.

## Isolated organizer exit

The [unchanged exit feature](../../experiments/kerux/kerux-exit.feature) passed with the final release binaries. The [report](../../experiments/kerux/workspace-exit-measurements.json) records hashes, timing, faults and independently verified settlement for each attempt. Committed credits count the comparison's obligations across participants, including held retention. Jo's personal delivery cap covers only his own delivery.

| Case | Frames | Output bytes | Committed credits | Result |
| --- | ---: | ---: | ---: | --- |
| short | 1,000 | 20,942,636 | 24,812 | Complete |
| swarm-interrupted | 3,000 | 8,827,916 | 10,476 | Complete |
| swarm-healthy | 3,000 | 8,827,916 | 10,476 | Complete |
| single-interrupted | 1,050 | 3,145,052 | 4,076 | Prefix retained |
| single-healthy | 3,000 | 8,827,916 | 10,476 | Complete |

The short and interrupted swarm outputs matched their original source hashes. The interrupted paced viewer finished under the original 8,960-credit ceiling after losing the studio, the original catalog, a household and a payment reply. Nobody had to bring back a publisher wallet or intervene as administrator. Replaying the signed evidence found zero unpaid dispatches and zero repeated bytes in all five cases.

In the two scheduled paced conditions, the swarm finished twice and the single route once. The single route preserved the prefix when its only seller disappeared. The extra completion cost 6,400 additional committed credits across the two attempts. These are outcomes for one fault schedule.

The generated public evidence is available locally under `target/workspace-exit-evidence/<case>/` until Cargo artifacts are cleaned. Run `python3 experiments/kerux/kerux_verify.py target/workspace-exit-evidence/swarm-interrupted` to verify that case. The operator homes and wallets are excluded.
