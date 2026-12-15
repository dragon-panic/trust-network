# Local applications and offline screening

This standalone Cargo workspace builds four pinned example guests and a worker. The [runner guide](../../docs/applications/tn-app.md#run-the-trusted-wasm-fixture) gives the build commands for the installed pair. The guest binaries are included so that running the trial offline needs only native Rust after the dependencies have been cached. Neither engine is a dependency of the main workspace.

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

In `--load` mode the restricted worker writes `TNR1` after policy setup. The host sends a four-byte little-endian length followed by the verified component. The worker checks the bytes against the two compiled-in components, checks the world and instantiates with an empty linker before it sends `TNA1`. Only then can the first list cross the pipe.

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
