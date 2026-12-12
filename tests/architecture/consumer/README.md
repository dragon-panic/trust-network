# Outside client

This workspace depends only on `trust-network`. Its [program](src/main.rs) accepts a trusted public attachment, a caller's wallet file and a command that connects to a calculator. It asks for 19 + 23 through an authenticated query circuit. It never imports a provider, test helper or provisioning package.

After [setup](../../../README.md#build-and-test-on-linux), run from the repository root. This starts a calculator subprocess for one call and prints `42`.

```sh
cargo build --locked -p trust-cli -p trust-calculator
work=$(mktemp -d)
target/debug/trust-share init "$work/home" --calculator-only
cargo run --locked --manifest-path tests/architecture/consumer/Cargo.toml -- \
  "$work/home/attachment.json" "$work/home/wallets/mira.json" \
  target/debug/trust-calculator "$work/home"
```

The first two arguments belong to the client. In calculator mode the rest form the command that opens the provider stream. Only the calculator needs the home directory argument. Run `tests/architecture/verify.sh` to check both Mira’s result and the observer’s refusal.

In player mode, insert `--watchlist EDITION_KEY` before the provider command. The client reads one verified entry over a circuit to the IDS and checks its edition key, schema and note. [Run the complete example](../../../docs/applications/first-application.md#open-one-film-in-another-application), including the refusal after withdrawal.
