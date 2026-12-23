# Portable application guest kit

Copy this directory to build a Wasm application independently. The [example](example/src/lib.rs) draws one button. Each press increments a private counter. It needs only the host's core controls and state.

Use Linux x86-64 Rust 1.89.0 with the `wasm32-unknown-unknown` standard library installed. From this directory fetch the locked dependencies once, then build offline.

```sh
cargo fetch --locked
./build.sh
```

The [packer](pack/src/main.rs) checks for zero host and core imports and writes `target/hello.wasm`. An absolute `CARGO_TARGET_DIR` selects another output directory. The program exports `tn:host-trial/application@0.12.0`.

To make your own controls, change the example and rebuild. The [binding macro](bindings.rs) generates the Rust event, view and effect types from the [sandbox world](wit-host/host.wit). The WIT path is relative to the component's Cargo manifest. Implement `Guest::step` on the type named in the macro. One turn takes private state and an event and returns a frame with updated state, controls and at most one proposed effect.

A host can refuse a proposal or reject a package entirely. The example builds an unsigned component. Installation requires separate signing and approval of the exact release. No signing keys or installation policy travel with this kit.

The [synthetic cases](compat/cases.json) and [host exercise](compat/README.md) describe an editor and a caller exchanging a reference. The full Trust Network checkout contains the corresponding signed application fixtures and the independent host comparison.
