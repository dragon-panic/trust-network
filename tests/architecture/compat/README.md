# Independent compatibility host

Use the [prebuilt application checks](../../sandbox/README.md#check-local-applications) and select `apps compat` to run the comparison without rebuilding.

## Compare two hosts

The [handoff notes](../../../guest-kit/compat/README.md) describe the [cases and synthetic responses](../../../guest-kit/compat/cases.json). Run from the repository root after caching the desktop dependencies and running `cargo fetch --locked --manifest-path tests/architecture/compat/Cargo.toml`. The independent [headless host](src/main.rs) has its own generated binding, admission checks, state transitions and policy. It loads the same pinned bytes in-process. The Linux desktop runs its guests in restricted processes. Both use Wasmtime.

```sh
compat=tests/architecture/compat
python3 -B runtime/tn-app/linux/install.py --target-dir target/tn-desktop --build-only
cargo build --locked --offline --release --target-dir target/tn-desktop \
  --manifest-path "$compat/Cargo.toml" -p tn-compat
python3 -B "$compat/compare.py" target/tn-desktop/release
python3 -B "$compat/bundle.py" target/tn-desktop/compat.tar
```

The driver repeats the signed terminal cases with [Automatic and Economical worker limits](../../../docs/applications/tn-app.md#give-an-application-more-room) and compares both observations with the headless result. It uses a temporary copy of the terminal installation for the two restricted declarations. It checks that the read-only editor cannot save and that Resources cannot list. Neither case should prompt or reach the service. The [headless policy tests](src/limits.rs) also cover mismatched scopes, unsupported operations and expired or foreign references. Run the headless tests alone with `cargo test --locked --offline --release --manifest-path tests/architecture/compat/Cargo.toml`.

The driver checks each guest observation against the expected outcome and the other host. The last command writes a deterministic tar archive for another host author. It includes the standalone Rust guest kit, WIT, case data, instructions, declarations, components, signed packages and [offline A2UI checks](../../../guest-kit/compat/a2ui/README.md). Extract into an empty directory. With the pinned compiler and dependencies, run `./build.sh` and `./build.sh errand` there. Run `python3 -B compat/a2ui/check.py` to repeat the form cases. With a local Linux display, run `python3 -B compat/a2ui/producer.py /path/to/tn-app` in the same directory for a complete shopping exchange over two pipes.

In the extracted kit, run `python3 -B compat/a2ui/consumer.py` to reconstruct Notes and Publisher from the exported forms and return the Save and Post actions using only the kit's Python reader and schemas. `apps compat` runs all three scripts from a freshly extracted archive. The [signed exchange](../../application-runtime/a2ui_export.py) in `apps presentation` runs the same consumer on complete live forms from disposable installations. It compares the resulting controls against the trusted display stream and checks actual service records after a refusal, an approval and repeated input.

## Transfer a feed address

The [message checks](src/messages.rs) cover English constants and a single named text argument. The host checks the raw frame, the protected public group and the resolved defaults in that order. Direction isolates count against the byte limits. A public action on a whitespace-only draft keeps the form open. A work request with an empty entry ID from an unbound button receives a refusal and never reaches a service.

The [headless exercise](src/presentation.rs) opens the signed Publisher and Reader packages against the same WIT. Mira enters a multiline draft and declines the first request to show her feed link. On the next request the host supplies a synthetic address. Copying the read-only address leaves the draft intact. The host refuses activation or editing of the address control. Pasting the complete value into Jo's Reader causes no lookup. Only a current **Read public edition or work** activation proposes the exact address. This case runs in the headless host alone, without a system clipboard, network or publication service.

## Stop a local watch

Run `apps compat` for the additional [host-only subscription comparison](../../../guest-kit/compat/README.md#host-only-subscription). The launcher passes `--subscriptions` to the driver with a `test-interrupt` desktop. The normal desktop build above omits that test entry point. The [desktop trial](../../../runtime/tn-app/src/subscription_trial.rs) uses SDK polls with synthetic IDS replies. The [headless host](src/main.rs) tracks its own sessions. Both check the notices handed to a local sink, the actual polls and the last delivered cursor. Neither adds a guest operation.

Run `spec features/services/resource_access.feature` to check the [same stop](../../acceptance/resource_access.rs) against the IDS. A notice already in the host stays out of the sink. A fresh watch on the same circuit obtains it again under the original service grant.
