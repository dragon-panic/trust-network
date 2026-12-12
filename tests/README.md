# Cross-package tests

The acceptance harness builds both command-line programs once and runs the Gherkin scenarios from the repository root. Use `cargo test --test spec` for the default suite or `cargo test --test spec -- --input features/network/networks.feature` for a single file. The longer experiments require release binaries and explicit input paths.

[Integration tests](integration) check archive ranges and the original signed vectors. [Architecture checks](architecture) enforce dependency direction and exercise the public SDK from another workspace. The imports in [src/lib.rs](src/lib.rs) are shared by tests only.
