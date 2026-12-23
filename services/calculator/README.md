# trust-calculator

[Checked addition](../../docs/services/calculator.md) is the smallest authorized service example.

After [setup](../../GETTING_STARTED.md#build-on-linux), run from the repository root. The lab creates a fresh home and asks for 19 + 23 as Mira. Expect `42`.

```sh
cargo build --locked -p trust-cli -p trust-calculator
work=$(mktemp -d)
target/debug/trust-share init "$work/home" --calculator-only
target/debug/trust-share calc "$work/home" 19 23
```

The local call and the [standalone server](src/main.rs) use the same checked addition handler. `target/debug/trust-calculator HOME` expects a framed circuit on standard input and output. Run `tests/architecture/verify.sh` to exercise it with the [outside client](../../tests/architecture/consumer). Mira receives 42 and the observer is refused.

Run `cargo check -p trust-calculator --all-targets` from the workspace root.

[Source](src/lib.rs) · [Scenarios](../../features/network/networks.feature) · [Run tests](../../tests) · [Workspace guide](../../docs/architecture/workspace.md)
