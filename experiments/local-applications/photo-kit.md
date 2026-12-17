# Build a private photo editor component

Use Rust 1.89.0 on Linux x86-64 with the `wasm32-unknown-unknown` target. From this directory, fetch dependencies once if they are absent from your Cargo cache. The remaining steps run offline.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.89.0
cargo fetch --locked
./build.sh
test "$(sha256sum editor.wasm | cut -d ' ' -f1)" = "$(cut -d ' ' -f1 fixtures/crop-1.3.sha256)"
```

The unmodified sample must match the pinned Crop 1.3 digest. The packer checks that there are no host or core imports. It prints the exports and saves a Wasm component in `editor.wasm`.

## Try a different editor

Implement your own `develop` in `crop/src/lib.rs` using only this kit. The crate name can stay the same. Read `wit-photo/photo.wit` for the complete boundary. You get positive width and height, a prior rectangle if available and manual coordinates only if requested and approved. Return one rectangle or decline with `None`. Coordinates start at zero. Width and height must be positive. Check bounds without overflowing when the origin is outside the source. The host checks the returned rectangle again. It owns the pixels, preview and any decision to save.

For example, try framing a landscape as a 3:2 print. Include your expected results for a 96 × 64 image, a 48 × 80 image, a 1 × 1 image and an existing recipe. Decide how you want to handle manual coordinates. State which fields you need and why. This interface supplies no files, network, credentials, save operation or general-purpose host calls.

Run `./build.sh` twice and compare the two reported hashes. Keep the new source, toolchain version, component hash, export list and test inputs and results. Record any help you needed outside this kit and any missing interface behavior. Do not send private photos or signing keys.

This kit only builds components. The installed host and worker accept reviewed built-in fixtures. A successful build gives no permission to load a new component. Leave the allowlist alone. Independent host testing and the production safety review are separate decisions.
