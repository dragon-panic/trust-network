# Where a change belongs

Start with the person who can make the decision. When a reader acknowledges a delivery, the host can show what it sent, the reader can show what arrived, and the clearer can match the two records. Only the custodian can change a balance. Each keeps the evidence needed to repeat its own decision after a restart.

## Package boundaries

| Location | Responsibility | Starting point |
| --- | --- | --- |
| Root | Public Rust SDK for third-party callers | [Exports](../../src/lib.rs) and [external client](../../tests/architecture/consumer/src/main.rs) |
| [crates](../../crates) | Values, signatures, contracts, channels and local persistence | [Client](../../crates/trust-client), [protocol](../../crates/trust-protocol), [store](../../crates/trust-store), [custody](../../crates/trust-custody), [host storage](../../crates/trust-local-storage) |
| [services](../../services) | Decisions under the selected authority and any provider-local state | [Calculator](../../services/calculator), [IRS](../../services/directory), [Directory](../../services/record-directory), [identity](../../services/identity), [circuit](../../services/circuit), [payment](../../services/payment), [Service Host](../../services/service-host), [transit](../../services/transit), [file inspection](../../services/file-inspection) |
| [capabilities](../../capabilities) | Reusable object formats, evidence and multi-provider operations | [WebM editions](../../capabilities/webm), [media delivery](../../capabilities/media-delivery), [CAS adapters](../../capabilities/content-addressing), [swarm](../../capabilities/swarm), [archive transfer](../../capabilities/transfer) |
| [runtime](../../runtime) | Native participant programs | [CLI](../../runtime/tn/), [Application Host](../../runtime/tn-app/) and [signing agent](../../runtime/tn-agent/) |
| [guest-kit](../../guest-kit) | Shared Wasm interface and build tools | [WIT](../../guest-kit/wit-host/host.wit), [bindings](../../guest-kit/bindings.rs), [packer](../../guest-kit/pack/) |
| [applications](../../applications) | Reference Wasm applications | [Notes](../../applications/notes/), [Files](../../applications/files/), [Publisher](../../applications/publisher/) and [Reader](../../applications/reader/) |
| [tools](../../tools) | Command-line entry points, demonstration setup and measurement | [Personal network operator](../../tools/tn-node), [file transfer](../../tools/trust-share), [CLI](../../tools/trust-cli), [laboratory](../../tools/trust-lab), [benchmark](../../tools/trust-bench) |
| [tests](../../tests) | Cross-package behavior, fixtures and architectural checks | [Acceptance](../../tests/acceptance), [integration](../../tests/integration), [architecture](../../tests/architecture) |

The [ordinary build and test boundary](../decisions/0071-ordinary-checks.md) lets you omit the top-level `experiments/` directory. A benchmark can drive an installed application or import a [test fixture](../../tests/fixtures/). Put the checks that decide whether a change works in [tests](../../tests/), including the [independent Wasm host](../../tests/architecture/compat/).

The [portable guest kit and reference applications](../decisions/0087-application-builds.md) each have their own Cargo workspace and lockfile. Run the [separate build checks](../../tests/architecture/README.md#build-each-side-in-isolation) to verify each side from clean inputs. The [Application Host](../../runtime/tn-app/) runs on the participant's side. The [Application Runtime](../../crates/trust-app-runtime/) validates guest turns and manages restricted worker lifetimes. The [Linux installation](../../runtime/tn-app/linux/) builds the worker and media helpers from separate Cargo workspaces. Operators use the Service Host to admit circuits and dispatch requests. An operator that manages a live link depends directly on transit. The local subprocess relay stays with the Service Host. [Queued delivery](../../services/relay/) keeps its own state.

Cargo uses short local names for dependencies in the [workspace manifest](../../Cargo.toml). For example, the local name `funding` means the package `trust-payment-contracts`. Cargo package selectors use the package name. In particular, `cargo build -p trust-share` builds the file-sharing library. Use `cargo build -p trust-cli` to build the executable named `trust-share`.

The [dependency check](../../tests/architecture/check.py) follows direct and indirect dependencies, including build and test dependencies.

- Foundation crates use only other foundations within this workspace. The SDK excludes `trust-store`, local host storage and the Application Runtime. The SDK, Application Runtime and tn-app exclude the Service Host, transit, file inspection, Wasm engines and playback libraries.
- Services and capabilities can use foundations and one another. Payment, identity, directory and circuit must also stay independent of capabilities, archive contracts, archive hosting and delivery. Directory resolves credentials independently of identity storage.
- The [persona contract](../decisions/0014-personas.md) is local. The root [SDK](../../src/agent.rs) resolves a selected subject through the trusted network and verifies signatures. The [agent](../../runtime/tn-agent/) identifies the caller, owns the console and encrypted bindings, and checks each typed request. The trusted management CLI keeps private preferences by subject and network credential. Ordinary clients receive one credential and a connection-bound signer. No provider depends on this local protocol.
- Native runtime programs can use the SDK and foundations. Tools can use the SDK, foundations, services, capabilities and other tools. The [tn participant client](../../runtime/tn/) uses the public SDK as its only direct workspace dependency.
- Only tests can depend on test support. The outside client has its own Cargo workspace and depends only on the SDK.

Before independent deployment, [breaking changes are allowed](../decisions/0006-pre-release-compatibility.md). Update producers, consumers, fixtures and documentation together. Use fresh lab and operator homes when storage formats change. The [archive vectors](../../tests/integration/archive_vectors.rs) and [resource vectors](../../tests/integration/identity_resources.rs) check that independent implementations agree on signed bytes and references. The [operator scenarios](../../features/services/media_operators.feature) exercise projection recovery.

## Where to document a service

Follow the [documentation map](../README.md) to place and name the service guide. Add the service’s permission vocabulary to the [reference catalog](../../crates/trust-protocol/src/profiles.rs) and test the outcomes callers can observe.

## Follow a call

1. A caller obtains a trusted public attachment and a signer. A participant can use an [agent handle](../applications/signing-agent.md) and a lab fixture can supply a direct wallet. The [SDK example](../../tests/architecture/consumer) opens a subprocess channel to the pinned calculator. With a routed attachment, `Authority::channel` asks the [directory](../services/directory.md) for the service credential and signed registration. It verifies the chosen profile and endpoint against that credential before connecting.
2. The [endpoint](../../services/service-host/src/endpoint.rs) selects a service wallet locally. Circuit admission binds the request to that service. Every subsequent dispatch checks both keys and the circuit permission again. The [calculator](../../services/calculator/src/lib.rs) receives an authenticated caller and the two integers.
3. In the [file transfer library](../../tools/trust-share/src/sharing.rs), a publisher instead buys an inspection. The [runner](../../services/file-inspection) enforces the grant. The [reader](../../tools/trust-share/src/reader.rs) verifies the output before signing the pickup. The [clearer](../../services/clearing) computes earnings. [Payment](../../services/payment) applies the instruction once against the original reservation.
4. [WebM](../../capabilities/webm) owns the signed edition and playback cursor. [Media delivery](../../capabilities/media-delivery) selects and pays suppliers under the caller’s policy. The [membership exchange](../../capabilities/swarm/src/membership.rs) binds access to an edition reference, payment and issuer. The [record Directory](../../services/record-directory) can locate signed advertisements for ciphertext hashes. A client can also use an explicit supplier list.

For a [private calendar](../services/directory.md#route-two-private-calendars), the application first selects a collection from its local catalog. The [SDK](../../crates/trust-client/src/routing.rs) asks the pinned IRS over an encrypted circuit for just that assignment. It connects directly to the returned IDS. The [handler](../../services/service-host/src/endpoint.rs) obtains a fresh signed resolution and the [IDS](../../services/identity/src/collections.rs) checks the target, signature, grant and expected revision before committing. A studio outage leaves the household source available. A disputed signing key blocks both.

## Build and verify

Follow the [Linux setup and dependency fetch](../../GETTING_STARTED.md#build-on-linux) first. Run from the repository root with rustfmt and Clippy installed.

```sh
cargo doc --workspace --no-deps --locked --offline
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --offline --locked -- -D warnings
"$HOME/.local/bin/tn-ipc-test" workspace
"$HOME/.local/bin/tn-ipc-test" architecture
```

For the long experiments, build the release executables. Allow time for real playback. The [exit trial](../experiments/kerux-exit.md) uses Python 3.11 or later and the Linux isolation support described in the [operator guide](../experiments/media-operators.md).

```sh
cargo build --release --locked --offline --features trust-tests/service-fixtures
cargo test --release --test spec --locked --offline -- --input experiments/identity/collection-cost.feature
cargo test --test spec --locked --offline -- --input experiments/storage/cas-paid-swarm.feature
cargo test --test spec --locked --offline -- --input experiments/media/performance.feature
TN_REQUIRE_ISOLATION=1 cargo test --test spec --locked --offline -- --input experiments/media/exit.feature
```

See the [migration inventory](migration.md), [decision record](../decisions/0001-workspace.md), [experiment guide](../../experiments), [verification results](../experiments/workspace-verification.md) and [milestones](../../MILESTONES.md).

The [recovery contract](../protocols/recovery.md) and client are public. The [local backup format](../../crates/trust-backup) is confined to owner tooling. Neither the SDK nor [recovery storage](../../services/recovery/) depends on that crate. The [SQLite host](../../interop/recovery.py) implements the service independently. The operator validates its own event streams and retires original writers. The trusted agent handles the kit, approved key packages and staged activation.
