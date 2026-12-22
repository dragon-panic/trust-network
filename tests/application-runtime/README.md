# Application runtime checks

The [guest kit](../../applications/guest-kit/) builds signed examples for the [portable host](../../docs/architecture/host-interface.md). The [Linux installation](../../applications/tn-app/linux/) runs reviewed components in restricted workers. A separate [comparison host](../architecture/compat/README.md#compare-two-hosts) uses independent bindings. The checks use reviewed components, so you can run them without a Wasm compilation target. See [reproducing desktop packages](../../applications/guest-kit/releases.md) to rebuild the components.

## Run a focused check

From the repository root, [install the current IPC launcher](../sandbox/README.md#install-a-trusted-copy) and cache the dependencies for the Linux installer, [media](media/README.md) and comparison host. Prepare the programs once, then choose a check.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" --timings apps
```

The default drives signed Panels, Crop, Square, Player, Screenings and publication components with scripted replies. It needs no supplier or playback delay. Try `apps forms` for just the price and image forms. Choose `apps installed` for desktop and package changes, `apps integration` for note, purchase and publication recovery, or `apps story` for a single two-installation invitation.

For the [publishing workflow](../../docs/applications/tn-app.md#publish-a-post-and-a-recording-together), select `apps mixed community` to follow a mixed edition and change community membership. Use `apps text-playlist playlist` for private lists with and without a video player.

The [full list](../sandbox/README.md#check-local-applications) includes explicit real-clock, isolation and economic trials. The commands below reuse the prepared programs. Rebuild with `--apps` after changing compiled inputs or reviewed packages.

## Check installed helpers

For repeated tests [prepare the application programs](../sandbox/README.md#check-local-applications) and run `apps` for the worker contracts, `apps installed` for desktop state or `apps helpers` for the installation boundary. The commands below also check the standalone installer.

Use the [Linux prerequisites](../../applications/tn-app/linux/) including playback dependencies. Run from the repository root. The second installation uses SDL virtual devices.

```sh
work=$(mktemp -d)
python3 -B applications/tn-app/linux/install.py "$work/text"
python3 -B applications/tn-app/linux/install.py "$work/player" --test-devices
python3 -B tests/application-runtime/contracts.py "$work/text"
python3 -B tests/application-runtime/restart.py "$work/text"
python3 -B tests/application-runtime/images.py "$work/text"
python3 -B tests/application-runtime/releases.py "$work/text"
python3 -B tests/application-runtime/installed.py "$work/text" "$work/player"
python3 -B tests/application-runtime/publications.py "$work/text"

python3 -B tests/application-runtime/player.py "$work/player"
python3 -B tests/application-runtime/desktop_check.py "$work/text"
python3 -B tests/application-runtime/activity_check.py "$work/player"
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps notes isolation media offline live
```

[installed.py](installed.py) passes a spare pipe into each restricted process and checks for EOF while the child is alive. It withholds and substitutes each helper in a scratch copy, watches the selected file for reads and kills a running presenter. The desktop traces stall and replace a guest, switch persona and check session ownership. The IPC run links [probe.c](probe.c) against both policies, checks the extra filter in the real processes and tests stalled and malformed decoder output in a separate fault build.

## Test a restricted worker

Use the [offline launcher](../sandbox/README.md) with a C compiler and libseccomp headers. Exercise the OS policy and runtime limits separately.

```sh
"$HOME/.local/bin/tn-ipc-test" apps isolation
cargo test --manifest-path applications/tn-app/linux/worker/Cargo.toml --locked --offline --release -p tn-worker -- --nocapture
```

The [driver](isolation.py) runs the [probe](probe.c) under both policies and checks the running Wasmtime worker. The worker requires Linux, anonymous pipes and a working seccomp filter. It exits if setup fails. The [engine tests](../../applications/tn-app/linux/worker/src/component.rs) measure fuel, force a trap and test memory limits independently. See [worker limits](../../docs/experiments/local-applications.md#worker-limits).

## Check the offline screening

With the [media prerequisites](media/README.md) installed, run the cached playback check from the repository root. The [offline launcher](../sandbox/README.md) supplies disposable storage, working Unix sockets and the verified programs. It disables IP sockets. Select `apps isolation` and `apps media` separately to check the OS policies and media workers.

```sh
"$HOME/.local/bin/tn-ipc-test" --timings apps offline
```

The [offline trial](offline.py) uses [screening.py](../fixtures/screening.py) to create two memberships and an encrypted cache. It imports Jo’s disposable key into the agent, verifies the key count, locks it and checks that the agent is unavailable. Then it moves the lab out of reach of the configured paths and fingerprints its files and the vault.

Both signed components run with two files and with two cached editions. The test checks refusal, approval, pause, resume, seek, stop and exit. Each replay must start at zero. The indexed film has two two-second cuts. The keyboard seeks to the second cut. The line interface seeks inside that cut and plays the final second to completion on virtual devices. A file watch checks that refusing playback leaves the share unread. The cold seek also runs directly against the source with the opening block withheld. After playback the original file hashes must match and Jo must still have 9,800 credits.

For a device timing check, run `"$HOME/.local/bin/tn-ipc-test" --timings apps offline-full`. This finishes each replay and checks every second of a continuous 40-second screening. The direct source check seeks to ten seconds. The walkthrough and decoder comparison also keep their original 40-second fixture.

Follow the [desktop walkthrough](../../docs/applications/tn-app.md#play-a-selection-in-the-desktop) to watch the films. See [results and limits](../../docs/experiments/local-applications.md#offline-screening).

## Check a live screening

Use the same [media prerequisites](media/README.md) and [IPC launcher](../sandbox/README.md). The [live exercise](live.py) opens the installed Screenings package with virtual devices and separate local service processes.

```sh
"$HOME/.local/bin/tn-ipc-test" apps live
```

The first screening checks catalog disclosure, admission and the archive allowance. It changes the price during approval and interrupts a real delivery. The independent service fixture checks the viewer's receipts, the archive debit, clearing after two filings, the seek checkpoint and withdrawal. The second screening verifies an indexed membership, a change from three signed household offers to two, an edition-wide cap and replay from paid blocks. See the [host controls](../../docs/applications/tn-app.md#check-metered-delivery-in-the-service-lab).

## Verify Files and Viewer

Follow the [installation and walkthrough](../../docs/applications/files.md). With the [guest toolchain](../../applications/guest-kit/releases.md#rebuild-the-guest), run `applications/guest-kit/rebuild-desktop.sh` to compare the Files and Viewer components and signed packages alongside the other desktop applications. The test developer key is public.

```sh
"$HOME/.local/bin/tn-ipc-test" apps files
```

The [trial](files.py) creates two participant installations, independent Files and Viewer workers, three personas and a visitor. It uses a real agent and finite operator decisions. A temporary IDS revision limit separates acceptance of the data from acceptance of the description. Restoring the encrypted queue at the same installation exercises an identical retry and a superseding edit.

## Verify publications and reader replacement

```sh
"$HOME/.local/bin/tn-ipc-test" apps publications story
```

[Publication recovery](reader_services.py) drops the host after IDS acceptance, inspects the exact revision independently and exercises direct and mirrored reads, signed reviews, private follows, saved copies and offline extraction. With Archive enabled it also checks a nine-entry Merkle selection, interrupts release and suspension, and counts orders across a reader change and a reorder. [The invitation](combined.py) uses two installations with separate vaults and the same network attachment. The short story uses Sidebar, Notes and a one-second clip. Use `apps matrix` to run all four Home and editor combinations against local services with four-second playback. The faster `apps roundtrip` checks all four with scripted service replies. The operator and agent receive finite test answers. Run these only through the IPC launcher.

## Check Panels and the simulated parts desk

The [guest build](../../applications/guest-kit/rebuild-desktop.sh) also checks the [Panels estimator](../../applications/guest-kit/panels/) and the shared [WIT](../../applications/guest-kit/wit-host/host.wit). The release contains the interface, a CSV of part names, a guide and a sample estimate alongside the executable. Unit prices come from a separate supplier publication. Run the [driver](economics.py) after caching both Rust workspaces and installing the [offline launcher](../sandbox/README.md).

```sh
"$HOME/.local/bin/tn-ipc-test" apps economics orders-full
```

The economics driver compares signed supplier quotes with local calculations and exercises the full order journal. For the shorter `apps orders` check, the desktop refuses a changed price, reserves one unit, loses the purchase reply and reconciles the signed receipt. The [full desktop trial](orders.py) uses the installed desktop and scoped agent to approve each instruction, lose replies, reject altered receipts and recover the results after restart. The corresponding features on their own skip the quote benchmark and use the host's checked arithmetic to exercise the catalog, agent and order paths without installing Wasmtime. The [simulated supplier](../fixtures/parts.py) uses Python, SQLite and the independent [signature implementation](../../interop/wire.py). [Try a local calculation](../../docs/applications/tn-app.md#estimate-with-a-downloaded-price-catalog).
