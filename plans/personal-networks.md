# Run a personal Trust Network and recover it after losing every device

**Start here. Planned, 2026-12-13.** Start on `main` at or after `55f7fd1` (personas). This is the execution plan for a fresh session. The commands and files to add below are targets. The linked files already exist. No earlier conversation is required.

Mira installs Trust Network on a laptop and uses it with the Internet disconnected. She adds a second installation, shares a calendar with a family network, keeps a publishing persona separate and chooses where to keep her passwords. She tests rebuilding from random recovery words and a separate provider card after losing her local installations. Two independent services play the roles of a friend and a commercial provider.

## How to execute

A fresh session can start with this instruction.

> Read `plans/personal-networks.md` and implement the first unchecked deliverable on main. Follow its linked plan, write the scenarios first and run the relevant completion checks. Keep the checklist current and record any remaining work before handing off.

Read [AGENTS.md](../AGENTS.md), the [documentation map](../docs/README.md), [design](../docs/trust-internet-design.md), [workspace boundaries](../docs/architecture/workspace.md), [participant guide](../docs/applications/tn.md) and [agent guide](../docs/applications/signing-agent.md). Check `git status --short --branch`, inspect the current tree and run the [Linux setup](../README.md#build-and-test-on-linux), including both Cargo workspaces. Start at the first unchecked deliverable below. Read the linked plan for that part and carry its tests and documentation through before moving on. If work resumes, recheck the last passing scenario and keep any discovered prerequisites here.

| Order | Deliverable | Evidence required before checking it off |
| --- | --- | --- |
| 1 | [Local network and context](#1-a-useful-network-on-one-machine) | A fresh installation stores and reopens a signed note offline |
| 2 | [Private collections, keys and passwords](private-collections.md) | Two local installations use independent IDS processes over IPC. Only the selected personas and keys transfer |
| 3 | [Attachments, invitations and federation](devices-and-federation.md) | A second installation joins over IPC. Two networks exchange only agreed records and withdrawals take effect |
| 4 | [Recovery service and restore](recovery.md) | Two independent providers pass one contract. A clean installation recovers through either one |

- [x] Local network and context
- [x] Private collections, keys and passwords
- [x] Attachments, invitations and federation
- [x] Recovery and loss of all participant installations

### Resume and validation

- Run all socket-dependent checks through the [offline launcher](../tests/sandbox/README.md). On this host use the installed absolute path `/home/dragon/.local/bin/tn-ipc-test` followed by `spec features/applications/personal_network.feature`, `experiment experiments/network/local.py`, `architecture` or `workspace`. The parent sandbox blocks binding Unix sockets. Do not enable IP networking.
- Local operation and context pass 5 scenarios and 18 steps, zero skipped. The offline restart trial verifies the same receipt, note and signature with independent route verification. Formatting, workspace Clippy, rustdoc and guide links pass. The participant and persona regressions pass 7 and 8 scenarios. The independent SDK consumer and agent checks pass. The offline workspace run with local operation and the first two private collection cases passed all 172 scenarios and 679 steps, including the workspace unit, integration and documentation checks. The [private collection checklist](private-collections.md) has 12 passing private collection scenarios and 4 passing password scenarios. The independent consumer, terminal reveal and restore, both protocol vectors and all three local and identity walkthroughs pass. The offline workspace regression for deliverables 1 and 2 passed 28 features, 186 scenarios and 770 steps plus the unit, integration and documentation tests. Invitations and federation pass 30 features, 195 scenarios and 823 steps in the full offline regression plus the architecture, SDK and personal walkthrough. [Recovery](recovery.md) passed both provider implementations, two complete planned losses with password removal and selective restore, a separate fresh network after unplanned loss and damaged data cases.
- Offline full regression passed 32 features with 206 scenarios and 861 steps, plus 34 Rust tests. The nine focused reruns passed 56 scenarios and 262 steps without skips. All five unattended walkthroughs pass together with IP sockets disabled. The architecture checks, outside client, four Python fixtures, OpenSSL schedule comparison, workspace build, formatting of both workspaces, Clippy and rustdoc pass. A fresh local clone had no broken documentation links and regenerated all four fixtures. A second full regression including the pending-edit drill passed the same 206 scenarios, 861 steps and 34 Rust tests. The final display correction for peer expiry and revision passed the nine focused reruns.

### Agreed scope

- Run your own network locally without a paid provider or Internet connection. Use local IPC throughout. Defer Internet, Tor, I2P, Tailscale and custom privacy mesh adapters. Use ordinary network invitations and enrollment for every client, including your own devices. Support links, QR codes and files.
- Joining imports no existing personas or keys. Choose one or several personas for each installation. Review the contexts, collections and individual keys to include for each. Keep the remaining inventory private on the source.
- Remember services and applications per context. Support local storage and optional encrypted IDS storage for preferences, passwords and selected software key backups. The first password manager uses the CLI and SDK with a trusted local unlock prompt. Plan desktop and browser integration separately.
- Recover from random words and a separate card holding provider locations and verification details. The first snapshot covers network state, preferences and explicitly selected software signing keys. Restore bulk data separately. Let friends and independent providers implement the same service profile.

The remaining design choices are proposals to test and record in ADRs.

### Dependencies and transport

All four steps run on one machine using [existing IPC](../crates/trust-transport/src/pipe.rs). Give each participant, network operator and recovery provider independent processes and private homes. No IP listener, loopback connection, DNS, Internet service or VPN is required. Use these installations to test the same decisions a phone, home server or friend would make. Live communication across machines needs a future adapter.

Follow [attachment and bootstrap](../docs/trust-internet-design.md#attachment-and-bootstrap) and [circuit state and fulfillment](../docs/trust-internet-design.md#circuit-state-and-fulfillment). The attachment supplies initial trust and a way to reach bootstrap services. Later service routes can use their own supported transports. An adapter connects to an endpoint. The network and service still verify identity, admission and permissions. Joining one network requires no federation. Federation begins when independent authorities choose to recognize selected records.

A future mesh VPN can be a Trust Network application with its own service profile for coordinating peers. It can use existing identity, discovery and authorization services. The application and its local networking component would own tunnels, routes, NAT traversal and relays. Keep those responsibilities outside the core protocol. A Trust Network circuit authorizes communication with a service. It supplies no IP route to that service.

The recovery profile and independent provider tests can start with opaque fixture bytes after step 1. Restoring from a reachable provider needs no federation or VPN. The final drill exercises all three earlier steps, including rechecking existing federation agreements. Keep initial network creation independent of recovery services.

### Rules for every part

- Before changing ownership or a lasting contract, read the relevant [ADRs](../docs/decisions/) including [0001](../docs/decisions/0001-workspace.md), [0002](../docs/decisions/0002-ddd-cqrs-event-sourcing.md), [0003](../docs/decisions/0003-authorization-intent.md), [0005](../docs/decisions/0005-collection-resolution.md), [0006](../docs/decisions/0006-pre-release-compatibility.md), [0007](../docs/decisions/0007-service-revocation.md), [0008](../docs/decisions/0008-participant-client.md), [0013](../docs/decisions/0013-participant-signing-agent.md) and [0014](../docs/decisions/0014-personas.md). Write the next numbered ADR in the format of 0001, starting with the personal network boundary (expected 0015). Record tradeoffs and alternatives. Mark open decisions proposed, link superseded records and update the documentation map. These plans propose designs and grant no new authority.
- Write the listed Given/When/Then scenarios first, register modules in [the harness](../tests/acceptance/main.rs), add binary builds there, then implement one vertical slice at a time. Use independent processes and private homes with disposable credentials. Assert observable decisions, signed bytes, persisted state and what each party can see. Distinguish an explicit refusal from a broken test fixture.
- Keep `tn` dependent only on the public SDK within the workspace. Place shared contracts under `crates/`, provider decisions under `services/`, and provisioning and process composition under `tools/`. Follow the [dependency check](../tests/architecture/check.py). Add package READMEs, manifests, lockfiles, offline setup instructions, [outside-client](../tests/architecture/consumer/) coverage and [architecture checks](../tests/architecture/verify.sh) with each new boundary. No provider store access from the SDK or participant application.
- Document current behavior as it ships. Keep service rules, protocol obligations, local CLI behavior, migrations and decisions separate per the map. Update root quickstart, affected READMEs, rustdoc, [tests guide](../tests/README.md), design, guides and runnable demonstrations. Keep the default one-machine test run offline. Test help, JSON, examples, links, refusal, restart and interrupted writes. Never use a real password vault or personal keys in a trial.

### Teach the same journey in the README, guides and scenarios

Use one running example across all four deliverables. Mira starts with `personal@home`, saves a note and later attaches to `family`. She can use either network independently. Starting locally is the recommended first experience. Someone with a trusted attachment can still start directly as a participant in an existing network.

- [x] **Step 1.** Lead the [main README](../README.md) with a short path from installation to a working local Trust Network. Show how to start the local services and agent, create and enroll a persona, save a signed note, restart and read it again. Give the expected result and link to the operator guide. Keep the existing lab examples available separately. Make this the first journey in the [documentation map](../docs/README.md), [participant guide](../docs/applications/tn.md) and [tn README](../applications/tn/README.md). Cover those exact commands in `features/applications/personal_network.feature` and its acceptance steps.
- [x] **Step 2.** Extend the same example with optional private storage, a saved service preference and a second installation receiving one selected persona. Link the password and key custody guides from the README. In the private collection and password scenarios, verify what stays local, what the IDS receives and what the second installation can open.
- [x] **Step 3.** Add “Attach to another network” immediately after the local quickstart in the main README. Continue from the existing home without resetting it. Link to the [participant guide](../docs/applications/tn.md) for checking the invitation, registering a chosen persona, requesting access, switching contexts and returning home. Explain in the [design](../docs/trust-internet-design.md) and operator guides when federation is useful. Show that ordinary attachment requires no agreement between the networks. Explain the local IPC scope of the example and how an unavailable attachment method is reported.
- [x] **Step 4.** Link the recovery guide and loss drill from the main README and documentation map. Reopen the home note after separate data restoration, recheck the family attachment and report any unavailable services. State what a single-machine exercise can establish about recovery.
- [x] **For every step**, update the [test guide](../tests/README.md) with the corresponding feature paths, focused commands and expected observations. Run the published examples in clean temporary homes and compare their results with the scenarios. Verify README links and guide navigation from a fresh checkout. Publish commands only when the corresponding behavior works.

## 1. A useful network on one machine

Today the [operator fixtures](../tests/acceptance/resource_operators.rs) assemble the parts. [Opening a collection](../crates/trust-client/src/routing.rs) still requires a private directory lookup and [circuit admission](../services/circuit/src/lib.rs). The local installation must supply all three services. Hosting just the Identity Data Service (IDS) cannot provide independent offline operation.

### Provision and run

- [x] Add a small operator executable, proposed `tools/tn-node/`, composing the existing [runtime](../services/runtime/src/lib.rs), [Identity Resolution Service (IRS)](../services/directory/src/lib.rs), [Network Circuit Service (NCS)](../services/circuit/src/lib.rs) and [IDS](../services/identity/src/collections.rs). Reuse [operator enrollment and dispatch](../services/runtime/src/directory_host.rs). Extract shared host code from [Kerux](../applications/kerux/src/operator.rs) if necessary. No media application, lab wallets or test actors in the installation.
- [x] Give `tn init`, `tn start`, `tn status` and `tn stop` a narrow local operator interface. Use installed, trusted sibling binaries or a private control socket. Keep operator and service homes, participant preferences and the [agent vault](../tools/tn-agent/src/vault.rs) distinct. Specify who may administer each. Create the network authority and IDS with independent credentials, a pinned attachment and least-required circuit permissions. Have `tn init` attach the local network under its chosen alias, initialize a new agent vault through the trusted agent terminal if needed and preserve any existing agent vault. Keep the existing foreground agent and its trusted terminal. Starting a node must work before the participant vault is unlocked.
- [x] Use private, owner-only storage, explicit operator key protection, exclusive process locks, durable staged initialization, health checks and clean shutdown. Validate existing identities before reuse. Refuse conflicting homes. Recover an interrupted init without silently replacing any key. Default to local endpoints only. An unavailable external network cannot block the local one.
- [x] Let the owner explicitly enroll a locally selected persona via its signed registration and a disclosed recovery arrangement. Keep `network attach`, context selection and registration distinct. The operator authorizes the initial collection assignment and circuit permissions through a narrow administrative command. Never copy a participant wallet into provider storage. Reuse the existing definition, write, list and verified read paths. Check fresh key and placement evidence even over local IPC.

Target CLI journey in a fresh private home with the installed binaries on `PATH`. Have `tn collection create` request the assignment, confirm it at the operator console, then call the existing owner definition flow. Resume after a partial success without assigning a second collection. The first terminal runs `tn init --network home`, then `tn start` in the foreground. A second runs `tn-agent serve` after initialization of the vault by `tn init`. The third uses the following commands. Approve sensitive requests at the agent console. Have local enrollment show the proposed recovery credential and require its acceptance.

```sh
tn status
tn persona create personal
tn network enroll personal --network home
tn persona use personal --network home
tn whoami
tn collection create notes --schema personal/note/1
tn collections
key=$(printf Friday | sha256sum | cut -d' ' -f1)
printf 'Meet at the orchard' > friday.txt
tn put "notes/$key" friday.txt --schema personal/note/1 --expected 0
tn get "notes/$key"
```

### Remember the participant's working environment

- [x] Add `tn context show`, `tn service add NAME GUID --profile PROFILE`, `service list/show/remove`, `service default NAME --profile PROFILE` and `tn app default NAME --schema SCHEMA`. Use the [context directory](../applications/tn/src/local.rs) keyed by subject GUID and pinned issuer. Keep alias, service GUID, expected profile, trust evidence and explicit preferences there. Consult [discovery](../services/discovery/src/lib.rs) only on request. Recheck the signed descriptor, current credential, route and applicable pins before use. Never silently substitute another candidate.
- [x] Allow an explicit per-context list of preferred applications with `tn app remember NAME` and `tn app forget NAME`. Keep the existing `tn app list` as the management view of installed policy and bindings. Forgetting a favorite clears its defaults and leaves policy and bindings intact.
- [x] Display the selected context, remembered services, app preferences, collection defaults and unavailable entries without contacting every provider. Read installation policy and bindings from the [agent](../src/agent.rs). Saving a preference cannot install a program, grant access, select a different signer or enable execution. Keep executable paths, approvals and socket paths device-local. Respect [local discovery](../docs/decisions/0009-collection-discovery.md) and [explicit action execution](../docs/decisions/0012-action-execution.md). Connect at least one actual action preview to a saved choice. Display destination, acting persona, missing permissions and cost before dispatch. No side effects in previews.
- [x] Define a portable preferences export with versions and explicit inclusion. Include service and application names, intended defaults, groups, bookmarks and pins. Rebuild disposable catalogs. Make the export usable by private storage and recovery without including device authority or executing restored data.

Add `features/applications/personal_network.feature` and `tests/acceptance/personal_network.rs`. Exercise the CLI as an ordinary participant in a new home, including the following outcomes.

| Given | When | Then |
| --- | --- | --- |
| One Linux host, no Internet, no external operator | Initialize, enroll, write, stop and restart | The same GUID, pins, note, signature and receipt verify. No fixture keys or external dependencies appear |
| A partial installation or a second start | Retry setup and inspect status | No overwrite or duplicate service. An unavailable directory stops fresh admissions |
| Two personas and two network contexts reuse a service alias | Switch, rotate a key and open two browsers | Each sees its own choices. Neither agent bindings nor the other context change |
| A saved provider moves or its credential conflicts, or a preferred program is missing | Preview and attempt the action | Refresh legitimate routes, show unavailability or conflict and never silently redirect, spend or launch a program |

- [x] Add a local operator guide covering installation, paths, trust, restart, backup responsibilities and safe removal. Link it and the participant commands from the root README. Add an unattended `experiments/network/local.py` using the same installed commands, with Internet access disabled and no fixture wallets.

## Completion checks for a fresh session

Run from the repository root after setup. New feature paths, scripts and test targets below become runnable as the corresponding slices land. Run each focused case when introduced. Record scenario counts, require nonzero discovery and zero skipped steps. Include all additional checks linked in the individual plans.

```sh
set -eu
cargo build --workspace --locked --offline
for feature in applications/personal_network applications/private_collections applications/passwords network/devices network/federation services/recovery applications/recovery
do
    cargo test --locked --offline --test spec -- --input "features/$feature.feature" || exit 1
done
cargo test --locked --offline --test spec -- --input features/applications/personas.feature
cargo test --locked --offline --test spec -- --input features/applications/tn.feature
tests/architecture/verify.sh
python3 experiments/identity/tn.py
python3 experiments/network/local.py
python3 experiments/identity/private_collections.py
python3 experiments/network/personal.py
python3 interop/recovery_vectors.py | cmp - interop/recovery_vectors.json
cargo test --locked --offline --test recovery_vectors
python3 experiments/network/recovery.py
python3 interop/identity_resources.py | cmp - interop/identity_resources.json
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo doc --workspace --no-deps --locked --offline
cargo test --workspace --locked --offline
```

Run the operator, password, invitation, federation and recovery walkthroughs from empty installations over IPC. Include one final exercise connecting the same participant's local note, second installation, federation, encrypted records and restored network. Check off a deliverable only after code, scenarios, independent checks and guides agree. Retire the plans once the guides, ADRs and executable specifications stand alone.
