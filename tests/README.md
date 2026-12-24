# Cross-package tests

Start with the [workspace prerequisites and dependency fetch](../CONTRIBUTING.md#prepare-the-workspace). From the repository root, `cargo test --workspace --locked` runs unit tests, integration tests, dependency checks, acceptance scenarios and Rust documentation tests.

To run the agent and participant tests with TCP and UDP disabled, use the [offline IPC launcher](sandbox/README.md). Run `~/.local/bin/tn-ipc-test probe` to check the boundary or `~/.local/bin/tn-ipc-test` for the architecture checks and 24 participant and persona scenarios.

Before using `spec`, [build the acceptance programs](sandbox/README.md#build-once-and-run-scenarios) with `python3 -B tests/sandbox/build_spec.py`. Repeat the build after changing compiled inputs. Select an offline tier with `~/.local/bin/tn-ipc-test spec --development`, `spec --integration` or `spec --system`. Each includes the smaller selections. Development exercises [tracker decisions](../features/services/tracker_time.feature) on a controlled clock. Integration adds real processes, restarts and short expiry checks. System discovers every feature, including real tracker recovery, large transfers and media. Plain `spec` runs all features in one process. Use the [timing report](sandbox/README.md#measure-a-run) to separate compilation from each scenario.

For restricted Wasm and playback, follow the [application runtime checks](application-runtime/). They cover separate Linux policies, descriptor closure, missing helpers, stalled calls and loss of a running presenter.

For UDP probes, signed reads, QUIC relays, workshop screenings, shared budgets and contention across disposable Linux network namespaces, use the separate [virtual network lab](netlab/README.md).

The [acceptance harness](acceptance/main.rs) runs `trust-share`, [service-fixture](fixtures), `tn`, `tn-app`, `tn-node`, `tn-agent` and `tn-recovery` offline. It discovers [features](../features) recursively. A scenario gets its own temporary directory. Participant scenarios need Linux Unix sockets and access to peer executable metadata in `/proc`. Run `tests/architecture/verify.sh` for the [agent custody and policy checks](architecture/agent.py). Missing step definitions fail the run. To run a package’s linked scenario file, pass its repository-relative path after `--input`.

```sh
cargo test --locked --offline --test spec -- --input features/applications/personas.feature
cargo test --locked --offline --test spec -- --input features/applications/tn.feature
cargo test --locked --test spec -- --input features/network/networks.feature
cargo test --locked --test spec -- --name 'The calculator works inside one village'
```

The [personal network scenarios](../features/applications/personal_network.feature) cover setup, separate operator refusals, interrupted writes, exclusive startup, a signed note across restart, concurrent context choices and independent local assignment after a foreign claim. Compare the IDs and SHA-256 fingerprints printed during setup, enrollment and service selection with the exact public credentials from `-o json`. Expect nine scenarios and 35 steps, including suspension and explicit reinstatement, two independent local operators and [three participant homes](../docs/experiments/workshop-setup.md). With the [sandbox launcher](sandbox/README.md) installed, check the [walkthrough](../experiments/network/local.py) and its independent SDK verification. Expect the same note, signature and receipt.

```sh
~/.local/bin/tn-ipc-test spec features/applications/personal_network.feature
~/.local/bin/tn-ipc-test experiment experiments/network/local.py
```

The [persona feature](../features/applications/personas.feature) runs 12 scenarios and 40 steps. Its [steps](acceptance/personas.rs) share the participant and operator fixtures and use the outside client for the [Linux process trials](architecture/personas.py). These require executable temporary files, private sockets and Python 3. Run `python3 experiments/identity/tn.py` for a complete walkthrough after building the workspace.

`--name` matches scenario titles. Check the reported scenario count because a filter can select zero tests. The [long experiments](../experiments) require release binaries and explicit input paths.

[Integration tests](integration) check archive ranges, [signed interoperability vectors](../interop/vectors.json) and [authorization claims and profiles](integration/authorization.rs). [Architecture checks](architecture) enforce dependency direction and exercise the public SDK from another workspace. The imports in [src/lib.rs](src/lib.rs) are shared by tests only.

[Delegated access](../features/services/resource_access.feature) exercises the [separate client](architecture/consumer), a subscription on an open circuit, restart and refusal of a delegate-only signature. The [integration tests](integration/identity_resources.rs) check snapshot pagination, scoped cursors and expiry.

The [authorization scenario](../features/services/authorization.feature) distinguishes filing a withdrawal in an IDS from delivering it to Collection. The [paid delegation scenario](../features/services/media_operators.feature) checks five independent receipts, a household outage and a second grant for the same film. [Run with process isolation](../docs/experiments/media-operators.md).

The [private channel scenarios](../features/services/channels.feature) run seven scenarios and 28 steps, including an interrupted removal, suspension with independent grants, a stream handoff and a [screening with the author offline](acceptance/channels/week/screening.rs). The [federation scenarios](../features/network/federation.feature) run five scenarios and 30 steps. After building with `--apps`, check the signed Publisher, Reader and Chat packages separately. See the [workshop measurements](../docs/experiments/channels.md) for the three-desktop lab and simulated traffic.

```sh
~/.local/bin/tn-ipc-test spec features/services/channels.feature features/network/federation.feature
~/.local/bin/tn-ipc-test apps channels
```

## Write a scenario

Try [auditing a file before pickup](../CONTRIBUTING.md#make-a-small-change) with existing steps. To select a case by title, run `cargo test --locked --offline --test spec -- --name 'Friday editor'` for [a changed edition](../features/services/production.feature) or use `--name 'Reserving the last credits'` for [competing requests](../features/services/accounts.feature). Add lasting examples to the appropriate feature under [features](../features). Rebuild the launcher programs if you change step definitions.

## Reproduce the signed resource examples

Run these commands from the repository root with Python 3 and libsodium installed.

```sh
python3 interop/private_envelope.py | cmp - interop/private_envelope.json
cargo test --locked --offline --test private_envelope
python3 interop/identity_resources.py | cmp - interop/identity_resources.json
python3 -B interop/groups.py | cmp - interop/groups.json
cargo test --locked --offline --test identity_resources --test authorization --test archive_vectors
cargo test --locked --offline --test spec -- --input features/services/resource_contracts.feature
cargo test --locked --offline --test spec -- --input features/services/archive_interop.feature
```

The [Python client](../interop/identity_resources.py) uses public test seeds and the archive's original signed inventory. The [SDK test](integration/identity_resources.rs) checks portable schemas, named links, owner assignment pages and the [fixed envelopes and scopes](../interop/identity_resources.json), including a watchlist entry, a bookmark pinned to that entry, its removal, both kinds of directory answer, local participation decisions and a signed key history spanning rotation and recovery. The [resource scenarios](../features/services/resource_contracts.feature) run two cases with eight steps. The [archive scenarios](../features/services/archive_interop.feature) run fourteen cases across the Rust and SQLite hosts.

### Follow one contribution stream

The [independent encoder](../interop/contribution_notices.py) uses a disposable IDS key and synthetic batch digests. The first poll establishes a cutoff. Two pages follow, then a poll with no changes. The [Rust check](../crates/trust-protocol/src/contributions/feed.rs) verifies the signed [notices](../interop/contribution_notices.json) and rejects a different stream selection, cursor or page size. For the live grant and cursor checks see [Follow one writer](../docs/services/identity.md#follow-one-writer).

```sh
python3 -B interop/contribution_notices.py | cmp - interop/contribution_notices.json
cargo test --locked --offline -p trust-protocol --lib independent_notices
```

## Private collections

The [participant scenarios](../features/applications/private_collections.feature) inspect stored bytes, exercise restart, conditional retries and a competing edit, and verify selective preference import. A separate IDS verifies a final export and accepts a new revision after the directory switches hosts. A separately enrolled reader follows ciphertext until withdrawal. An approved phone pairs for one key and retains only the old cached revision after withdrawal and rotation. A separate reader tests and restores one selected key before a shared credential rotates. A phone and laptop import different subsets and an interrupted import resumes. Rollover verifies a replacement and moves a live bookmark. A backup interruption and a lost destination leave local signing available. An alias imported without a signer activates only after separate approval and a fresh lookup. Expect twelve scenarios and 72 steps. The [unattended trial](../experiments/identity/private_collections.py) reopens an encrypted note offline and submits revision 2.

```sh
~/.local/bin/tn-ipc-test spec features/applications/private_collections.feature
~/.local/bin/tn-ipc-test experiment experiments/identity/private_collections.py
```

## Password vaults

Run `~/.local/bin/tn-ipc-test spec features/applications/passwords.feature` for [four scenarios](../features/applications/passwords.feature) and 30 steps covering storage, generation, private input, conflict, removal, idle expiry, host migration, reader withdrawal, a full four-revision quota, rollover and separate key and data restores. The [controlling terminal test](architecture/passwords.py) runs with `~/.local/bin/tn-ipc-test architecture`. It verifies a single selected login before and after restore and a refusal for an independently executable signing application.

## Network attachments

Run `~/.local/bin/tn-ipc-test spec features/network/devices.feature`. The [IPC scenarios](../features/network/devices.feature) distinguish a signed unsupported route from an offline provider, an unavailable directory and a live refusal. The [outside client](architecture/consumer/src/main.rs) uses the public connection method with independently checked pins.

The [invitation exercise](../tests/acceptance/devices.rs) round-trips a file, link and QR image and checks that a conflicting pin or location cannot displace the saved attachment.

Two independent applications compete for a one-use offer. Check that restart returns the same signed receipt and that withdrawal and expiry prevent enrollment.

The [participant journey](../features/applications/tn.feature) starts with a verified home note, reads an independently granted family note and returns home during a family outage. The device scenarios also keep an IDS circuit open across withdrawal and compare the signed evidence after a handoff and restart.

Expect six device scenarios and 24 steps. The [shared note trial](netlab/README.md#read-a-note) resolves the winning signer, checks a typed refusal on the open handle and verifies a selected byte range after restart. A routed client refuses a local pipe in a remote advertisement and changes contacts without changing the signed placement. The reader and persona selection cases in [private collections](../features/applications/private_collections.feature) use public invitations before applying any separate grants or packages.

Run `~/.local/bin/tn-ipc-test experiment experiments/network/personal.py` to verify the phone's one-use enrollment, one authorized note, subsequent refusal and the unchanged owner signature.

Run `~/.local/bin/tn-ipc-test spec features/network/federation.feature` for the [one-way exchange](acceptance/federation.rs). The five cases and 30 steps cover peer authority replacement, disclosure, local-only admission, rotation, retries, expiry, withdrawal and a [sponsored workshop visit](acceptance/channels/sponsorship.rs). The [personal journey](../experiments/network/personal.py) uses the installed CLI from separate homes.

## Live transit and wire formats

Use the [offline IPC launcher](sandbox/README.md) for the six [transit scenarios](../features/network/transit.feature) and their 20 steps. They cover reservation races, withdrawal receipts, provider restart, separated allowances, new bindings and subscription independence. The [workshop reports](../docs/experiments/virtual-links.md) include the corresponding network trials.

```sh
~/.local/bin/tn-ipc-test spec features/network/transit.feature
cargo test --offline --locked -p trust-transit --lib
cargo test --offline --locked -p trust-transport --lib link::
cargo test --offline --locked -p trust-tests --test identity_resources
python3 -B experiments/network/lab/test_lab.py
```

The Rust tests run the independent Python encoders and compare their output with the checked-in [link frames](../interop/link.json), [signed attachment](../interop/attachment.json), [routes and locators](../interop/identity_resources.json) and [transit records](../interop/transit.json). The Python lab tests replay the recorded transcripts and reject changed bills, missing completions, premature fallback traffic, mixed builds, reordered permissions and disconnections reported as refusals.

## Recovery

[Recovery conformance](acceptance/recovery.rs) has seven scenarios and 26 steps. Compare `python3 interop/recovery_vectors.py | cmp - interop/recovery_vectors.json` and run `cargo test --locked --offline --test recovery_vectors`. The 12 signed request/reply pairs include a refusal and a pending review. See the [wire contract](../docs/protocols/recovery.md).

Run `python3 interop/check_schedule.py` with OpenSSL 3 to compare four HKDF outputs against the public example. The Rust backup tests open a signed manifest with two operator signatures, reject the corrupted card and ciphertext, and report an unavailable adapter before connecting.

Run the complete loss drill under the [offline launcher](sandbox/README.md).

```sh
~/.local/bin/tn-ipc-test spec features/services/recovery.feature features/applications/recovery.feature
python3 interop/kit_vectors.py | cmp - interop/kit.json
cargo test --locked --offline -p trust-backup -p trust-recovery
```

Expect seven provider scenarios (26 steps) and four [application scenarios](acceptance/recovery_app.rs) (12 steps). The latter use a controlling terminal, a retired writer with either provider surviving, a fresh network after unplanned loss, damaged inputs, a missing archive and resumed publication. A provider one generation behind prevents a successful test. Inspection identifies both generations, the saved preferences and peer agreements. A pending edit blocks retirement until synchronization succeeds. The original note, independent reader withdrawal, selected decryption key, family-hosted note, password removal and new signature are checked in the [script](fixtures/recovery.py). The [printable checklist](../docs/applications/recovery-drill.md) describes the operator decisions.
