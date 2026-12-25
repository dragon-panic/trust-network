# A map beside ordinary buttons

Run two reviewed, import-free Wasm examples in a disposable Linux host. Pan across the valley, pick the watermill and pause. Or compare seven days of apple harvests. The chart needs no timer. [Results and limits](../../docs/experiments/graphical-applications.md) · [Guest kit](kit/) · [Other host](compat/) · [Replay displays](displays/)

**Keep the trial separate from a private installation.** The packages use a public fixture key and a trial envelope. Review the guest source and do not feed downloaded code or untrusted recordings to these tools. The Rust process runs Wasmtime directly without production worker confinement. The drawing trials have no credentials or service connections. The separate delivery trial creates temporary identities, services and storage. The installed terminal, its component interface and package admission stay unchanged.

## Build and check

Use Linux x86-64 with the [workspace tools](../../CONTRIBUTING.md#prepare-the-workspace), Node 20, GNU timeout, pkg-config, SDL3 and json-c development headers. Fetch this separate Cargo lockfile once with `cargo fetch --locked --manifest-path experiments/graphics/Cargo.toml`. Use the [Rust 1.89.0 Wasm toolchain](../../applications/releases.md#rebuild-the-guest) for the guests. The default guest compiler is `target/tn-rust-1.89/toolchain/bin/rustc`. With rustup use `export RUSTC_WASM="$(rustup which --toolchain 1.89.0 rustc)"`. Leave the system compiler selected for the host.

From the checkout root, the first command exercises the recorded binary without rebuilding guests. The second runs the core suite including reproducing the signed packages, comparing state and drawing across Wasmtime and V8, comparing the two drawing APIs and testing the native software display.

```sh
cargo test --locked --offline --release --manifest-path experiments/graphics/Cargo.toml --target-dir target/graphics --test replay
sh experiments/graphics/check.sh
```

The [valley](valley.rs) draws a seeded 40-unit tile grid, river, two mills and walking figures. Its [trace](trace.json) uses seed 42. The [chart trace](chart/trace.json) selects every bar and its matching button in the [harvest chart](chart/chart.rs). The generated logs in `target/graphics/` contain synthetic state bytes and batch and image hashes after each turn. The [fixtures](fixtures/) contain the signed packages and the final recordings. Never export a live trace or approval ticket with a form.

## Try the game and Friday programme

Build a self-contained [browser preview](browser/) from the reviewed fixtures. Run this from the checkout root and open the printed file in Firefox. No web server or compiler is needed.

```sh
python3 -B experiments/graphics/browser/check.py --preview
```

Try **Inventory** in the valley. Turn on the mill sound, start the River Trio and choose the watermill. The arrow keys pan a focused map. Switch to **Friday programme**, allow background playback and start the interview. Select a table and leave the view. Stop remains available. Return and choose **Reserve seats** to open a local rehearsal of the review. No booking service is connected.

The [resource and media contract](kit/README.md#resource-turns) describes the two extensions to the drawing kit. The [river guest](river/) understands two map encodings. The [programme](club/club.rs) uses the same presentation requests. See the [asset sources](assets/) and [measurements](../../docs/experiments/graphical-applications.md#the-same-map-from-two-sources).

After the core build, run these independent checks from the checkout root. Fetch the [delivery workspace](delivery/) with `cargo fetch --locked --manifest-path experiments/graphics/delivery/Cargo.toml` once if needed. The Firefox check uses the installed launcher. The other commands use files, local pipes or in-process service circuits. Check the [Linux media prerequisites](media/) and [full-disk setup](delivery/README.md#hand-off-to-the-host).

```sh
g=experiments/graphics
cargo test --locked --offline --manifest-path "$g/delivery/Cargo.toml" --target-dir target/graphics-delivery
python3 -B "$g/distribution.py"
sh "$g/delivery/full.sh"
python3 -B "$g/media/guests.py" --network
"$HOME/.local/bin/tn-ipc-test" experiment experiments/graphics/browser/check.py
```

## Try the worker and memory limits

The [restricted worker comparison](restricted/) puts the same simulation in a disposable test component and measures both pipes. The [shared pool replay](pool.md) gives an editor part of the map cache and checks which mill remains selected. The [shared media trial](media/README.md#share-the-map-texture) reclaims a real map texture during offline playback and tests recovery after losing the game. All three use reviewed fixtures outside the installed desktop.

## Use the trial

With Python 3, GTK 4 and PyGObject on a local desktop, start either display from the checkout root. Run one command at a time.

```sh
python3 -B experiments/graphics/live.py target/graphics/valley.pkg
python3 -B experiments/graphics/live.py target/graphics/chart.pkg
python3 -B experiments/graphics/live.py target/graphics/static.pkg
target/graphics/release/trial text target/graphics/chart.pkg
```

The static package uses the same map Wasm with an optional drawing area and no clock. Click a mill or a bar, or tab to its button and press Enter. With the map focused, use Left and Right to pan. Escape returns to host controls. Pause stops the map clock. Save opens a separate review with Cancel focused. Keep holds a single snapshot in this process. A later cancellation leaves it intact. Closing the window ends the trial and discards the snapshot. The [loss test](tests/session.rs) restores a confirmed copy into a replacement instance. The text command lists the harvest counts. Substituting the valley package should explain the missing drawing feature before launch.

For a [quick desktop check](physical-display.md), report how the two examples feel. The [timing commands](physical-display.md#capture-gtk-timings) also produce a local summary. Closing the window prints a JSON diagnostic with the latest 256 entries in each of three lists covering drawing inputs, focus changes and review decisions. It includes picture press coordinates, button IDs, viewport sizes and GTK after-paint times where available. A [camera annotation file](physical-display.md#pair-the-camera-notes-with-the-log) adds the interval from pressing a control to the first visible change. A private Broadway check cannot supply that observation.

## Repeat measurements and offline checks

Use the [installed launcher](../../tests/sandbox/README.md) for tests that need sockets. These checks need Python 3.11 or newer, Firefox, FFmpeg, GTK 4 with Broadway and PyGObject. The [full replay](sequence.py) compares all 27 frames on SDL and Firefox. The live check builds the experiment inside the launcher. It uses the signed fixtures so a Wasm target inside the launcher is unnecessary.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" experiment experiments/graphics/displays/firefox.py experiments/graphics/gtk/check.py experiments/graphics/check_live.py experiments/graphics/sequence.py
"$HOME/.local/bin/tn-ipc-test" apps isolation media graphical activity files compat releases distribution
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
