# Dependency and client checks

After [fetching both workspaces’ dependencies](../../GETTING_STARTED.md#build-on-linux), run `python3 tests/architecture/check.py` from the repository root for a read-only check of the resolved Cargo graph. It follows indirect edges, including build and test edges, with all features enabled. It keeps transit, file inspection, the Service Host and embedded engines out of the SDK, Application Runtime and tn-app. The SDK also excludes the Application Runtime. It rejects workspace targets sourced from `experiments/`. It checks every local package for a guide and inspects the consumer's separate workspace.

Run `tests/architecture/verify.sh` to build selected packages individually and exercise the standalone SDK consumer. The script provisions a temporary calculator installation, then invokes the consumer with a public attachment, a single caller wallet and the service command. Mira receives 42 and the observer receives a circuit refusal. A generic subprocess failure fails the check. The [signing checks](agent.py) also exercise the controlling terminal, a selected SDK signer, policy limits and an external signer. The independent client gets the same answer without reading a wallet.

The [persona checks](personas.py) copy the outside client into separate calendar and publisher homes. They inspect public responses, refusals and redacted decisions, keep handles alive through switches, and exercise expiry, path changes, backup restore and failed writes. One interpreter selects separate personas for two issuers with the same network GUID, checks the wrong directory and task route and restarts. It also acts as a host with two concurrent task handles. It swaps handles, retries introductions, attempts a substituted record, closes the parent and changes persona. The interpreter entries in the tests are temporary fixtures. Do not authorize a general interpreter in a personal policy. The [persona scenarios](../../features/applications/personas.feature) run these trials alongside independent operators.

The `--publications` check derives home and refreshes a signed selection twice using only the participant SDK. The [public mirror scenario](../../features/services/public_mirrors.feature) runs `--public-home` with an attachment, reader wallet, publisher GUID and Directory GUID. It follows the first journal linked from home and checks a repeated read. The [consumer](consumer) has a separate manifest and lockfile. The checks place its executable alongside the other programs in the same Cargo target directory. After a root SDK dependency change, refresh it with `cargo generate-lockfile --manifest-path tests/architecture/consumer/Cargo.toml` and repeat the checks.

The metadata rules also run in `cargo test --test architecture`. The [migration inventory](../../docs/architecture/migration.md#data-compatibility) covers comparisons between releases.

## Build each side in isolation

The [separate builds](separate_builds.py) copy selected source trees into fresh directories under `target/`. First cache the [native dependencies](../../GETTING_STARTED.md#build-on-linux) and [worker dependencies](../../runtime/tn-app/linux/). With the system Rust toolchain, run

```sh
python3 -B tests/architecture/separate_builds.py native
```

The native installation includes the CLI, host, agent, worker and personal network operator. Only the WIT comes from the guest kit. The check omits the starter inventory, every application and all signed packages. It verifies an empty installation. Use the [IPC launcher](../sandbox/README.md#check-local-applications) with `apps releases` to exercise later approval, restart, removal and recovery.

For the other direction, follow the [guest build setup](../../applications/releases.md#rebuild-the-guest). With Rust 1.89.0 and the Wasm target selected, run

```sh
python3 -B tests/architecture/separate_builds.py applications
```

The kit builds its example. The reference applications rebuild and compare the component and signed release bytes using the kit and test signer. A [test-only inventory caller](../fixtures/applications/inventory.rs) builds in a temporary copy of Caller and must match the component used in the consent scenario. No native runtime or service sources are present.

## Local connections

The [connection scan](connections.py) runs with the metadata checks. The [adapter](../../crates/trust-transport/src/endpoint.rs) opens a FIFO only after [route selection](../../crates/trust-transport/src/routes.rs) or an explicit local request. An IRS or IDS reader can use QUIC. Keep the signed placement separate from the contact chosen at each installation. The [device scenarios](../../features/network/devices.feature) cover wrong profiles, unavailable endpoints, refused operations and a changed next hop.

| Caller and receiving end | Exposure and check |
| --- | --- |
| SDK agent client in `src/agent.rs` to `tn-agent` main and policy, [task parent liveness](../../runtime/tn-agent/src/task.rs), external signer socket pair in `sign.rs` | Local Unix peers with process and executable checks. [Agent trials](agent.py) exercise the policy and external signer. |
| `trust-client/local_operator` to `tn-node` requests, node stop client to the node console | Local `apply` and shutdown sockets. The operator decides permissions. The [LAN reader](../netlab/workloads/reader.rs) must fail to request operator authorization, invoke a provider callback or write a definition. [Personal network tests](../../features/applications/personal_network.feature) stop the node. |
| Client bootstrap, invitation and local route installation, node setup, provider and request validation | Validate trusted paths before starting or registering a service. [Devices](../../features/network/devices.feature) and [private collections](../../features/applications/private_collections.feature) use independent operators. |
| Node directory and data FIFO listeners and the LAN reader | Both hand streams to [Service Host dispatch](../../services/service-host/src/directory_host.rs). The remote reader permits a subset of IRS and IDS operations. The [shared case](../netlab/README.md#read-a-note) exercises both. |
| Standalone node services and media [operator listeners](../../tests/src/operators/mod.rs) | Record Directory, Archive, catalog, swarm, accounting and payment handlers take streams or their halves. These installations bind local FIFOs. See [publications](../../features/applications/publications.feature) and [media operators](../../features/services/media_operators.feature). |
| `service-fixture operator relay` to [Service Host relay](../../services/service-host/src/lib.rs) | The [screening client](../../tests/media/screen.py) starts a subprocess with private stdin/stdout. The bridge checks and forwards the original signed introduction to a locally resolved FIFO. This bridge has no live transit authority. The [outside client](consumer) also tests subprocess channels to a calculator. |
| Recovery client to `tn-recovery`, node recovery, agent restore and backup fixtures | [Local bootstrap](../../docs/decisions/0027-recovery-service.md) without the lost directory. [Recovery](../../features/services/recovery.feature) checks reconstruction and the outside client tests an unsupported adapter. |
| [Old grant](../acceptance/collection_exit.rs) and [screening](../netlab/workloads/screen/workshop.rs) | Force a request to the replacement provider to check rejection. The [FIFO benchmark](../../experiments/network/lab/fifo.py) measures local carriage on its own listener. |
| [Key recognition](../acceptance/key_recognition.rs) and [service registration](../acceptance/service_registration.rs) fixtures | Bind private listeners for controlled directory answers and service availability. |
| [Restricted Collection sessions](../acceptance/authorization/restricted.rs) | The test provider accepts a private FIFO for each [direct or routed opening](../../features/services/authorization.feature). The fixture dials that same path to release the waiting listener if setup fails. |

Run `python3 -B tests/architecture/test_connections.py` for allowed and forbidden examples. Review each additional occurrence with its two endpoints and coverage before updating the inventory. The scan counts Rust spellings per file, including grouped and renamed imports. It cannot resolve types, follow arbitrary re-exports, see generated code or distinguish a replacement at the same count. Strings and comments can confuse it. Review subprocess arguments, service exposure and route policy separately.
