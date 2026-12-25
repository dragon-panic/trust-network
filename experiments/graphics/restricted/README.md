# A valley turn through the restricted worker

The [ordinary worker](../../../runtime/tn-app/linux/worker/src/main.rs) accepts WIT components. The [valley package](../fixtures/valley.pkg) contains core Wasm with a different interface. This trial builds a [test component](guest.rs) from the same [simulation](../valley.rs) and [drawing kit](../kit/draw.rs). The gameplay code stays intact. The component build uses the standard library's panic handler and exposes the kit buffer to the adapter.

## Reproduce the comparison

Use the [graphics setup](../README.md#build-and-check), [application build prerequisites](../../../tests/sandbox/README.md#check-local-applications), GNU patch and OpenSSL 3 on Linux x86-64. Cache the [application and guest kit dependencies](../../../applications/releases.md#rebuild-the-guest) first. Use the pinned Rust 1.89.0 toolchain only for the guest build. The other commands use the system Rust compiler. Run from the checkout root.

```sh
g=experiments/graphics
t=target/graphics
python3 -B tests/sandbox/build_spec.py --apps
cargo build --release --offline --locked --manifest-path "$g/Cargo.toml" --target-dir "$t" --bin pipe
PATH="$PWD/target/tn-rust-1.89/toolchain/bin:$PATH" python3 -B "$g/restricted/prepare.py"
sh "$g/restricted/observe.sh"
python3 -B "$g/restricted/run.py" > "$t/restricted.json"
taskset -c 1 python3 -B "$g/restricted/run.py" > "$t/restricted-one-cpu.json"
```

Choose an eligible logical CPU for the second run. Leave Python assertions enabled. Each run intentionally drives one worker to its ten CPU second limit. The driver checks the two package digests, creates a read-only inventory beside disposable copies of the workers and checks for an additional seccomp filter, a new session, no effective capabilities and no new privileges. It uses anonymous pipes. No personal installation, services, private documents, sockets or graphics devices are needed. The public fixture signing key grants no trust. Keep these inputs out of any real inventory.

## Read the measurements

- The [driver](run.py) interleaves nine [valley events](../trace.json) with the [signed Notes trace](../../../tests/application-runtime/presentation-traces.json). It checks the editor's proposals and draft through a scripted refusal, including a 100 ms idle interval during review. The two workers coexist and take turns. This does not measure simultaneous busy applications.
- The component takes a synthetic change event and returns 28 world bytes followed by a command batch in the state field. The driver checks every state byte and both hashes against the [original recording](../results/valley-trace.json). It passes only the world into the next turn. This use of state is a measuring device. Installed hosts have no drawing operation for it.
- `stock` uses an exact copy of the application test build. Startup covers spawn, confinement, package transfer, admission, compilation and initial instantiation. The two-second startup and 250 ms call deadlines apply. Total call time includes Python JSON and pipe checks. Request and reply sizes omit each four-byte length. Only one call can be outstanding.
- `observer` runs the same checks against a [temporary build](observe.sh) with a [timing patch](timing.patch). It adds eight bytes to startup and 40 per reply. Compile time includes type checking and the first instantiation. Call time includes WIT lowering, guest execution and lifting. There are no guest imports. The residual includes pipe waits, scheduling, instrumentation and cleanup. Compare the two builds separately.
- The [software renderer](../src/bin/pipe.rs) acknowledges the batch after reading it, validates it and paints with the signed fixture's cached image. The Python driver reads the 800 × 450 RGBA output. These are two directions on real pipes. Batch time includes the one-byte acknowledgement. The driver gives separate one-byte signals to start validation and to send pixels. This keeps painting out of both transfer times even if the two processes share one CPU. Pixel time includes the request. Neither interval includes GTK or physical display latency.
- Times are nanoseconds. Totals and medians cover the trace once per build. Peak RSS and virtual mappings come from Linux VmHWM and VmPeak. CPU uses the main thread's schedstat counter, the driver's process clock or reaped child usage for the sustained run. The driver clock includes checking hashes. Payload sizes measure boundary traffic and omit internal allocations and copies.
- The driver sweeps population until the state envelope fails. Separate probes exercise both sides of 16 KiB, a full-size zero-filled pixel reply, a non-yielding guest and a stopped worker. A closed pipe gives no internal failure stage. Finally it repeats the last turn from the same checkpoint, checking identical JSON until worker loss. It restores the same world in a fresh process and keeps counting CPU across the restart. No service references or live handles travel in the world.

See the [measurements and limits](../../../docs/experiments/graphical-applications.md#the-restricted-worker) and [scaled memory trial](../pool.md).
