# Portable application guest kit

The [reviewed packages](fixtures/) include the signed release, its component and its declaration. The Linux installer checks the release digest against its own review list. Rebuilding or signing a new package does not admit it.

Copy this directory to a new location. Use the official Linux x86-64 Rust 1.89.0 release with the wasm32-unknown-unknown standard library. Fetch the locked dependencies once. Run from this directory.

```sh
cargo fetch --locked
./build.sh
```

The offline build writes `target/notes.wasm` and `target/caller.wasm`. Set an absolute `CARGO_TARGET_DIR` to change the output location. To build a single example use `./build.sh notes`. The other targets are caller, sidebar, shortcuts, quill, publisher, resources, sessions, files, viewer, wave, player, screenings, reader, gazette, crop-previous, crop, square and panels. The [three file guests](desktop/src/files.rs) share a view, with organization enabled only in Files.

Start with the [sandbox world](wit-host/host.wit), [Notes](desktop/src/lib.rs) and [Caller](desktop/src/publisher.rs). Each example implements a turn using private state and one event. The [packer](pack/src/main.rs) rejects imports. The [synthetic cases](compat/cases.json) and [host exercise](compat/README.md) describe the expected observations for the editor and caller. The [fixture signer](sign.py) uses a public test seed that anyone can reproduce. Never use it to identify a publisher. The kit contains no admission policy, runtime or service credentials. See [reproducing desktop packages](releases.md) to check the releases or export an editor kit without signing tools.
