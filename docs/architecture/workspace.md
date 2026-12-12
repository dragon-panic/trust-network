# Where a change belongs

Start with the person who can make the decision. When a reader acknowledges a delivery, the host can show what it sent, the reader can show what arrived, and the clearer can match the two records. Only the custodian can change a balance. Each keeps the evidence needed to repeat its own decision after a restart.

## Package boundaries

| Location | Responsibility | Starting point |
| --- | --- | --- |
| Root | Public Rust SDK for third-party callers | [Exports](../../src/lib.rs) and [external client](../../tests/architecture/consumer/src/main.rs) |
| [crates](../../crates) | Values, signatures, contracts, channels and local persistence | [Client](../../crates/trust-client), [protocol](../../crates/trust-protocol), [store](../../crates/trust-store) |
| [services](../../services) | Decisions under the selected authority and any provider-local state | [Directory](../../services/directory), [identity](../../services/identity), [circuit](../../services/circuit), [payment](../../services/payment) |
| [capabilities](../../capabilities) | Reusable object formats, evidence and multi-provider operations | [Custody](../../capabilities/custody), [swarm](../../capabilities/swarm), [archive transfer](../../capabilities/transfer) |
| [applications](../../applications) | Choices specific to a caller's job | [Calculator](../../applications/calculator), [file sharing](../../applications/trust-share), [Kerux](../../applications/kerux) |
| [tools](../../tools) | Command compatibility, demonstration setup and measurement | [CLI](../../tools/trust-cli), [laboratory](../../tools/trust-lab), [benchmark](../../tools/trust-bench) |
| [tests](../../tests) | Cross-package behavior, fixtures and architectural checks | [Acceptance](../../tests/acceptance), [integration](../../tests/integration), [architecture](../../tests/architecture) |

Cargo uses short local names for dependencies in the [workspace manifest](../../Cargo.toml). For example, the local name `funding` means the package `trust-payment-contracts`. Cargo package selectors use the package name.

## Follow a call

1. A caller obtains a trusted public attachment and its own wallet. The [SDK example](../../tests/architecture/consumer) opens a subprocess channel to the pinned calculator. With a routed attachment, `Authority::channel` verifies the service credential against a fresh signed answer before opening the stream.
2. The [endpoint](../../services/runtime/src/endpoint.rs) selects a service wallet locally. Circuit admission binds the request to that service. Every subsequent dispatch checks permission again. The [calculator](../../applications/calculator/src/lib.rs) receives an authenticated caller and the two integers.
3. In the [file application](../../applications/trust-share/src/sharing.rs), a publisher instead buys an inspection. The [runner](../../services/runner) enforces the grant. The [reader](../../applications/trust-share/src/reader.rs) verifies the output before signing the pickup. The [clearer](../../services/clearing) computes earnings. [Payment](../../services/payment) applies the instruction once against the original reservation.
4. Kerux adds a [signed edition](../../applications/kerux/src/media/indexed.rs), a catalog and a playback cursor. The [membership exchange](../../capabilities/swarm/src/membership.rs) binds access to an edition reference, payment and issuer. The [tracker](../../services/tracking) works with keys and leases. It has no need to interpret a film.

## Build and verify

Run from the repository root after fetching dependencies. The exit trial additionally needs FFmpeg, the Linux isolation support described in the [operator guide](../applications/kerux-operators.md), and time for real playback.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
cargo test --workspace --locked --offline
tests/architecture/verify.sh
cargo build --release --locked --offline
cargo test --test spec --locked --offline -- --input experiments/storage/cas-paid-swarm.feature
cargo test --test spec --locked --offline -- --input experiments/kerux/kerux-performance.feature
KERUX_REQUIRE_ISOLATION=1 cargo test --test spec --locked --offline -- --input experiments/kerux/kerux-exit.feature
```

See the [migration inventory](migration.md), [decision record](../decisions/0001-workspace.md), [experiment guide](../../experiments), [verification results](../experiments/workspace-verification.md) and [milestones](../../MILESTONES.md).
