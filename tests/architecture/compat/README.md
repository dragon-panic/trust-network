# Independent compatibility host

Use the [prebuilt application checks](../../sandbox/README.md#check-local-applications) and select `apps compat` to run the comparison without rebuilding.

## Compare two hosts

The [handoff notes](../../../applications/guest-kit/compat/README.md) describe the [cases and synthetic responses](../../../applications/guest-kit/compat/cases.json). Run from the repository root after caching the desktop dependencies and running `cargo fetch --locked --manifest-path tests/architecture/compat/Cargo.toml`. The independent [headless host](src/main.rs) has its own generated binding, admission checks, state transitions and policy. It loads the same pinned bytes in-process. The Linux desktop runs its guests in restricted processes. Both use Wasmtime.

```sh
compat=tests/architecture/compat
python3 -B applications/tn-app/linux/install.py --target-dir target/tn-desktop --build-only
cargo build --locked --offline --release --target-dir target/tn-desktop \
  --manifest-path "$compat/Cargo.toml" -p tn-compat
python3 -B "$compat/compare.py" target/tn-desktop/release
python3 -B "$compat/bundle.py" target/tn-desktop/compat.tar
```

The driver checks each observation against the expected outcome and the other host. The last command writes a deterministic tar archive for another host author. It includes only the WIT, case data, instructions, declarations, components and signed packages. It contains no terminal commands or process protocol.
