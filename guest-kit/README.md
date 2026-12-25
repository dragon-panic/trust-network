# Portable application guest kit

Copy this directory to build a Wasm application independently. The [example](example/src/lib.rs) draws one button. Each press increments a private counter. It needs only the host's core controls and state.

Use Linux x86-64 Rust 1.89.0 with the `wasm32-unknown-unknown` standard library installed. From this directory fetch the locked dependencies once, then build offline.

```sh
cargo fetch --locked
./build.sh
```

The [packer](pack/src/main.rs) checks for zero host and core imports and writes `target/hello.wasm`. An absolute `CARGO_TARGET_DIR` selects another output directory. The program exports `tn:host/application@1.0.0`.

To make your own controls, change the example and rebuild. The [binding macro](bindings.rs) generates the Rust event, view and effect types from the [sandbox world](wit-host/host.wit). The WIT path is relative to the component's Cargo manifest. Implement `Guest::step` on the type named in the macro. One turn takes private state and an event and returns a frame with updated state, controls and at most one proposed effect.

A host can refuse a proposal or reject a package entirely. The build produces an unsigned component. The [declaration](example/declaration.json) describes the example. No signing keys or installation policy travel with this kit.

## Try a local build

With a private, empty Linux installation of the Trust Network Application Host on your path, run these commands from the kit directory. Keep the key and profile outside the project. Use a new key directory for each application. The signing command works offline.

```sh
work=$(mktemp -d)
tn-app dev init "$work/key"
tn-app dev sign "$work/key" example/declaration.json target/hello.wasm 1 "$work/hello.tnapp"
tn-app releases inspect "$work/hello.tnapp"
```

Review your code and declaration. Compare the top-level `sha256` with the signing output and paste the full bundle digest from signing. Only the installation operator can approve a release. Approval applies across that installation.

```sh
printf 'Reviewed bundle SHA-256? '
read -r digest
tn-app releases approve "$work/hello.tnapp" "$digest" application
tn-app releases install "$work/hello.tnapp"
printf 'nav\nenter\nactivate 1\nquit\n' |
  TN_HOME="$work/participant" tn-app --profile "$work/profile" --shortcut Hello --line
```

Look for **Hello, 1**. Rebuild after editing, then sign with the same key directory, a higher number and a new output filename. Approve and install each new build explicitly. A new release starts with separate private state. Use `tn-app releases remove Hello` to withdraw it.

## Build an ordered form

[Errand](example/examples/errand.rs) keeps one shopping reminder in private state. Run the tests and build it from this directory.

```sh
cargo test --locked --offline -p tn-hello --example errand
./build.sh errand
```

The tests type **Café** into field 0, activate **Add to list** (17), reopen the guest and activate **Edit** (42). Edit restores the same text. After Add, the Today section contains three records in reading order. The Market list header counts as one, its item counts as another, and Edit follows the list.

Follow the example's `#[path]` to include [form.rs](form.rs) alongside the generated bindings. Pass `form::frame` your state and ordered parts. Wrap a single WIT control in `Part::One`. Use `Section`, `List` or `Details` with a caption and children for a group. The helper computes the spans, rejects empty groups and duplicate input IDs, and enforces the eight-level and 64-record limits. The host checks the complete frame, including text limits.

`Navigate(button, shortcut)` pairs the button with a shortcut supplied at open. `PublicFeed(post, text)` creates a top-level composer using the draft and action IDs in the guest's `PublicPost`. Both constructors include a binding. Neither proposes an effect. The host verifies the live relationship when an application proposes one.

To try Errand on a private installation, follow [the signing steps](#try-a-local-build) with a fresh key, [Errand's declaration](example/examples/errand.json), `target/errand.wasm` and a new bundle path. After installation, use `--shortcut Errand` in the line example and send `change 0 Café`, `activate 17` and `activate 42` after entering the guest. Its [A2UI projection](compat/a2ui/README.md#construct-a-form) uses `c0` for the field, `f0` for its value and `c17` for Add. The guest receives ordinary change and activation turns.

## Compare host behavior

The [synthetic cases](compat/cases.json) and [host exercise](compat/README.md) describe an editor and a caller exchanging a reference. The full Trust Network checkout contains the corresponding signed application fixtures and the independent host comparison.

For local form interchange, run `python3 -B compat/a2ui/check.py`. The [versioned A2UI subset](compat/a2ui/README.md) includes a shopping list and the complete Notes and Publisher forms. Run `python3 -B compat/a2ui/consumer.py` to reconstruct the forms and generate both actions offline.
