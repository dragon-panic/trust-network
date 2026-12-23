# When to synchronize an edit

On 23 December 2026 the [local editing trial](../../experiments/local-applications/presentation/editing.py) drove the Linux host and signed Notes over the [window channel](../../applications/tn-app/src/desktop/console/window.rs). On the optimized 0.11.0 build a 65-edit burst took 12 ms with a round trip for each edit. Holding up to eight edits in the display saved about 10 ms across that entire burst. Losing the display just before synchronization could also lose all eight edits.

**Keep the current per-edit exchange.** The median turn took 0.18 ms with the optimized host and 2.96 ms with the later 0.12.0 test host on this machine. The host preserves an accepted draft after each turn. If a particular device routinely stalls, measure its storage and worker time before trading away that recovery point. A delayed display would need to tell Mira what remains local, flush pending edits before changing focus or activating a control and refuse an action whose terms changed during synchronization.

## What crossed the pipe

The driver opened a fresh private profile on tmpfs and entered 3,924 ASCII bytes. It then sent eight repetitions of “Orchardé” followed by a rose emoji, reaching 4,000 UTF-8 bytes. The system libxkbcommon Compose engine received a dead acute accent and an e. It stayed in composition after the first key and supplied one é after the second. The driver replayed the committed character. No physical keyboard or GTK input method took part.

Both strategies used the same data, worker, Rust validation, draft persistence and complete JSON response. The prototype accumulated changes in local memory, flushed every eight and synchronized the remaining emoji before attempting Save. On delayed runs the driver stopped only its editor worker before each exchange and resumed it 12 ms after submitting the change. Linux process handles identified the worker opened for Notes. The driving script issued the next change as soon as it had checked the previous response.

| Worker delay | Exchanges | Burst ms | Median turn ms | Bytes exchanged | Startup ms | Resident KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| None | 65 | 12.058 | 0.179 | 548,683 | 112.381 | 40,176 |
| None | 9 | 2.258 | 0.206 | 76,099 | 113.817 | 40,252 |
| 12 ms | 65 | 812.937 | 12.478 | 548,683 | 111.113 | 40,228 |
| 12 ms | 9 | 112.789 | 12.523 | 76,099 | 111.409 | 40,240 |

Each row gives medians across five runs, alternating strategies. Burst time includes Python, private pipes, the host, encrypted local writes, guest turns and response checks. Bytes count both directions of the display channel during the burst. Startup measures process creation through the first Notes frame. Resident size sums Linux VmRSS for the idle host and two workers then, including shared pages in each process. Both strategies use the same binaries. GTK layout, painting, its memory, disk synchronization on physical storage and service calls are outside these measurements.

## What survived

- After every synchronization the driver checked the instance, renewed ticket, field value and continued presence of Save. Submitting Save with the pre-flush ticket left controls and notice intact. A fresh activation reported the unavailable local service and preserved the draft.
- In a separate profile the host rejected 4,001 bytes. The driver killed the editor worker before sending the next local change. It observed worker loss, killed the host without a shutdown callback and reopened the profile. The last acknowledged text was intact. The extra local words were absent.
- The [worker driver](../../tests/application-runtime/publications.py) independently ran the signed Publisher with Text, Editions and Intents. It supplied a setup reply and started with 981 lines of `row` plus newline. It checked the draft, public binding and absence of proposals on each change. Both synchronization strategies yielded the same work proposal with the complete 4,000-byte text and preserved the draft after a scripted refusal. No post was dispatched.

## Repeat the trial

Use a Linux machine with [worker build dependencies](../../applications/tn-app/linux/), libxkbcommon, the en_US.UTF-8 Compose table and Python with Linux pidfd support. Run from the repository root. Use the test build only in the disposable trial directory. Its view stream can answer reviews.

```sh
build=$(mktemp -d target/editing.XXXXXX)
cargo build --release --locked --offline --target-dir "$build" \
  --manifest-path applications/tn-app/linux/worker/Cargo.toml --bin tn-worker
bin="$build/release"
install -m 0444 applications/tn-app/linux/reviewed.json "$bin/admissions.json"
TN_WORKER_SHA256=$(sha256sum "$bin/tn-worker" | cut -d' ' -f1) \
  cargo build --release --locked --offline --target-dir "$build" \
    -p tn-app --bin tn-app --features test-interrupt
python3 -I -B experiments/local-applications/presentation/editing.py "$bin"
```

The trial printed the following artifact sizes and SHA-256 values before execution. Linux 7.2.11, x86-64, AMD Ryzen AI 7 350, interface 0.11.0.

| Artifact | Bytes | SHA-256 |
| --- | ---: | --- |
| tn-app | 15,150,336 | `10629bc9ade112a266db3cfcacf73e3f8dbc4946824cecaaf30c0a89c6547873` |
| tn-worker | 17,657,424 | `f4da62af17a3ac18113c21b35d2ad647102d9148fce49c11d3db980e0a0f0db5` |
| admissions.json | 2,194 | `8109b587594be866a8e4f5c53d5227d87da1f1072ee98191ab8cf617594b0343` |
| notes.tnapp | 58,091 | `94ea0bdc1bd13fc10a73f594d2692884978ff43d4156d794a5975633d7966ef3` |
| sidebar.tnapp | 58,524 | `d80d2c41cde12386987d755878c46266378cc8ed05d5f5b559f55fa601324bae` |
| publisher.tnapp | 113,654 | `9baca8c97920b708df2d7841feb4e78444417c9f9b9d5df993cd4bbc73de28b2` |

## Replay with interface 0.12.0

The same composition, multiline, refusal, stale action, worker loss and recovery checks passed on the application test build used for the [signed JavaScript replay](presentation-chromium.md#signed-replay-on-23-december-2026). The host build profile and concurrent work on the machine differed from the earlier trial. Compare strategies within each run. These results cannot isolate the cost of changing interface versions.

| Worker delay | Exchanges | Burst ms | Median turn ms | Bytes exchanged | Startup ms | Resident KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| None | 65 | 203.262 | 2.963 | 565,388 | 245.589 | 49,536 |
| None | 9 | 31.128 | 3.231 | 78,412 | 216.859 | 49,008 |
| 12 ms | 65 | 939.685 | 14.368 | 565,388 | 245.509 | 49,136 |
| 12 ms | 9 | 129.729 | 14.398 | 78,412 | 168.425 | 49,324 |

The linked replay records the host, worker, Sidebar and Publisher digests. Notes was 61,214 bytes with SHA-256 `cfe547342c626499890a2c7900b7b6418125efb4e95b035012701649a7ed622b`. The 2,194-byte admissions file had SHA-256 `6d137ad1564e6a2a58ab4ac7e05ef1fa33439def4443b1f7b14397fc7f01a814`.

To repeat with the current [application test build](../../tests/sandbox/README.md#check-local-applications), use a private copy. The editing trial uses local pipes only.

```sh
python3 -B tests/sandbox/build_spec.py --apps
bin=$(mktemp -d target/tn-edit.XXXXXX)
for file in tn-app tn-worker tn-decode tn-present admissions.json
do
    cp "target/debug/applications/$file" "$bin"
done
chmod 0444 "$bin/admissions.json"
python3 -I -B experiments/local-applications/presentation/editing.py "$bin"
```
