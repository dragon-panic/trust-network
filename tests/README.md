# Cross-package tests

Start with the [workspace prerequisites and dependency fetch](../README.md#build-and-test-on-linux). From the repository root, `cargo test --workspace --locked` runs unit tests, integration tests, dependency checks, acceptance scenarios and Rust documentation tests.

The [acceptance harness](acceptance/main.rs) builds `trust-share` and `kerux` offline, switches to the repository root and discovers [features](../features) recursively. A scenario gets its own temporary directory. Missing step definitions fail the run. To run a package’s linked scenario file, pass its repository-relative path after `--input`.

```sh
cargo test --locked --test spec -- --input features/network/networks.feature
cargo test --locked --test spec -- --name 'The calculator works inside one village'
```

`--name` matches scenario titles. Check the reported scenario count because a filter can select zero tests. The [long experiments](../experiments) require release binaries and explicit input paths.

[Integration tests](integration) check archive ranges, [signed interoperability vectors](../interop/vectors.json) and [authorization claims and profiles](integration/authorization.rs). [Architecture checks](architecture) enforce dependency direction and exercise the public SDK from another workspace. The imports in [src/lib.rs](src/lib.rs) are shared by tests only.
