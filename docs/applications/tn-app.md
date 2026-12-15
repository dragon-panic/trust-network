# Try the local application runner

Running `tn-app` without arguments starts **Simulation** on Linux. It includes two trusted lists, a small Rust script and an in-memory presenter. An optional worker runs the same interaction as a trusted Wasm fixture. You can see which item would play, follow the clock and try refusing a request. The default build runs the Rust script directly. The optional [local player](#play-a-trusted-local-film) opens a video window and uses a separate decoder. The [cached Kerux walkthrough](#play-cached-kerux-films-offline) pairs a signed app with a private library. The simulation needs no network, signing agent, wallet or configured home.

The optional [Files and Viewer installation](files.md) uses a separate resource interface, an agent and the selected persona’s IDS library. The simulation and screening commands below use the standalone interface.

## Take a seat

From the repository root, with [Rust and cached dependencies](../../README.md#build-and-test-on-linux), build the binary once. Try it from an empty directory.

```sh
cargo build --locked --offline -p tn-app
app="$PWD/target/debug/tn-app"
work=$(mktemp -d)
(cd "$work" && "$app" --tui)
```

Use an ANSI terminal with at least 26 columns and 9 rows. Press **Down** to select *The ferry*. Resize the terminal. The marker stays on row 2 and the start count stays at zero. Press **Enter**. The host replaces the list with its own question about item 2, duration 04:00. Press **y** to start.

Watch the seconds advance. Press **Space** to pause, **Space** again to resume and **Esc** to stop. The list still points to *The ferry*. You should see `Stopped` and `Starts 1`. Try **Tab** for bird calls with shorter durations. **q** exits.

## Line mode

Run these commands in the same shell. The first opens an interactive prompt. Type `quit` to leave. The second replays the example without a terminal.

```sh
(cd "$work" && "$app" --line)
printf '%s\n' 'select 2' redraw play yes 'tick 12' pause 'tick 5' resume stop quit |
  (cd "$work" && "$app" --line)
```

Each command prints a complete view. In simulation the clock advances only on `tick`. These are the last four host status lines.

```text
Host  |  Paused 00:12 / 04:00    Starts 1
Host  |  Paused 00:12 / 04:00    Starts 1
Host  |  Playing 00:12 / 04:00    Starts 1
Host  |  Stopped    Starts 1
```

With no mode flag, the binary uses the keyboard interface when both input and output are terminals. Redirecting either selects line mode. Piped commands can approve playback, including real media. Use only trusted input.

## Controls

| Keyboard | Line | Effect |
| --- | --- | --- |
| Up, Down, k, j or a row number | `previous`, `next` or `select 2` | Select a row while idle |
| Enter | `play` | Ask to present the current item |
| y or n | `yes` or `no` | Approve or deny this one request |
| Space | `pause` or `resume` | Hold or continue the same session |
| Clock advances automatically | `tick 5` | Advance five simulated seconds while playing |
| Esc or s | `stop` | Stop playback or decline a pending request |
| u | `availability` | Toggle the presenter off or on |
| Tab | `switch` | Alternate between Library and Bird calls |
| r | `refresh` | Reopen the list with fresh item references |
| Ctrl-L | `redraw` | Draw the current view again |
| q, F10, Ctrl-C or Ctrl-D | `quit` or end of input | Close the app |

Below the minimum size, enlarge the window to continue. Stop and exit still work. The keyboard interface restores the saved terminal settings and leaves the alternate screen on normal exit. It also attempts restoration on I/O failure. A forced process kill can bypass cleanup. Use `stty sane` if the shell stops echoing input.

## Try to reuse an approval

```sh
printf '%s\n' play no yes availability play availability yes play refresh yes play yes switch quit |
  (cd "$work" && "$app" --line)
```

The first `yes` follows a denial. The second follows an unavailable presenter. The third follows a revision change while the question was on screen. Each leaves `Starts 0`. Only the final `play` and `yes` start a session. Switching to Bird calls cancels playback and leaves the cumulative count at one.

The [host](../../applications/tn-app/src/host.rs) issues distinct references even when the labels remain identical. It checks each [script reply](../../applications/tn-app/src/script.rs) against the ordered rows, current selection and activated control. The approval screen shows only host data. Switching, refreshing, disabling presentation or exiting cancels pending approval and active playback. A late event from an old session cannot restart it.

The [renderers](../../applications/tn-app/src/render.rs) escape controls and non-ASCII characters visibly. Long row labels can be shortened to keep the duration and selection visible. Only developer fixtures can run. A signature never grants permission to read or play an item.

## Run the trusted Wasm fixture

The optional worker embeds a fixed Wasm component. Build it beside the host in a directory you control. Use the [workspace setup](../../README.md#build-and-test-on-linux) first. The standalone worker has its own lockfile. Fetch its dependencies once with network access.

```sh
cargo fetch --locked --manifest-path experiments/local-applications/Cargo.toml
```

From the repository root the remaining commands work offline with native Rust. No Wasm compilation target is required.

```sh
trial=experiments/local-applications
out=target/tn-component
cargo build --release --locked --offline --target-dir "$out" -p tn-app --features component
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/Cargo.toml" -p tn-worker
python3 "$trial/verify.py" "$out/release"
"$out/release/tn-app" --component --tui
printf '%s\n' 'select 2' play yes 'tick 12' stop quit | "$out/release/tn-app" --component --line
```

Look for **Simulation** and **Wasm fixture** in a wide terminal. Omit `--component` to compare the same interaction with the native script. The host launches only the sibling `tn-worker` for the component trial. Treat both executables as trusted. A fresh Wasm instance receives the previous view and one event on each call. The host validates the returned list and retains ownership of the clock and approval.

These commands build the baseline worker without OS isolation. The [restricted worker test](../../experiments/local-applications/README.md#test-a-restricted-worker) exercises Linux process limits on the same trusted component. The baseline worker refuses signed files. The [guest build](../../experiments/local-applications/README.md) describes the WIT, fixture digests and interpreter comparison. See the [measurements](../experiments/local-applications.md) for costs on one machine.

## Open a signed developer fixture

Use Linux with a C compiler, libseccomp headers and the same dependency caches as above. Build the pair together in a directory you control. The host verifies the signature and holds the inspected bytes across restarts. Only the restricted worker accepts those bytes, after installing its policy. It checks them against the exact component built into the worker before compiling. There is no fallback to another worker or native script.

```sh
trial=experiments/local-applications
out=target/tn-signed
cargo build --release --locked --offline --target-dir "$out" -p tn-app --features signed
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted
app="$PWD/$out/release/tn-app"
package="$PWD/$trial/fixtures/list.tnapp"
work=$(mktemp -d)
(cd "$work" && "$app" --signed "$package" --tui)
printf '%s\n' 'select 2' play yes 'tick 12' pause resume stop quit |
  (cd "$work" && "$app" --signed "$package" --line)
```

Look for **List | Test key** in a wide terminal. The signature uses a public test seed. Anyone can reproduce it. An unknown key or bad signature yields **Unverified publisher** and stops before opening a worker. See the [fixture format and refusal tests](../../experiments/local-applications/README.md#check-the-signed-fixture) and [authority boundary](../decisions/0030-local-application-authority.md).

A worker gets two seconds to start and compile, then 250 ms for a complete interaction. A failed first open exits. After a successful open, a timeout, lost worker or invalid response leaves the last good list on screen with **Application stopped**. The host cancels approval and playback. Press **r** or enter `refresh` to restart with fresh references, or quit. The keyboard interface checks for loss while idle. The line simulation checks again when you enter a command, before acting on it.

## Play a trusted local film

Use the [media build prerequisites](../../experiments/local-applications/media/README.md) and a Linux desktop with usable SDL3 video and audio devices. The commands build four sibling programs in a separate directory. Use the supplied developer film. This build has no clearance for arbitrary downloaded files.

```sh
trial=experiments/local-applications
out=target/tn-player
cargo build --release --locked --offline --target-dir "$out" -p tn-app --features media
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/Cargo.toml" -p tn-worker --features restricted
cargo build --release --locked --offline --target-dir "$out" --manifest-path "$trial/media/Cargo.toml" --features display
work=$(mktemp -d)
sh experiments/kerux/kerux-fixture.sh "$work/short"
sh experiments/kerux/kerux-indexed-film.sh "$work/long"
"$out/release/tn-app" --signed "$trial/fixtures/list.tnapp" \
  --file "$work/short/film.webm" 4 --file "$work/long/film.webm" 40 --tui
```

Choose the second film and approve Play. A separate window opens. **Space** pauses and resumes. **Left** and **Right** move two seconds. **Esc** stops. Closing the window returns to the list. Use **q** in the terminal to exit. Replace `--tui` with `--line` and enter `select 2`, `play`, `yes`, `pause`, `resume`, `seek 10`, `stop` and `quit` to try the same controls. Wait for **Playing** after startup or a seek. The device clock drives both interfaces. A seek starts a fresh pair of processes and resumes playback. A local file seek decodes and discards the prefix.

The operator supplies up to nine regular files in display order and their exact whole-second durations (1–40). The host passes only row numbers, generic labels, durations and opaque references to the script. It checks file metadata again at open. Relaunch after replacing a film. Keep the files private and stable during playback. Metadata checks cannot protect against concurrent in-place modification. Playback requires the [fixed test profile](../../experiments/local-applications/media/README.md#private-process-interface). If a device, policy or film fails, the list stays available. There is no external viewer fallback. Omit `--signed` to use the native list.

## Play cached Kerux films offline

Use a Linux desktop with real audio and video devices. Cache the [main workspace](../../README.md#build-and-test-on-linux), [component](#run-the-trusted-wasm-fixture) and [media](../../experiments/local-applications/media/README.md) dependencies first. The [build script](../../experiments/local-applications/build-player.sh) assembles the desktop programs above and adds an installed source and the lab commands. From the repository root run

```sh
trial=experiments/local-applications
"$trial/build-player.sh"
work=$(mktemp -d)
python3 "$trial/prepare.py" "$work/library"
app="$PWD/target/tn-player/release/tn-app"
package="$PWD/$trial/fixtures/screening.tnapp"
"$app" --signed "$package" --source "$work/library" --tui
```

Look for **Kerux | Test key**, *Night screening* (40 seconds) and *The ferry* (4 seconds). Press **Enter** and **n**. The list stays open at zero starts. Press **Enter** again, then **y**. Watch the heading change to **Kerux / Screening** and the counter advance. Return focus to the terminal for **Space** to pause, **Space** to resume, **Right** to skip ahead, **Esc** to stop and **q** to exit.

Try the same library with `"$app" --signed "$package" --source "$work/library" --line`. Enter `play` and `yes`, then `pause`, `resume`, `seek 11`, `stop` and `quit`, waiting for each result. The adapter starts at the 10-second cut and the presenter skips one second. Substitute `"$trial/fixtures/list.tnapp"` for the package to try the other app. Both accept the same `--file` options. With no source either app uses simulated time and synthetic rows.

[Preparation](../../experiments/local-applications/prepare.py) creates a disposable lab, funds three households and buys two memberships for Jo at 100 test credits each. It copies the encrypted blocks locally and keeps the previously issued shares. The temporary lab and signing keys go away before the player starts. Keep the library private. **The shares can decrypt the films without the signing agent.** The application signature uses a public test key. Use only the supplied developer fixtures.

The [source](../../applications/kerux/examples/tn-source.rs) checks the viewer, signed pass, expiry and edition when listing and again on each open. Only an approved playback reads the share. Set `TN_HOST_CACHE` to the trusted installation's `app-host` directory to reuse verified blocks after those checks. Expiry also stops cached reads. An expired membership, changed revision or missing block cannot trigger a purchase or a remote read. A refresh renews item references for the same pinned list. Relaunch to read changed metadata. If the lab grants have expired, repeat preparation in a new temporary directory.

## Check the behavior

Run `cargo test --locked --offline -p tn-app` from the repository root. The [pseudo-terminal test](../../applications/tn-app/tests/terminal.py) uses Python 3.11 or newer. The [acceptance scenarios](../../features/applications/local_applications.feature) run the binary with an empty environment in a fresh directory. With the [offline launcher](../../tests/sandbox/README.md) installed, use `~/.local/bin/tn-ipc-test spec features/applications/local_applications.feature`.

Use `cargo test --locked --offline -p tn-app --all-features` for the [worker failure tests](../../applications/tn-app/tests/failure.py). The [restricted trial](../../experiments/local-applications/README.md#test-a-restricted-worker) checks the actual worker separately. The [offline screening test](../../experiments/local-applications/README.md#check-the-offline-screening) runs both guests on both sources with a locked agent and virtual devices.
