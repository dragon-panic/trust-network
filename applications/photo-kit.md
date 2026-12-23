# Build two photo editors

Use Rust 1.89.0 on Linux x86-64 with the `wasm32-unknown-unknown` target. From this directory, fetch dependencies once if they are absent from your Cargo cache. The remaining steps run offline.

```sh
rustup toolchain install 1.89.0 --profile minimal --target wasm32-unknown-unknown
export RUSTUP_TOOLCHAIN=1.89.0
cargo fetch --locked --manifest-path guest-kit/Cargo.toml
cargo fetch --locked --manifest-path applications/Cargo.toml
./build.sh
sha256sum --check SHA256SUMS
```

The three hashes cover Crop 1.3, Crop 1.4 and Square 1.0. The packer rejects host and core imports. It prints the export and saves each Wasm component in `target/`.

## Try a different editor

Read `guest-kit/wit-host/host.wit` and implement `step` in `applications/square/src/lib.rs`. The host opens a form. When the user activates Select, propose `image.select`. After approval, the reply contains positive width and height and an optional prior rectangle. Keep these in the guest state for the next turn. On Preview propose a rectangle. Coordinates start at zero. Width and height must be positive. Check bounds without overflowing when the origin is outside the source. The host checks again and owns the pixels, preview and each decision to save or export. Crop also offers an editable text field for manual coordinates.

Try framing a landscape as a 3:2 print. Include your expected results for a 96 × 64 image, a 48 × 80 image, a 1 × 1 image and an existing recipe. State which fields you need and why. The image operation supplies no files, network, credentials or general-purpose host calls.

Run `./build.sh` twice and compare the reported hashes. Keep the new source, toolchain version, component hash, export list and test results. Record any help you needed outside this kit and any missing interface behavior. Keep private photos and signing keys private.

This kit builds components. Installation requires a signed package and separate review of its exact bytes. Independent host testing and production admission are separate decisions.
