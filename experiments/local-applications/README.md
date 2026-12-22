# Local applications and offline screening

The [guest kit](../../applications/guest-kit/) builds signed examples for the [portable host](../../docs/architecture/host-interface.md). The [Linux installation](../../applications/tn-app/linux/) runs reviewed components in restricted workers. A separate [comparison host](#compare-two-hosts) uses independent bindings. Running prebuilt examples requires only native Rust with cached dependencies.

## Run a focused check

From the repository root, [install the current IPC launcher](../../tests/sandbox/README.md#install-a-trusted-copy) and cache the dependencies for the Linux installer, [media](media/README.md) and comparison host. Prepare the programs once, then choose a check.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" --timings apps
```

The default drives signed Panels, Crop, Square, Player, Screenings and publication components with scripted replies. It needs no supplier or playback delay. Try `apps forms` for just the price and image forms. Choose `apps installed` for desktop and package changes, `apps integration` for note, purchase and publication recovery, or `apps story` for a single two-installation invitation.

The [full list](../../tests/sandbox/README.md#check-local-applications) includes explicit real-clock, isolation and economic trials. The commands below reuse the prepared programs. Rebuild with `--apps` after changing compiled inputs or reviewed packages. Use `experiment` with a script path when testing the source build itself.

## Rebuild the guest

Use Rust 1.89.0 on Linux x86-64, Python 3.11 or newer and OpenSSL 3. Install the target and fetch dependencies once with network access. Run from the repository root.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.89.0
trial=experiments/local-applications
cargo fetch --locked --manifest-path "$trial/Cargo.toml"
cargo fetch --locked --manifest-path applications/guest-kit/Cargo.toml
"$trial/rebuild-desktop.sh"
```

[rebuild-desktop.sh](rebuild-desktop.sh) compares the [portable releases](../../applications/guest-kit/fixtures/), including [Player and Screenings](../../applications/guest-kit/desktop/src/player.rs), byte for byte. The [packer](../../applications/guest-kit/pack/src/main.rs) rejects imports. See [release declarations](#reproduce-the-portable-guests) and [installation review](../../applications/tn-app/linux/#release-admission) before replacing a fixture.

## Repeat the comparison

Use a fresh text [installation](../../docs/applications/tn-app.md#take-a-seat) with `bin` set to the installed directory. The [desktop driver](measure_desktop.py) measures launches, selections, idle CPU, worker counts and peak memory with a pseudo-terminal and Linux procfs.

```sh
python3 -B experiments/local-applications/measure_desktop.py "$bin" > target/local-applications.json
```

Compare the results with the [installed Player and earlier trials](../../docs/experiments/local-applications.md#installed-player). The original Wasmi and Wasmtime comparison used a retired List interface. The retained results describe that build.

## Test a restricted worker

Use the [offline launcher](../../tests/sandbox/README.md) with a C compiler and libseccomp headers. Exercise the OS policy and runtime limits separately.

```sh
"$HOME/.local/bin/tn-ipc-test" apps isolation
cargo test --manifest-path applications/tn-app/linux/worker/Cargo.toml --locked --offline --release -p tn-worker -- --nocapture
```

The [driver](isolation.py) runs the [probe](../../tests/application-runtime/probe.c) under both policies and checks the running Wasmtime worker. The worker requires Linux, anonymous pipes and a working seccomp filter. It exits if setup fails. The [engine tests](../../applications/tn-app/linux/worker/src/component.rs) measure fuel, force a trap and test memory limits independently. See [worker limits](../../docs/experiments/local-applications.md#worker-limits).

## Check the signed fixture

With the installed pair above and OpenSSL 3, run

```sh
python3 -B experiments/local-applications/desktop_packages.py
python3 -B tests/application-runtime/player.py "$bin"
python3 -B tests/application-runtime/releases.py "$bin"
```

[desktop_packages.py](desktop_packages.py) reproduces the signed packages from the components. The developer signing seed comes from [RFC 8032 test 1](https://www.rfc-editor.org/rfc/rfc8032#section-7.1). Anyone can use that key. The [package checks](../../crates/trust-app-runtime/src/admission.rs) and [installation record](../../applications/tn-app/linux/#release-admission) constrain the exact bytes allowed to run.

The worker writes `TNR2` after policy setup. The host sends the verified package prefixed by a four-byte little-endian length. The worker checks the approved bytes, checks the world and instantiates with an empty linker before returning `TNA1`. Each subsequent frame carries at most 256 KiB of JSON. Each call uses a fresh store and instance while the worker retains the compiled component.

The [replay](../../tests/application-runtime/player.py) compares Player and Screenings across restarts, rejects malformed frames and tests altered releases. The [installation checks](../../tests/application-runtime/installed.py) change the package during approval and exercise helper substitution.

## Check the offline screening

With the [media prerequisites](media/README.md) installed, run the cached playback check from the repository root. The [offline launcher](../../tests/sandbox/README.md) supplies disposable storage, working Unix sockets and the verified programs. It disables IP sockets. Select `apps isolation` and `apps media` separately to check the OS policies and media workers.

```sh
"$HOME/.local/bin/tn-ipc-test" --timings apps offline
```

The [offline trial](offline.py) uses [prepare.py](prepare.py) to create two memberships and an encrypted cache. It imports Jo’s disposable key into the agent, verifies the key count, locks it and checks that the agent is unavailable. Then it moves the lab out of reach of the configured paths and fingerprints its files and the vault.

Both signed components run with two files and with two cached editions. The test checks refusal, approval, pause, resume, seek, stop and exit. Each replay must start at zero. The indexed film has two two-second cuts. The keyboard seeks to the second cut. The line interface seeks inside that cut and plays the final second to completion on virtual devices. A file watch checks that refusing playback leaves the share unread. The cold seek also runs directly against the source with the opening block withheld. After playback the original file hashes must match and Jo must still have 9,800 credits.

For a device timing check, run `"$HOME/.local/bin/tn-ipc-test" --timings apps offline-full`. This finishes each replay and checks every second of a continuous 40-second screening. The direct source check seeks to ten seconds. The walkthrough and decoder comparison also keep their original 40-second fixture.

Follow the [desktop walkthrough](../../docs/applications/tn-app.md#play-a-selection-in-the-desktop) to watch the films. See [results and limits](../../docs/experiments/local-applications.md#offline-screening).

## Check a live screening

Use the same [media prerequisites](media/README.md) and [IPC launcher](../../tests/sandbox/README.md). The [live exercise](live.py) opens the installed Screenings package with virtual devices and separate local service processes.

```sh
"$HOME/.local/bin/tn-ipc-test" apps live
```

The first screening checks catalog disclosure, admission and the archive allowance. It changes the price during approval and interrupts a real delivery. The independent service fixture checks the viewer's receipts, the archive debit, clearing after two filings, the seek checkpoint and withdrawal. The second screening verifies an indexed membership, a change from three signed household offers to two, an edition-wide cap and replay from paid blocks. See the [host controls](../../docs/applications/tn-app.md#check-metered-delivery-in-the-service-lab).

## Verify Files and Viewer

Follow the [installation and walkthrough](../../docs/applications/files.md). With the guest toolchain above, run `experiments/local-applications/rebuild-desktop.sh` to compare the Files and Viewer components and signed packages alongside the other desktop applications. The test developer key is public.

```sh
"$HOME/.local/bin/tn-ipc-test" apps files
```

The [trial](files_trial.py) creates two participant installations, independent Files and Viewer workers, three personas and a visitor. It uses a real agent and finite operator decisions. A temporary IDS revision limit separates acceptance of the data from acceptance of the description. Restoring the encrypted queue at the same installation exercises an identical retry and a superseding edit.

## Verify publications and reader replacement

```sh
"$HOME/.local/bin/tn-ipc-test" apps publications story
```

[Publication recovery](publications.py) drops the host after IDS acceptance, inspects the exact revision independently and exercises direct and mirrored reads, signed reviews, private follows, saved copies and offline extraction. With Archive enabled it also checks a nine-entry Merkle selection, interrupts release and suspension, and counts orders across a reader change and a reorder. [The invitation](combined.py) uses two installations with separate vaults and the same network attachment. The short story uses Sidebar, Notes and a one-second clip. Use `apps matrix` to run all four Home and editor combinations against local services with four-second playback. The faster `apps roundtrip` checks all four with scripted service replies. The operator and agent receive finite test answers. Run these only through the IPC launcher.

## Build the photo fixtures

Use the [same pinned Rust toolchain](#rebuild-the-guest) from the repository root. The [build script](rebuild-desktop.sh) builds the [Crop sample](../../applications/guest-kit/crop/) twice. The `clip` feature selects the 1.4 behavior. The [Square guest](../../applications/guest-kit/square/) builds independently against the same WIT, with no manual input. Each build must match its corresponding component and signed package. The packer rejects imports. The host and restricted worker each pin executable bytes.

```sh
experiments/local-applications/rebuild-desktop.sh
cargo test --locked --offline -p tn-app --lib
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" apps images distribution
```

[Preview and installation](../../docs/applications/tn-app.md#inspect-and-install-the-crop-trial) use the same [inspector](../../applications/tn-app/src/kit.rs). The file consists of `TNP1`, a four-byte big-endian length, a signed JSON manifest and the concatenated signed portable release, WIT, ramp, guide and example. Each dependency has its own encrypted stream. The header and five streams form one signed Merkle edition. A direct attachment needs no tracker or keys. A link includes the signed IDS record, public key material for the streams and a separately approved tracker context. Never use this distribution method for a private item.

[photo.py](photo.py) exercises the restricted worker with both releases. [releases.py](releases.py) runs the multi-process [release scenario](../../features/applications/merkle_releases.feature) and [resource actions](../../features/applications/resource_actions.feature) with worker launches enabled. It also checks the [curator paths](../../features/applications/knowledge_gardens.feature). Running the release feature alone exercises delivery, inspection and consent without a Wasm runtime. Keep third-party bundles and media disabled pending [independent review](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles).

## Check Panels and the simulated parts desk

The [guest build](rebuild-desktop.sh) also checks the [Panels estimator](../../applications/guest-kit/panels/) and the shared [WIT](../../applications/guest-kit/wit-host/host.wit). The release contains the interface, a CSV of part names, a guide and a sample estimate alongside the executable. Unit prices come from a separate supplier publication. Run the [driver](estimator.py) after caching both Rust workspaces and installing the [offline launcher](../../tests/sandbox/README.md).

```sh
"$HOME/.local/bin/tn-ipc-test" apps economics orders-full
```

The economics driver compares signed supplier quotes with local calculations and exercises the full order journal. For the shorter `apps orders` check, the desktop refuses a changed price, reserves one unit, loses the purchase reply and reconciles the signed receipt. The [full desktop trial](orders.py) uses the installed desktop and scoped agent to approve each instruction, lose replies, reject altered receipts and recover the results after restart. The corresponding features on their own skip the quote benchmark and use the host's checked arithmetic to exercise the catalog, agent and order paths without installing Wasmtime. The [simulated supplier](parts.py) uses Python, SQLite and the independent [signature implementation](../../interop/wire.py). [Try a local calculation](../../docs/applications/tn-app.md#estimate-with-a-downloaded-price-catalog).

## Export a standalone editor kit

With the guest toolchain selected and dependencies cached, create a new directory outside the checkout.

```sh
kit="$(mktemp -d)/editor"
python3 experiments/local-applications/export-photo.py "$kit"
(cd "$kit" && ./build.sh && sha256sum --check SHA256SUMS)
```

The [exporter](export-photo.py) copies both editor sources, packer, shared interface, digests and build inputs. It includes [instructions for an independent developer](photo-kit.md). The exported directory has no runtime, signing material or access to an installation. A clean rebuild of the sample checks the kit. Record independent authorship and host results separately before considering a public interface.

## Reproduce the portable guests

To build the editor and caller outside this checkout, follow the [standalone tutorial](../../docs/applications/portable-guest.md). It also runs both hosts against the rebuilt bytes.

Use the [Rust 1.89.0 toolchain](#rebuild-the-guest) with the Wasm standard library, OpenSSL and Python 3.11 or newer. From the repository root run `experiments/local-applications/rebuild-desktop.sh`. It uses each fixture feature separately, checks imports with the packer, compares component bytes and reproduces the signed [declarations](desktop_packages.py) using the public test key. Use `--update` only after inspection. Review the complete signed package digest before changing the [seed inventory](../../applications/tn-app/linux/reviewed.json). Existing installations can [update an approved release](../../docs/applications/portable-guest.md#install-another-editor) independently.

The [WIT](../../applications/guest-kit/wit-host/host.wit) generates [guest](../../applications/guest-kit/desktop/src/lib.rs) and [worker](../../applications/tn-app/linux/worker/src/component.rs) bindings. [Shortcuts](../../applications/guest-kit/desktop/src/shortcuts.rs) assigns its own button numbers. The [host](../../applications/tn-app/src/desktop/sandbox.rs) checks declaration bytes, signature, digest and frame before applying a proposal. Use the [installation exercise](../../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures) for the real worker, line transcript, replacement and pseudo-terminal checks.

## Compare two hosts

The [handoff notes](../../applications/guest-kit/compat/README.md) describe the [cases and synthetic responses](../../applications/guest-kit/compat/cases.json). Run from the repository root after caching the dependencies of both workspaces. The independent [headless host](compat/src/main.rs) has its own generated binding, admission checks, state transitions and policy. It loads the same pinned bytes in-process. The Linux desktop runs its guests in restricted processes. Both use Wasmtime.

```sh
trial=experiments/local-applications
"$trial/build-desktop.sh"
cargo build --locked --offline --release --target-dir target/tn-desktop \
  --manifest-path "$trial/Cargo.toml" -p tn-compat
python3 -B "$trial/compat/compare.py" target/tn-desktop/release
python3 -B "$trial/compat/bundle.py" target/tn-desktop/compat.tar
```

The driver checks each observation against the expected outcome and the other host. The last command writes a deterministic tar archive for another host author. It includes only the WIT, case data, instructions, declarations, components and signed packages. It contains no terminal commands or process protocol.
