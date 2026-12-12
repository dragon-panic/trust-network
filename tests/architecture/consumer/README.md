# Outside client

This workspace depends only on `trust-network`. Its [program](src/main.rs) accepts a trusted public attachment, a caller's wallet file and a command that connects to a calculator. It asks for 19 + 23 through an authenticated query circuit. It never imports a provider, test helper or provisioning package.

Run `tests/architecture/verify.sh` from the repository root for the allowed and refused cases. Run `cargo check --manifest-path tests/architecture/consumer/Cargo.toml --locked` to compile the consumer alone.
