# A map beside ordinary buttons

Run two reviewed, import-free Wasm examples in a disposable Linux host. Pan across the valley, pick the watermill and pause. Or compare seven days of apple harvests. The chart needs no timer. [Results and limits](../../docs/experiments/graphical-applications.md) · [Guest kit](kit/) · [Other host](compat/) · [Replay displays](displays/)

**Keep the trial separate from a private installation.** Both packages use a public fixture key and a trial envelope. Review the guest source and do not feed downloaded code or untrusted recordings to these tools. The Rust process runs Wasmtime directly. It has no production worker confinement, service connections, credentials or durable storage. The installed terminal, its component interface and package admission stay unchanged.

## Build and check

Use Linux x86-64 with the [workspace tools](../../CONTRIBUTING.md#prepare-the-workspace), Node 20, GNU timeout, pkg-config, SDL3 and json-c development headers. Fetch this separate Cargo lockfile once with `cargo fetch --locked --manifest-path experiments/graphics/Cargo.toml`. Use the [Rust 1.89.0 Wasm toolchain](../../applications/releases.md#rebuild-the-guest) for the two guests. The default guest compiler is `target/tn-rust-1.89/toolchain/bin/rustc`. With rustup use `export RUSTC_WASM="$(rustup which --toolchain 1.89.0 rustc)"`. Leave the system compiler selected for the host.

From the checkout root, the first command exercises the recorded binary without rebuilding guests. The second runs the full suite including reproducing both signed packages, comparing state and drawing across Wasmtime and V8, comparing the two drawing APIs and testing the native software display.

```sh
cargo test --locked --offline --release --manifest-path experiments/graphics/Cargo.toml --target-dir target/graphics --test replay
sh experiments/graphics/check.sh
```

The [valley](valley.rs) draws a seeded 40-unit tile grid, river, two mills and walking figures. Its [trace](trace.json) uses seed 42. The [chart trace](chart/trace.json) selects every bar and its matching button in the [harvest chart](chart/chart.rs). The generated logs in `target/graphics/` contain synthetic state bytes and batch and image hashes after each turn. The [fixtures](fixtures/) contain the signed packages and the final recordings. Never export a live trace or approval ticket with a form.

## Use the trial

With Python 3, GTK 4 and PyGObject on a local desktop, start either display from the checkout root. Run one command at a time.

```sh
python3 -B experiments/graphics/live.py target/graphics/valley.pkg
python3 -B experiments/graphics/live.py target/graphics/chart.pkg
python3 -B experiments/graphics/live.py target/graphics/static.pkg
target/graphics/release/trial text target/graphics/chart.pkg
```

The static package uses the same map Wasm with an optional drawing area and no clock. Click a mill or a bar, or tab to its button and press Enter. With the map focused, use Left and Right to pan. Escape returns to host controls. Pause stops the map clock. Save opens a separate review with Cancel focused. Keep holds a single snapshot in this process. A later cancellation leaves it intact. Closing the window ends the trial and discards the snapshot. The [loss test](tests/session.rs) restores a confirmed copy into a replacement instance. The text command lists the harvest counts. Substituting the valley package should explain the missing drawing feature before launch.

For a separate physical-display trial, record display size and refresh rate, compositor and input device. Try alternating the list and map, resizing during a pan, leaving focus, pausing and cancelling Save. Record any selection mistakes, clipped text or unintended input after review. Closing the window prints input to GTK after-paint samples when available. Compare with a high-speed recording of the input and the first changed pixels for physical latency. A private Broadway check cannot provide that observation.

## Repeat measurements and offline checks

Use the [installed launcher](../../tests/sandbox/README.md) for tests that need sockets. These checks need Python 3.11 or newer, Firefox, FFmpeg, GTK 4 with Broadway and PyGObject. The [full replay](sequence.py) compares all 27 frames on SDL and Firefox. The live check builds the experiment inside the launcher. It uses the signed fixtures so a Wasm target inside the launcher is unnecessary.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" experiment experiments/graphics/displays/firefox.py experiments/graphics/gtk/check.py experiments/graphics/check_live.py experiments/graphics/sequence.py
"$HOME/.local/bin/tn-ipc-test" apps isolation media graphical compat releases
"$HOME/.local/bin/tn-ipc-test" architecture
python3 -B experiments/graphics/compat/ordinary.py target/debug/applications/tn-compat target/graphics/valley.pkg target/graphics/chart.pkg
```

Use an otherwise idle machine for timing. The constrained variant pins the process to one available logical CPU. Replace 1 with an eligible CPU on your host.

```sh
t=target/graphics
"$t/release/measure" "$t/valley.pkg" > "$t/transport.json"
"$t/release/lifetime" "$t/valley.wasm" > "$t/lifetime.json"
python3 -B experiments/graphics/idle.py > "$t/idle.json"
python3 -B experiments/graphics/terminal_start.py > "$t/terminal.json"
taskset -c 1 "$t/release/measure" "$t/valley.pkg" > "$t/constrained.json"
```

The [terminal comparison](terminal_start.py) uses the shipped text program and the mill form over two pipes. The [transport trial](src/bin/measure.rs) compares four checkpoint hashes per cell across the three paths. The [lifetime trial](src/bin/lifetime.rs) requires byte equality on every batch and the last state. [Idle measurement](idle.py) reads Linux task scheduling counters for one second per case. Its timing includes process launch. Compare the [first run](results/) and [repeat](results/repeat/) on the same machine. To repeat the artifact checks, capture the same files with `sha256sum` before and after running each display, using your local Node and Firefox paths. The rebuild records use `node` for the executable on PATH. Compare within one build. Compiler, library and link changes can change executable digests between builds.
