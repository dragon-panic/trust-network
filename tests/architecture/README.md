# Dependency and client checks

Run `python3 tests/architecture/check.py` for a read-only check of the resolved Cargo graph. It follows indirect edges, including build and test edges, with all features enabled. It also checks every local package for a guide and inspects the consumer's separate workspace.

Run `tests/architecture/verify.sh` to build selected packages individually and exercise the standalone SDK consumer. The script provisions a temporary calculator installation, then invokes the consumer with a public attachment, a single caller wallet and the service command. Mira receives 42 and the observer receives a circuit refusal. A generic subprocess failure fails the check.

The [consumer](consumer) has a separate manifest and lockfile. After a root SDK dependency change, refresh it with `cargo generate-lockfile --manifest-path tests/architecture/consumer/Cargo.toml` and repeat the checks.

The metadata rules also run in `cargo test --test architecture`. With both releases on hand, run `tests/architecture/compatibility.sh OLD_BIN_DIR NEW_BIN_DIR`. It compares command help and exchanges a 45 KiB publication, receipt and journal across versions in each direction. It retries pickup and checks that the ledger and job status stay unchanged.
