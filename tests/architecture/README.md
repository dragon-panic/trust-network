# Dependency and client checks

After [fetching both workspaces’ dependencies](../../README.md#build-and-test-on-linux), run `python3 tests/architecture/check.py` from the repository root for a read-only check of the resolved Cargo graph. It follows indirect edges, including build and test edges, with all features enabled. It also checks every local package for a guide and inspects the consumer's separate workspace.

Run `tests/architecture/verify.sh` to build selected packages individually and exercise the standalone SDK consumer. The script provisions a temporary calculator installation, then invokes the consumer with a public attachment, a single caller wallet and the service command. Mira receives 42 and the observer receives a circuit refusal. A generic subprocess failure fails the check. The [signing checks](agent.py) also exercise the controlling terminal, a selected SDK signer, policy limits and an external signer. The independent client gets the same answer without reading a wallet.

The [persona checks](personas.py) copy the outside client into separate calendar and publisher homes. They inspect public responses, refusals and redacted decisions, keep handles alive through switches, and exercise expiry, path changes, backup restore and failed writes. The interpreter entries in the tests are temporary fixtures. Do not authorize a general interpreter in a personal policy. The [persona scenarios](../../features/applications/personas.feature) run these trials alongside independent operators.

The [consumer](consumer) has a separate manifest and lockfile. After a root SDK dependency change, refresh it with `cargo generate-lockfile --manifest-path tests/architecture/consumer/Cargo.toml` and repeat the checks.

The metadata rules also run in `cargo test --test architecture`. The [migration inventory](../../docs/architecture/migration.md#data-compatibility) covers comparisons between releases.
