# Where the offline test time goes

The [offline launcher](../../tests/sandbox/README.md) separates compilation from repeated tests. Use `workspace` to verify the sources and every Cargo test target. Use `spec` to run scenarios against one previously built set of programs.

## Local application checks

On 21 December 2026, a [single run](../../experiments/sandbox/applications.txt) of the default worker checks, installed desktop checks, service integrations and one two-installation invitation took **35.007 seconds**. The run used application build `a9fee1f2365e75a3`. Its 13 checks ran sequentially. The isolation probe took 21 ms, file verification 98 ms, setup 48 ms and teardown 10 ms. Each check includes any services it starts.

| Selection | Check time in the combined run | Scope |
| --- | ---: | --- |
| `apps` | 3.120 s | Signed guest behavior, scripted replies and package refusals |
| `apps installed` | 12.976 s | Six installation and desktop checks including all four Home and editor pairs |
| `apps integration` | 9.118 s | Notes, purchase and publication against local services |
| `apps story` | 9.605 s | Author and reader with independent vaults, a private recording and withdrawal |

With [the launcher and dependencies ready](../../tests/sandbox/README.md#check-local-applications), reproduce the selection from the repository root.

```sh
python3 -B tests/sandbox/build_spec.py --apps
log=$(mktemp)
"$HOME/.local/bin/tn-ipc-test" --timings apps contracts installed integration story 2>"$log"
python3 -B tests/sandbox/timings.py --limit 13 "$log"
```

A first application build took 150.2 s. The final acceptance harness edit took 9.0 s to prepare and an unchanged rebuild took 0.781 s with identical program IDs. Host compiler output occupied 2.9 GiB after several profile changes. Published application files occupied 204 MiB. The [installer](../../applications/tn-app/linux/install.py) and [application harness](../../tests/sandbox/applications.py) share the same package selection by digest.

Prebuilding alone left six installed checks at 74.0 s. Each launch reads and hashes the approved helper. Optimizing the hash dependencies in the IPC profile brought a repeat to 12.8 s while keeping the digest checks. On application build `07dbb2a0565068d0`, separate invocations including overhead took 3.302 s, 13.160 s, 9.392 s and 9.958 s respectively. The full four-pair service trial took 88.955 s, Files 58.763 s and offline playback 75.091 s. That playback workload is available as `apps offline-full`. The [shorter offline check](local-applications.md#offline-screening) took 7.894 s on build `a9fee1f2365e75a3`. These are individual measurements, some concurrent with other work. The earlier source runs below cover a larger workload.

## Offline tiers on the same executables

Build `5de43c9ccc491a05` includes the [node's Archive logic](../../tools/tn-node/src/lib.rs) in the acceptance harness. The nine programs and manifest occupy 159,371,264 bytes (152 MiB allocated), up 1.125 MiB from the preceding build. A preparation run concurrent with independent source verification took 68.055 seconds. Each subsequent selection ran the finished programs with new inputs. The build ID and digest checks appear in the timing records.

| Selection | Features | Scenarios | Steps | Guest wall time |
| --- | ---: | ---: | ---: | ---: |
| [Development](../../experiments/sandbox/development.txt) | 18 | 67 | 244 | 2.518 s median |
| [Integration](../../experiments/sandbox/integration.txt) | 33 | 162 | 635 | 21.440 s |
| [System](../../experiments/sandbox/system.txt) | 59 | 274 | 999 | 148.064 s |
| [Workspace from source](../../experiments/sandbox/source.txt) | 59 | 274 | 999 | 697.205 s |

The system run retained every one of the previous 269 scenarios. The five additions also run in development and integration. In the system run, real Archive trackers occupied one worker for 137.618 seconds. Introducing synthetic time broadens development coverage while preserving the real observation windows.

Five development runs took 2.521, 2.387, 2.518, 2.452 and 2.665 seconds with the longer features queued first. Earlier runs under heavier concurrent load took 5.072, 5.390, 4.101, 3.311 and 2.741 seconds. Both order and machine load varied. The five-second target is a development budget. The launcher imposes no deadline on the suite. Integration took 21.645 and 21.440 seconds.

After the other test jobs finished, five development runs took 1.929, 1.939, 1.950, 1.985 and 1.901 seconds. The [median run](../../experiments/sandbox/development-idle.txt) took 1.939 seconds. [Integration](../../experiments/sandbox/integration-idle.txt) took 18.498 seconds on the same build.

Independent workspace verification built fresh programs from the checkout. It ran all 274 scenarios and 999 steps, spending 593.866 seconds in acceptance tests. Cargo reported 118 other passing tests. The existing opt-in Merkle disk and timing experiment remained ignored.

## Shared reader build

On 20 December 2026 the [acceptance builder](../../tests/sandbox/build_spec.py) produced `e7557f65d1d15bff` in 69.260 seconds alongside source and network checks. Its ten executables and manifest occupy 169,021,440 allocated bytes under `target/debug/acceptance/` (`du -sB1`), an increase of 9,650,176 bytes over `5de43c9ccc491a05`. A separate baseline rebuild took 42.316 seconds, with the device feature passing in approximately 4.2 seconds including launcher overhead. The loads differed. The [four-path check](../../tests/netlab/README.md#read-a-note) uses the same prebuilt reader and a fresh installation on each path. Real IP trials run separately from development and integration.

Each [timed tier](../../tests/sandbox/README.md#measure-a-run) ran once with four workers. Development and integration ran separately from the virtual links. The system run overlapped network trials. The full six-scenario device feature took 4.741 seconds including launcher overhead, of which the [FIFO workload](virtual-links.md#measurements) took 1.323 seconds.

| Selection | Features | Scenarios | Steps | Guest wall time |
| --- | ---: | ---: | ---: | ---: |
| [Development](../../experiments/sandbox/development-transport.txt) | 18 | 67 | 244 | 1.860 s |
| [Integration](../../experiments/sandbox/integration-transport.txt) | 33 | 162 | 630 | 18.231 s |
| [System](../../experiments/sandbox/system-transport.txt) | 59 | 274 | 994 | 141.683 s |

All three runs retained every baseline scenario. The [device feature](../../features/network/devices.feature) delegates six steps to one shared trial in integration and system. To check scenario retention, select `development`, `integration` or `system` in this command.

```sh
tier=system
python3 -B tests/sandbox/timings.py --baseline "experiments/sandbox/$tier.txt" "experiments/sandbox/$tier-transport.txt"
```

The independent workspace run took 681.699 seconds, including 575.394 seconds in acceptance. All 274 scenarios and 994 steps passed across 59 features. Cargo reported 118 other passing tests and one ignored experiment. The shared note scenario took 5.006 seconds in this source build, including both the ordinary withdrawal and the omitted-withdrawal control. The prebuilt feature runs the ordinary case once.

A separate `tn-ipc-test --timings experiment experiments/network/lab/note_fifo.py` run with ordinary debug builds took 10.011 seconds for the positive FIFO trial alone. The control then left the grant active and the checker rejected the successful second read on the original circuit. The full command, including compilation, took 56.738 seconds. Use the [four-path runner](../../tests/netlab/README.md#read-a-note) for comparable times with the shared programs.

## Controlled tracker time

The [fixture](../../tests/acceptance/archive_trackers/clock.rs) uses stable participant IDs and fresh keys. The IDs determine which fallback is nearer for both records and when each renewal becomes due. The fixture advances every second of the [supplier loop](../../tools/tn-node/src/listings.rs). The transport applies the records to distinct directories, verifies signed overload notices and can lose an acknowledgment after a durable write. Every run starts with a new supplier journal.

| Supplier second | Expected observation |
| ---: | --- |
| 100 | The primary holds index and coverage revision 1, both expiring at 112. |
| 107, 108 | Two busy tiers send the supplier to the far mirror. Index and coverage revision 2 arrive separately. The primary still has revision 1. |
| 114, 116 | A health probe precedes the index renewal on the recovered tier. The coverage renewal arrives two seconds later. Both revisions must advance before declaring recovery. |
| 121, 124 | When the nearer fallback recovers first, the primary regains the index and coverage in that order. |
| Next 13 seconds | Fallback call counts remain flat, old leases expire and the primary renews both keys. |

The renewal gap grows because the two keys renew at seven- and eight-second intervals. The other [controlled scenarios](../../features/services/tracker_time.feature) check a four-second cooldown to the exact second, reopen the supplier after losing a reply and retry the original signed bytes. A tracker one second behind rejects a future issue and accepts the identical record when its local clock catches up. At supplier second 111, a tracker one second ahead already treats the lease ending at 112 as expired.

The [single run](../../experiments/sandbox/tracker-clock.txt) passed all five scenarios in 318 ms including startup inside the guest. Primary-first recovery took 44 ms and fallback-first took 58 ms. The [20 repetitions](../../experiments/sandbox/tracker-clock-repeats.txt) passed all 100 scenarios in 2.086 seconds with four workers.

The [real-process comparison](../../experiments/sandbox/tracker-process-repeats.txt) ran both tracker features five times each. All 40 scenarios and 80 steps passed in 294.974 seconds. Twenty of those scenarios exercised the two recovery orders across fresh installations. In each case the primary regained listings, the fallback counters stayed flat for 13 seconds and the fallback leases expired. The [operator observations](../../experiments/sandbox/tracker-observations.jsonl) show why testing each key separately matters. In one run the index appeared after 7.043 seconds and the coverage mask after 8.045 seconds. In another, the mask appeared first at 7.044 seconds and the index at 8.047 seconds.

| First service restored | Synthetic recovery, 20 runs | Group or linked resource, 5 runs | Merkle edition, 5 runs |
| --- | ---: | ---: | ---: |
| Primary | 55–132 ms | 30.549–39.635 s | 32.347–37.462 s |
| Nearer fallback | 74–190 ms | 39.794–56.150 s | 39.258–43.064 s |

The [group and linked resource scenarios](../../features/services/archive_trackers.feature) and [Merkle scenarios](../../features/services/merkle_trackers.feature) use real processes, fresh IDs, independent readers and wall-clock leases. Compare the order of publication, per-key revision increases, fallback silence, old lease expiry and successful availability. Exact renewal seconds vary with IDs and scheduling. The in-process test reads a stored block locally. Only the process tests cover the independent reader, live transport and verification of the entire transferred item.

## Baseline for the controlled clock

Acceptance build `1cd472ae2fff9d16` took 44.160 seconds to prepare. The prebuilt runs below checked the same program digests. The workspace check compiled a separate copy from source. Every launch verified the Unix socket and IP restrictions. Guest times exclude launcher setup and teardown. The [baseline measurements](#what-takes-time) use the same host.

| Run | Baseline | Current | Scenarios and steps |
| --- | ---: | ---: | --- |
| [Quick selection, one worker](../../experiments/sandbox/quick-serial.txt) | 6.824 s | 7.422 s | 60 and 235 → 62 and 239 |
| [Quick selection, four workers](../../experiments/sandbox/quick-parallel.txt) | — | 2.478 s median | 62 and 239 |
| [All acceptance features, four workers](../../experiments/sandbox/acceptance-parallel.txt) | 585.980 s sequential | 166.620 s and [151.814 s](../../experiments/sandbox/acceptance-repeat.txt) | 267 and 990 → 269 and 994 |
| [Independent workspace verification](../../experiments/sandbox/workspace.txt) | 41 min 5 s | 11 min 54 s | Includes Rust tests and documentation |

Five consecutive quick runs while the source suite was executing tests took 2.478, 2.423, 2.562, 2.485 and 2.376 seconds. The median includes 28 ms for isolation and 87 ms for verifying the programs. During a concurrent source build the same quick selection took 2.214, 3.940, 6.067, 4.829 and 3.959 seconds. That quick selection covered 17 of the 58 feature files at the time. The full comparison counts every baseline scenario by path, line, name and multiplicity. It found all 267 and two additions. This checks selection. It does not measure code coverage.

The new [boundary feature](../../features/services/archive_boundaries.feature) exercises real signed tracker records at fixed Unix seconds and a two-block private share. The share ends five bytes into block two. The client reads the entire stream, checks its digest and seeks from three bytes before the boundary through the last byte. The two new scenarios took 5 and 133 ms in the median run. The original 32 MiB case, missing Merkle page, media decoders and process recovery checks still run in the full suite.

The parallel runner gives each feature its own process, with at most four active. This lets another feature run during a lease wait. In the repeat, the workers spent 585.129 seconds in the harnesses combined. The longest feature, Archive trackers, occupied one worker for 142.628 of the 151.814 elapsed seconds.

Each [media process](../../tests/acceptance/media.rs) encodes a given film once and distributes independent copies to the scenarios. Expiry tests wait for the first invalid second reported by the provider or invitation. Recovery and federation include their final valid second, while invitations and recipient requests exclude their expiration second.

The independent workspace check took 714.145 seconds. The initial build cost 45.615 seconds, preparing the application binaries and outside client cost 28.630 seconds and Cucumber took 621.334 seconds. All 269 scenarios and 994 steps passed. Cargo reported 118 other passing tests. The existing opt-in Merkle disk and timing experiment remained ignored. The guest optimized the two signature dependencies and disabled incremental output. Timed Cucumber executed one scenario at a time. The older 41-minute run used ordinary compilation and allowed four concurrent scenarios, so this comparison measures the complete workflow change.

### Tracker reliability

A restarted primary can answer with X's pre-outage records while the mirror still serves the newer ones. The earlier check accepted any live complete answer. That can start the 13-second observation while X still legitimately contacts the fallback. The [current check](../../tests/acceptance/archive_trackers/renewal.rs) compares each signed revision with the matching key on the previous tracker. It requires a strictly newer complete set, then checks the same traffic counters for the entire interval and verifies expiry. No production timing changed.

The [repeat run](../../experiments/sandbox/tracker-repeats.txt) used build `b1f9834bc079684f` to run each tracker feature twice at once. All 16 scenarios and 32 steps passed, including both recovery orders. Both full runs on build `1cd472ae2fff9d16` passed them again. The controlled-time case reproduces the premature signal. The earlier failing runs did not record revisions, so the exact cause of both extra calls remains uncertain. The [follow-up proposal](../../plans/test-suite.md) considers a shared process clock and independent host checks.

### Disk footprint

This measurement used a disposable build, available with `--fresh` in the [builder](../../tests/sandbox/build_spec.py). The acceptance directory occupied 158,191,616 bytes (151 MiB allocated), including the harness, seven applications, outside client and manifest. The baseline set also occupied 151 MiB. Sharing a target directory eliminated an obsolete 984,850,432-byte (939 MiB) Cargo tree on this checkout. The outside client still has an independent dependency graph and lockfile. One temporary target served all three build commands. Cargo can compile different dependency configurations during preparation. Changing scenario inputs needs no Cargo command. Each guest discards its own scratch on exit. After cleanup, `target/` still occupied about 83 GiB. Of the 77 GiB under `target/debug/`, incremental compilation accounted for 52 GiB and dependencies and test artifacts in `deps/` accounted for 24 GiB. See the [proposed profile comparison](../../plans/test-suite.md#measure-the-cost-of-retaining-normal-development-builds).

## What ships

A fresh Linux x86-64 release build with the Files feature produced these executable sizes. The participant, node and signing agent totalled 35.7 MiB before stripping and 26.1 MiB afterwards. All seven programs together totalled 85.8 MiB and 62.1 MiB respectively. This counts executable files only. The Cucumber runner and outside SDK client are test programs. These sizes exclude system libraries, data, media and runtime storage.

| Program | Release bytes | Bytes after GNU strip |
| --- | ---: | ---: |
| `tn` | 12,745,448 | 9,465,272 |
| `tn-node` | 18,728,584 | 13,668,848 |
| `tn-agent` | 6,011,208 | 4,284,632 |
| `tn-recovery` | 2,554,832 | 1,782,560 |
| `tn-app` | 8,527,056 | 6,101,320 |
| `trust-share` | 21,645,544 | 15,506,120 |
| `kerux` | 19,753,664 | 14,351,496 |

Cargo stores dependencies, debug symbols and incremental state separately. Scripts that select their own `--target-dir` create additional Cargo trees, each with its own profiles. For example, the [desktop installer](../../applications/tn-app/linux/install.py) can build separate text and playback installations. A directory listing of the checkout's entire `target/` counts these and can include temporary checkouts with their own complete build trees.

## What takes time

These measurements come from Linux on a Ryzen AI 7 350 with 16 logical CPUs and 62 GiB of memory, using system Rust and Cargo 1.99.1. Other checks were running on the host. Durations include scheduling delays.

A full source run with ordinary compiler settings and up to four concurrent scenarios took **41 minutes 5 seconds**. The initial Cargo test build took 42.2 seconds. The acceptance harness spent 18.6 seconds preparing the application binaries and 39 minutes 28 seconds running Cucumber, including work triggered by the steps. All 267 scenarios and 990 steps passed. The remaining time included other Rust tests and documentation checks. Concurrent scenario intervals overlap, so only the phase totals are useful for this measurement. Use serial timing runs for rankings.

With build `771844fde3dc8df1`, the [full acceptance run](../../experiments/sandbox/acceptance.txt) passed 267 scenarios and 990 steps across 57 features in 585.980 seconds. This is a different workload from the complete Cargo run. The [short selection](../../experiments/sandbox/quick.txt) passed 60 scenarios and 235 steps across 16 features in 6.824 seconds with the compiler idle. The same selection took 18.171 seconds during a release build.

| Work in the full acceptance run | Time | What the scenarios check |
| --- | ---: | --- |
| [Archive trackers](../../tests/acceptance/archive_trackers.rs) and [Merkle trackers](../../tests/acceptance/archive_trackers/merkle.rs) | 179.160 s | Renewals, overload, fallback, recovery and expiry. Four cases each watch for 13 seconds after recovery to catch unwanted traffic. |
| [Media](../../features/applications/media.feature), [indexed media](../../features/applications/indexed_media.feature) and [paid media](../../features/applications/paid_media.feature) | 93.755 s | Generate, play, seek, resume and verify recordings and payments. |
| [Missing index page](../../tests/acceptance/block_market/merkle.rs) | 42.408 s | Verify a seek, restore the missing page and read 4,096 data blocks and 65 index blocks. |
| [32 MiB round trip](../../features/services/cas_swarm.feature) | 3.053 s | Stream a private share and seek across a block boundary. |

The IP filter stays active. Tracker waits observe timers on local services. The [isolated tracker run](../../experiments/sandbox/trackers.txt) passed all six scenarios. During profiling, two other runs observed two additional fallback calls in the linked recovery case after the primary returned. See the [renewal check and repetitions](#tracker-reliability).

The [focused run](../../experiments/sandbox/focused.txt) used acceptance build `771844fde3dc8df1` and passed all six [transit](../../features/network/transit.feature) and four [Kerux operator](../../features/services/media_operators.feature) scenarios. Checking the program digests took 111 milliseconds. The total for both features was 10.368 seconds. A [repeat with the same binaries](../../experiments/sandbox/focused-repeat.txt) took 6.500 seconds, including 77 milliseconds for artifact checks. Another invocation of the same programs with ordinary scheduling passed 20 scenarios across personas, resource access and transit.

The original [builder](../../tests/sandbox/build_spec.py) left 151 MiB of programs and a manifest. It used a development profile with the two signature dependencies optimized. To separate the effect of those settings from compilation, we measured Cucumber alone in two test builds with the same ten focused scenarios. The ordinary settings took 30.428 seconds and the optimized dependencies took 7.162 seconds. Launching the programs directly also avoids compiling the harness or applications on each run. These are individual observations under varying load.

## Repeat the comparison

[Install the launcher](../../tests/sandbox/README.md#install-a-trusted-copy) and prepare the acceptance programs. Run from the repository root. Check the printed build ID on each `spec` run. Each gets new temporary homes, sockets and application state.

```sh
set -eu
out=$(mktemp -d)
ipc="$HOME/.local/bin/tn-ipc-test"
for tier in development integration system; do
    "$ipc" --timings spec "--$tier" 2>"$out/$tier.txt"
    python3 -B tests/sandbox/timings.py --limit 5 --baseline "experiments/sandbox/$tier.txt" "$out/$tier.txt"
done
"$ipc" --timings workspace 2>"$out/workspace.txt"
python3 -B tests/sandbox/timings.py --baseline "$out/system.txt" "$out/workspace.txt"
```

To repeat the tracker comparison from Bash, pass the same feature path several times. Each occurrence gets a fresh installation. The output files collect the operator observations and timing records separately.

```bash
set -eu
ipc="$HOME/.local/bin/tn-ipc-test"
out=$(mktemp -d)
clock=features/services/tracker_time.feature
group=features/services/archive_trackers.feature
merkle=features/services/merkle_trackers.feature
clocks=()
groups=()
editions=()
for i in {1..20}; do
    clocks+=("$clock")
done
for i in {1..5}; do
    groups+=("$group")
    editions+=("$merkle")
done
"$ipc" --timings spec --jobs 4 "${clocks[@]}" 2>"$out/clock.txt"
"$ipc" --timings spec --jobs 4 "${groups[@]}" "${editions[@]}" >"$out/operators.txt" 2>"$out/processes.txt"
python3 -B tests/sandbox/timings.py "$out/clock.txt"
python3 -B tests/sandbox/timings.py "$out/processes.txt"
```

The [recorded timing logs](../../experiments/sandbox/) retain only the timing lines. The same reporter accepts full stderr files. It reads one invocation at a time. Timed runs use one scenario at a time per worker. Parallel worker times overlap. Compare total wall times. Use `--timings spec` for all features in one process and `--timings workspace --standard` for ordinary Cargo settings. The total includes the isolation probe, process startup and other work outside the timed stages. The reporter indents times already included in the test phase.

Measure release sizes in a temporary directory. The strip command acts only on these disposable files. The test runs above use their own build.

```sh
set -eu
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cargo build --offline --locked --release --target-dir "$out" --features tn-app/desktop,trust-tests/service-fixtures \
    --bin tn --bin tn-node --bin tn-agent --bin tn-recovery --bin tn-app --bin trust-share --bin service-fixture
for name in tn tn-node tn-agent tn-recovery tn-app trust-share service-fixture; do
    file="$out/release/$name"
    stat -c '%n %s' "$file"
    strip --strip-all "$file"
    stat -c '%n %s' "$file"
done
```
