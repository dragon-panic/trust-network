# Local applications and offline screening

This standalone Cargo workspace builds pinned example guests and a worker. The [runner guide](../../docs/applications/tn-app.md#run-the-trusted-wasm-fixture) gives the build commands for the installed pair. The guest binaries are included so that running the trial offline needs only native Rust after the dependencies have been cached. Neither engine is a dependency of the main workspace.

The [portable host draft](../../docs/research/host-interface.md) has its own [WIT world](wit-host/host.wit). [Reproduce the portable guests](#reproduce-the-portable-guests) separately from the specialized fixtures.

## Rebuild the guest

Use the official Rust 1.89.0 release on Linux x86-64 with the `wasm32-unknown-unknown` standard library and Python 3.11 or newer. With rustup, run the following from the repository root. Only the toolchain installation and dependency fetch need network access.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.89.0
trial=experiments/local-applications
cargo fetch --locked --manifest-path "$trial/Cargo.toml"
"$trial/rebuild.sh"
```

[rebuild.sh](rebuild.sh) compiles the [list](guest/src/lib.rs) and [screening](screening/src/lib.rs) guests. It checks both components and the core list module byte for byte against the [fixtures](fixtures/) and the [list](fixtures/list.sha256) and [screening](fixtures/screening.sha256) digests. Use `--update` only to deliberately replace all three binaries after reviewing source and dependency changes. A matching digest detects a changed fixture within a trusted checkout. It conveys no publisher authority.

The [WIT package](wit/list.wit) exports one interface. The Rust guest uses [generated bindings](https://component-model.bytecodealliance.org/language-support/building-a-simple-component/rust.html). The [packer](pack/src/main.rs) checks every core import section and the outer component import section. The encoder's nested adapter receives the guest's types and step function internally. There is no WASI adapter. The [Wasmtime worker](worker/src/component.rs) generates its own binding from the same file and uses an empty linker.

A call supplies the previous validated view and one event. Only an activation may propose presentation. Every call gets a fresh store and instance. The worker retains the compiled component across calls. Each pipe frame is a little-endian 32-bit length and at most 256 KiB of JSON. A request holds the previous view or null and an event. A response holds a proposed view and optional item, or null for a rejected event. The worker sends `TNA1` after initialization. The host budgets two seconds for startup and compilation and 250 ms per call, including both directions of pipe I/O. The comparison builds have no OS policy.

## Repeat the comparison

From the root with both Cargo workspaces cached, run the [measurement driver](measure.py). It uses temporary build directories and Linux procfs.

```sh
mkdir -p target
python3 experiments/local-applications/measure.py > target/local-applications.json
```

The driver runs [verify.py](verify.py) for both workers. It uses a [trace](fixtures/trace.json) with out-of-order row IDs and an item above the range of exact integers in an IEEE 754 double. It checks two sessions, a fresh process per event, malformed frames, the native line transcript and keyboard input on a pseudo-terminal. To check an existing installation directly, pass the directory holding `tn-app` and `tn-worker` to `verify.py`.

To build only the Wasmi comparison, follow the runner guide in a separate target directory and add `--no-default-features --features interpreter` to the worker build. The same host flag selects the trial worker. Wasmi runs a core module containing the [same guest logic](guest/src/lib.rs) and a [buffer adapter](guest/src/core_adapter.rs). The [interpreter](worker/src/interpreter.rs) bounds both copies and rejects imports. This is a separate calling convention. See the [measurements and tradeoffs](../../docs/experiments/local-applications.md).

## Test a restricted worker

Use the [offline launcher](../../tests/sandbox/README.md) with a C compiler and libseccomp headers installed. From the repository root, exercise the OS policy and runtime limits separately.

```sh
~/.local/bin/tn-ipc-test experiment experiments/local-applications/isolation.py
cargo test --manifest-path experiments/local-applications/Cargo.toml --locked --offline --release -p tn-worker --features restricted -- --nocapture
```

The [isolation driver](isolation.py) builds the [probe](worker/probe.c) against the [worker policy](worker/policy.c), then runs the component trial under that policy. The Rust tests measure fuel, force a trap and test memory limits. They run in the test process so they exercise the engine independently of the OS policy.

The `restricted` feature applies to Wasmtime. It requires Linux, anonymous standard I/O pipes and permission to install a seccomp filter. It exits if setup fails. The ordinary measurement builds intentionally omit this feature. The operator controls the installed host and worker. The signed trial requires an additional startup marker from a restricted build. A substituted executable could imitate it. See the [scope of the checks](../../docs/experiments/local-applications.md#worker-limits) before interpreting them.

## Check the signed fixture

Use the [signed pair](../../docs/applications/tn-app.md#open-a-signed-developer-fixture), Python 3.11 or newer and OpenSSL 3. From the repository root, the following checks need no network.

```sh
trial=experiments/local-applications
python3 "$trial/sign.py"
python3 "$trial/signed.py" target/tn-signed/release
python3 "$trial/measure.py" --signed > target/signed-results.json
```

[sign.py](sign.py) reproduces all four packages without modifying them. Use `--update` to replace them after rebuilding reviewed guests. The developer signing seed comes from [RFC 8032 test 1](https://www.rfc-editor.org/rfc/rfc8032#section-7.1). The [loader](../../applications/tn-app/src/release.rs) independently pins the public key. This key is public test material. It cannot authenticate a real publisher.

The private package consists of a 64-byte Ed25519 signature, a four-byte little-endian manifest length, the exact UTF-8 JSON manifest (at most 4 KiB) and one binary component (at most 1 MiB). Sign the ASCII bytes of `tn-local-fixture-v1`, a zero byte and the exact manifest. The manifest names the application, publisher key, component length and SHA-256 digest, interface version, state format and requested features. The host [verifies strictly](https://docs.rs/ed25519-dalek/2.2.0/ed25519_dalek/struct.VerifyingKey.html#method.verify_strict) and checks the bytes from the same read. There are no filenames inside the package.

In `--load` mode the restricted worker writes `TNR1` after policy setup. The host sends a four-byte little-endian length followed by the verified component. The worker checks the bytes against the compiled-in fixture list, checks the world and instantiates with an empty linker before it sends `TNA1`. Only then can the first list cross the pipe.

[signed.py](signed.py) replaces the package during approval, exercises restart, checks unknown and altered signatures, rejects invalid declarations and attempts to substitute a different signed component and an unrestricted worker. [isolation.py](isolation.py) includes these checks. The measurement command builds a fresh signed pair and includes the package in installed bytes.

## Check the offline screening

With the [media prerequisites](media/README.md) installed, run the three checks together from the repository root. The [offline launcher](../../tests/sandbox/README.md) supplies disposable storage, working Unix sockets and a build of the workspace. It disables IP sockets. The combined run also exercises the OS policies and media workers independently.

```sh
/home/dragon/.local/bin/tn-ipc-test experiment experiments/local-applications/isolation.py experiments/local-applications/media/test.py experiments/local-applications/offline.py
```

[offline.py](offline.py) also runs on its own under the launcher. It uses [prepare.py](prepare.py) to create two memberships and an encrypted cache. It imports Jo’s disposable key into the agent, verifies the key count, locks it and checks that the agent is unavailable. Then it moves the lab out of reach of the configured paths and fingerprints its files and the vault.

Both signed components run with two files and with two cached editions. The test checks refusal, approval, pause, resume, seek, stop and exit. It exercises keyboard seeking on the long film, then plays the whole film with virtual devices. A file watch checks that refusing playback leaves the share unread. The cold seek also runs directly against the source with the opening block withheld. After playback the original file hashes must match and Jo must still have 9,800 credits.

Follow the [desktop walkthrough](../../docs/applications/tn-app.md#play-cached-kerux-films-offline) to watch the films. See [results and limits](../../docs/experiments/local-applications.md#offline-screening).

## Verify Files and Viewer

Follow the [installation and walkthrough](../../docs/applications/files.md). With the guest toolchain above, run `experiments/local-applications/rebuild-resources.sh` to check the Files and Viewer components, then `python3 experiments/local-applications/sign.py` to check all four packages. The test developer key is public.

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/files.py
```

The [trial](files_trial.py) creates two participant installations, independent Files and Viewer workers, three personas and a visitor. It uses a real agent and finite operator decisions. A temporary IDS revision limit separates acceptance of the data from acceptance of the description. Restoring the encrypted queue at the same installation exercises an identical retry and a superseding edit.

## Build the photo fixtures

Use the [same pinned Rust toolchain](#rebuild-the-guest) from the repository root. The [build script](rebuild-photo.sh) builds the [Crop sample](crop/) twice. The `clip` feature selects the 1.4 behavior. The [Square guest](square/) builds independently against the same WIT, with no manual input. Each build must match its corresponding component and SHA-256 file. The packer rejects imports. The host and restricted worker each pin executable bytes.

```sh
experiments/local-applications/rebuild-photo.sh
cargo test --locked --offline -p tn-app --lib --features files
ipc="$HOME/.local/bin/tn-ipc-test"
"$ipc" experiment experiments/local-applications/photo.py experiments/local-applications/releases.py
```

[Preview and installation](../../docs/applications/tn-app.md#inspect-and-install-the-crop-trial) use the same [inspector](../../applications/tn-app/src/kit.rs). The file consists of `TNP1`, a four-byte big-endian length, a signed JSON manifest and the concatenated component, WIT, ramp, guide and example. Each dependency has its own encrypted stream. The header and five streams form one signed Merkle edition. A direct attachment needs no tracker or keys. A link includes the signed IDS record, public key material for the streams and a separately approved tracker context. Never use this distribution method for a private item.

[photo.py](photo.py) exercises the restricted worker with both releases. [releases.py](releases.py) runs the multi-process [release scenario](../../features/applications/merkle_releases.feature) and [resource actions](../../features/applications/resource_actions.feature) with worker launches enabled. It also checks the [curator paths](../../features/applications/knowledge_gardens.feature). Running the release feature alone exercises delivery, inspection and consent without a Wasm runtime. The trial interface is private. Keep third-party bundles and media disabled pending [independent review](../../plans/local-applications.md#safety-criteria-before-running-third-party-bundles).

## Check Panels and the simulated parts desk

The [guest build](rebuild-photo.sh) also checks the [Panels estimator](estimator/) and its private [WIT](wit-estimator/estimate.wit). The release contains the interface, a CSV of part names, a guide and a sample estimate alongside the executable. Unit prices come from a separate supplier publication. Run the [driver](estimator.py) after caching both Rust workspaces and installing the [offline launcher](../../tests/sandbox/README.md).

```sh
"$HOME/.local/bin/tn-ipc-test" experiment experiments/local-applications/estimator.py
```

The driver enables the restricted component for both scenarios. The corresponding features on their own use the host's checked arithmetic to exercise the catalog, agent and order paths without installing Wasmtime. The [simulated supplier](parts.py) uses Python, SQLite and the independent [signature implementation](../../interop/wire.py). [Try a local calculation](../../docs/applications/tn-app.md#estimate-with-a-downloaded-price-catalog).

## Export a standalone editor kit

With the guest toolchain selected and dependencies cached, create a new directory outside the checkout.

```sh
kit="$(mktemp -d)/editor"
python3 experiments/local-applications/export-photo.py "$kit"
(cd "$kit" && ./build.sh && test "$(sha256sum editor.wasm | cut -d ' ' -f1)" = "$(cut -d ' ' -f1 fixtures/crop-1.3.sha256)")
```

The [exporter](export-photo.py) copies only the sample, packer, private interface, digest and build inputs. It includes [instructions for an independent developer](photo-kit.md). The exported directory has no runtime, signing material, second implementation or access to an installation. A clean rebuild of the sample checks the kit. Record independent authorship and host results separately before considering a public interface.

## Reproduce the portable guests

Use the [Rust 1.89.0 toolchain](#rebuild-the-guest) with the Wasm standard library, OpenSSL and Python 3.11 or newer. From the repository root run `experiments/local-applications/rebuild-desktop.sh`. It uses each fixture feature separately, checks imports with the packer, compares component bytes and reproduces the signed [declarations](desktop_packages.py) using the public test key. Use `--update` only after inspection. Rebuild **both** installed programs after changing the pins.

The [WIT](wit-host/host.wit) generates [guest](desktop/src/lib.rs) and [worker](worker/src/component.rs) bindings. [Shortcuts](desktop/src/shortcuts.rs) assigns its own button numbers. The [host](../../applications/tn-app/src/desktop/sandbox.rs) checks declaration bytes, signature, digest and frame before applying a proposal. Use the [installation exercise](../../docs/applications/tn-app.md#install-the-restricted-desktop-fixtures) for the real worker, line transcript, replacement and pseudo-terminal checks.

## Compare two hosts

The [handoff notes](compat/README.md) describe the [cases and synthetic responses](compat/cases.json). Run from the repository root after caching the dependencies of both workspaces. The independent [headless host](compat/src/main.rs) has its own generated binding, admission checks, state transitions and policy. It loads the same pinned bytes in-process. The Linux desktop runs its guests in restricted processes. Both use Wasmtime.

```sh
trial=experiments/local-applications
"$trial/build-desktop.sh"
cargo build --locked --offline --release --target-dir target/tn-desktop \
  --manifest-path "$trial/Cargo.toml" -p tn-compat
python3 -B "$trial/compat/compare.py" target/tn-desktop/release
python3 -B "$trial/compat/bundle.py" target/tn-desktop/compat.tar
```

The driver checks each observation against the expected outcome and the other host. The last command writes a deterministic tar archive for another host author. It includes only the WIT, case data, instructions, declarations, components and signed packages. It contains no terminal commands or process protocol.
