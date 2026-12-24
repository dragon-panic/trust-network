# Contribute to Trust Network

Start with a decision someone needs to make. When two groups ask for the last seats, who can promise them? When a payment reply goes missing, who knows whether the money moved? Follow that decision through a test, the service that owns it and the evidence its caller gets back.

To build an application, [follow the application developer guide](docs/guides/application-development.md). To write a native client, [try the standalone SDK](docs/applications/first-application.md). To operate the software, [run a personal network](GETTING_STARTED.md). This guide covers changes to the reference implementation.

## Prepare the workspace

Follow [Build on Linux](GETTING_STARTED.md#build-on-linux) in a clean checkout. Fetch both locked workspaces, including the independent SDK consumer, and use the full workspace build. Install rustfmt and Clippy for your Rust toolchain.

The full suite uses Python with SQLite, GNU coreutils, `qrencode`, `zbarimg`, FFmpeg and FFprobe. Check that FFmpeg supports libaom-av1 and libopus encoding, WebM segmentation and AV1 and Opus decoding. On Debian or Ubuntu add these to the build tools.

```sh
sudo apt install qrencode zbar-tools ffmpeg
python3 -c 'import sqlite3'
cargo test --locked --offline -p trust-tests --test authorization
```

Run commands from the root. Participant tests need Linux Unix sockets and peer executable metadata under `/proc`. For a filtered environment use the [offline launcher](tests/sandbox/README.md#install-a-trusted-copy) with its own prerequisites, including system Rust and Python 3.11 or later. The [virtual network lab](tests/netlab/README.md) has separate requirements.

## Find the decision

Read [The Trust Internet](docs/design/trust-network-design.md) for the economic objective and the [workspace map](docs/architecture/workspace.md) for dependency rules. A participant should be able to hire an inspector without building an archive or running a payment service. Consider whether a new requirement belongs to one application, a provider that people can choose, or every implementation of the protocol.

| Where to look | Example |
| --- | --- |
| [Public SDK](src/lib.rs) and [external consumer](tests/architecture/consumer) | Open a circuit using a trusted attachment and signing handle. Keep provider state outside the SDK. |
| [Shared crates](crates) | Define a signed receipt that a reader can verify independently. |
| [Services](services) | A clearinghouse determines earnings. Only a custodian can post payment. |
| [Capabilities](capabilities) | Reuse the operations for collecting encrypted blocks from several suppliers. |
| [Runtime](runtime) | Run participant commands, host applications and protect keys. |
| [Guest kit](guest-kit) | Define the portable interface, bindings and component packer. |
| [Applications](applications) | Build signed Wasm packages such as Notes and Reader. |
| [Tools](tools) | Provision lab wallets or expose a command. The `trust-cli` package builds the `trust-share` executable. |
| [Features](features), [tests](tests) and [experiments](experiments) | Describe behavior, check it and measure its costs. |

Follow the [inspection order](docs/architecture/service-composition.md) for a worked example of domain-driven design. Each authority has its own vocabulary and decisions. A command checks permissions and current state together and can commit an event to that service's journal. A query can use a view rebuilt from committed events. A retry of the same payment instruction must recover the original receipt. A conflicting instruction must fail. See [commands, queries and event sourcing](docs/decisions/0002-ddd-cqrs-event-sourcing.md).

## Make a small change

Can a reader still collect a file after Mira spends bandwidth auditing the archive? [Run the transfer](tools/trust-share/README.md#run-a-transfer) to see what is at stake. The archive accounts for delivery, while the inspection reservation belongs to a different order.

Write a regression scenario using the [existing steps](tests/acceptance/file_sharing.rs). Try it in a temporary directory before adding it to [the feature](features/applications/file_sharing.feature). The direct Cargo harness below uses a subprocess for this file transfer.

```sh
trial=$(mktemp -d target/scenario.XXXXXX)
cat > "$trial/audit.feature" <<'EOF'
Feature: Auditing and pickup have independent orders

  Scenario: A reader can collect after Mira audits the file
    Given a fresh file-sharing network and a binary file of 45 KiB
    When Mira publishes it for the named reader
    And Mira audits one block of her retained inventory
    Then the audit consumed bandwidth with the full reservation still open
    When the reader fetches the share after both clients restart
    Then the destination file matches its source byte for byte
    And the retained evidence accounts for a single 90 credit fee
EOF
cargo test --locked --offline --test spec -- --input "$trial/audit.feature"
```

Look for **one scenario and seven passing steps**. A mistyped path can select zero scenarios and still exit successfully. If you prefer the launcher, put the trial under `features/applications/` instead and pass its repository-relative path after `spec`. The launcher sees only files under `features/` for this command.

The [Cucumber harness](tests/acceptance/main.rs) creates a fresh world per scenario. Each Given, When and Then matches a Rust function. Follow the pickup from [reader verification](tools/trust-share/src/reader.rs) to the [accounting checks](features/services/accounts.feature). If an audit consumes the inspection reservation, trace which order the caller supplied before changing the custodian. Keep the regression beside the behavior it protects. To add a step and a client together, try the [seating exercise](docs/applications/first-application.md#add-the-client-to-the-workspace).

## Choose checks

Start with the smallest check that exercises the change. Run [focused tests](tests/README.md), then widen coverage across affected services. With ordinary Linux socket access, `cargo test --workspace --locked --offline` runs the full Cargo suite including documentation tests. The [workspace guide](docs/architecture/workspace.md#build-and-verify) lists formatting, Clippy and API documentation checks.

For repeated checks with IP traffic disabled, [install the IPC launcher](tests/sandbox/README.md#install-a-trusted-copy). Build the acceptance programs if missing or after changing Rust, test steps, manifests, lockfiles or embedded data.

```sh
python3 -B tests/sandbox/build_spec.py
"$HOME/.local/bin/tn-ipc-test" spec features/applications/file_sharing.feature
```

The launcher checks the program manifest. It cannot detect source edits. Reuse the build for feature text, runtime scripts, configuration or test inputs. The tiers are cumulative and run up to four features in parallel. Plain `spec` runs all features in one process.

| Arguments to `tn-ipc-test` | Coverage |
| --- | --- |
| `spec --development` | Short feedback, including tracker recovery with synthetic time |
| `spec --integration` | Process boundaries, permissions, restarts and expiry |
| `spec --system` | All offline features, including real-time recovery, media and large transfers |
| `apps` | Signed components with scripted replies |
| `apps installed` | Desktop, installation, private drafts and all four Home and editor pairs |
| `apps integration` | Real note, parts and publication services |
| `apps story` | One invitation across two independent installations |
| `architecture` | Dependency direction, independent client and agent policy |
| `experiment experiments/network/local.py` | Unattended script with a fresh workspace build |
| `workspace` | Independent source build, Cargo tests and doctests |

Run the [separate build checks](tests/architecture/README.md#build-each-side-in-isolation) when changing the boundary between the runtime, kit and applications. Keep workspace targets and required checks [independent of experiments](docs/decisions/0071-ordinary-checks.md). Put reusable participant setups in [fixtures](tests/fixtures/), desktop regressions in [runtime checks](tests/application-runtime/) and package reproduction in the [guest kit](applications/releases.md). Only the launcher's `experiment` command mounts the top-level `experiments/` directory.

For [application checks](tests/sandbox/README.md#check-local-applications), prepare both sets with `python3 -B tests/sandbox/build_spec.py --apps`. The application groups are independent. Use individual checks such as `apps orders` for a single change. See [timing reports](tests/sandbox/README.md#measure-a-run) for measuring a run. For UDP and QUIC use the [network launcher](tests/netlab/README.md). The `probe mixed` command checks TAP, veth and TUN wiring. Run the relevant workload for a protocol change.

## Keep the project self-contained

Keep main usable from a clean checkout. Update producers, consumers, examples, fixtures, tests and documentation together. The [pre-release compatibility policy](docs/decisions/0006-pre-release-compatibility.md) allows breaking changes across builds. Use fresh homes after format changes. Check [interoperability vectors](tests/README.md#reproduce-the-signed-resource-examples) for shared records and replay committed history across a restart.

Follow the [documentation map](docs/README.md#where-to-put-a-document). Describe current behavior, constraints and consequences where the reader needs them. Keep phase numbers, progress, former designs and migration instructions in plans or migration documents. Keep design rationale in [architecture decision records](docs/decisions/). Readers should be able to run the system without reconstructing its history.

### Record architecture decisions

Read the relevant records before proposing or changing the architecture. Write an ADR when a change establishes or revises a lasting constraint, such as decision ownership, SDK exports, dependency direction or signed record and journal compatibility. Routine fixes within an existing decision need no new record.

Use the next four-digit number and a short lowercase hyphenated filename. Follow [0001-workspace.md](docs/decisions/0001-workspace.md). Include status, date, problem, decision, rationale and consequences. Link relevant code and tests. Mark open proposals as proposed. When replacing an accepted decision, add a new record and link the two in both directions. Preserve the original rationale.

## Submit a change

Keep the patch focused on one outcome. In the review description, explain who benefits and what changes for them. Include a command or scenario that demonstrates the result, the checks you ran and any limits on what you verified. Call out changes to permissions, signed data, persistent state or dependencies. Use disposable examples and keep wallets, private homes and credentials out of the patch.

Before handing it over, read the affected code and guides as a newcomer. Follow the links, run the examples against the current tree and check the result someone else should see.
