# Compare the graphics hosts

[The Node host](host.cjs) reads the trial package, input trace and expected log. It shares no implementation with the Rust host. It checks the Ed25519 signature with Node's crypto library, checks both SHA-256 digests, reads the drawing descriptor and negotiates features before opening any guest. It advertises drawing and ticks only.

Use Node 20 and GNU timeout on Linux. Generate the package and log with the [kit commands](../kit/README.md). The second invocation uses the [chart](../chart/) package and log. Run from the repository root.

```sh
g=experiments/graphics
t=target/graphics
"$g/compat/compare" "$t/valley.pkg" "$g/trace.json" "$t/valley.log"
"$g/compat/compare" "$t/chart.pkg" "$g/chart/trace.json" "$t/chart.log"
```

The valley run compares nine events. V8 creates a fresh Wasm instance at each event, restoring the previous state eight times. Every state byte and batch digest must agree with the Rust host's continuous session. A separate decoder checks lengths, opcodes, work, clips and the sprite handle before comparing the batch digest. The host also tries an altered asset with the original signature, an invalid clear and a truncated batch. It withholds each required feature in turn. A text-only host declines the animated game. For optional drawing it returns the title and companion labels without opening Wasm.

This trial uses reviewed synthetic packages with a public signing seed. The wrapper limits the entire run to five seconds and sets V8 limits of 256 pages per memory and 1,024 entries per table. It offers no guest imports, service dispatch or participant data. It cannot establish Linux worker confinement, Wasmtime fuel equivalence, per-frame timing or pixel agreement. The [display comparisons](../displays/) check rendering separately.

## Check the ordinary host

Build the [application checks](../../../tests/sandbox/README.md#check-local-applications) with `python3 -B tests/sandbox/build_spec.py --apps`. Run this socket-free check with the resulting [WIT comparison program](../../../tests/architecture/compat/).

```sh
python3 -B experiments/graphics/compat/ordinary.py \
    target/debug/applications/tn-compat target/graphics/valley.pkg target/graphics/chart.pkg
```

[The driver](ordinary.py) first runs the unmodified pinned suite. It then substitutes each package argument for Notes inside a disposable fixture directory. The trial domain tag occupies the ordinary envelope's length field. The comparison program must fail at inspection with the specific `length` error. Its assertion checks a pinned installation, so a failure elsewhere in the program fails the trial. This establishes envelope separation only. The ordinary host has no graphics world.

For the valley [save case](recovery.cjs), run the first comparison with `--recovery` after the log. Both [Rust](../tests/session.rs) and V8 keep the state after event 3, reject reuse of the first ticket, decline the second save after event 8 and restore the first exact bytes in a new guest. Only the in-memory snapshot changes. Service delivery and durable storage are outside this profile.
