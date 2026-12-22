# Run the same service checks over local pipes and QUIC

**Retired · 20 December 2026** · [Verification record](#verification-record) · [Transport guide](../docs/architecture/transport.md) · [Offline tests](../tests/sandbox/README.md) · [Network lab](../tests/netlab/README.md)

Mira shares Friday's note with Jo. Jo reads it, leaves the circuit open and tries again after Mira withdraws the grant. Changing the link must leave the first read verifiable and the second explicitly refused. A disconnected reader proves nothing about withdrawal.

Start with this one case. Build once, run it with four configurations and compare the evidence. Then use the same approach for other services that offer the same operation on both paths. Keep the [distinction between a circuit and a route](../docs/trust-network-connectivity.md#what-the-application-sees) visible in the tests.

## 1. Establish the boundary and audit direct connections

The [client](../crates/trust-client/src/routing.rs) resolves the assignment and opens a channel. [Route policy](../crates/trust-transport/src/routes.rs) supplies a [stream](../crates/trust-transport/src/endpoint.rs) from a [FIFO pair](../crates/trust-transport/src/pipe.rs) or [QUIC](../crates/trust-transport/src/link/mod.rs). The [server](../services/service-host/src/directory_host.rs) dispatches both through `serve_operator`. The LAN reader has a smaller set of allowed operations. Veth, TUN and TAP carry the same QUIC adapter.

- [x] Find `connect_local()`, `pipe::connect`, `local_path()`, `UnixStream` and `UnixListener` across the workspace. Trace both ends, including imported aliases, listener setup and subprocess pipes. Start with the inventory below. Record the caller, intended exposure and test covering each exception in the [architecture checks](../tests/architecture/README.md).
- [x] Add a focused check there for new direct service dials outside the adapters. Check the relevant calls and imports, document the limits of a source scan and test it against an unapproved call and a permitted fixture. Review new exceptions individually.

| Existing path | Disposition to verify |
| --- | --- |
| [Signing agent](../tools/tn-agent/src/policy.rs), [operator requests](../crates/trust-client/src/local_operator.rs), node shutdown | Keep Unix sockets local. Preserve [process identity and custody](../docs/decisions/0013-participant-signing-agent.md). Test that a reader cannot invoke operator commands. |
| [Service listeners](../tools/tn-node/src/standalone.rs), [provider setup](../tools/tn-node/src/provider.rs), [Kerux operators](../applications/kerux/src/operators/mod.rs) | Keep trusted path checks at local setup. Identify which handlers already accept a stream and which profiles have a remote listener. |
| [Service Host relay](../services/service-host/src/lib.rs) used by [Kerux](../applications/kerux/src/operator.rs) | Trace the subprocess-to-FIFO bridge. Keep it local if that is its contract. If callers require routed delivery, test a policy-selected stream with the original signed introduction. Keep [live transit](../docs/decisions/0053-transit-authority.md) separate. |
| [Recovery client](../crates/trust-client/src/recovery.rs) and [provider](../services/recovery/src/main.rs) | Local bootstrap by [ADR 0027](../docs/decisions/0027-recovery-service.md). Defer remote recovery to a separate decision covering bootstrap without the lost directory, service pins and admission limits. |
| [Old grant rejection](../tests/acceptance/collection_exit.rs), [local screening baseline](../experiments/network/lab/screen/workshop.rs) | Preserve deliberate direct calls. One forces a request to the wrong provider, the other measures local carriage. |

Follow [ADR 0023](../docs/decisions/0023-connection-methods.md) and [ADR 0050](../docs/decisions/0050-routed-destinations.md). For genuine service bypasses, reuse the existing route policy and test selection, wrong credential, wrong profile, missing contact and refusal. Never interpret a remote path as permission to open a local file. Keep signed records unchanged.

## 2. Share the signed note scenario

- [x] Capture the current [device scenario](../features/network/devices.feature), [Rust steps](../tests/acceptance/devices.rs) and [network trial](../experiments/network/lab/note.py) before moving checks. The local fixture imports a wallet. The network reader uses an agent. They also change permissions in different orders.
- [x] Extract one ordered sequence of owner actions and reader checks in the existing guest script. Run the two roles in separate working directories with fresh homes and agents. Give the FIFO driver a private rendezvous directory and local invitation. Let the network driver prepare its interface, signed contact and reader admission. Pass only the public setup data and synchronization messages between roles. Keep owner actions on the owner's local installation.
- [x] Adapt [note-reader](../experiments/network/lab/reader.rs) to obtain an `Authority` from either installation. After setup, use the same agent, SDK calls and assertions. Keep one collection handle open through withdrawal. Wait for the verified read before withdrawing and for the provider's confirmation before retrying. Use bounded real deadlines.
- [x] Keep the [Cucumber scenario](../features/network/devices.feature) as the offline entry point. Connect it to the shared case once step 3 makes the reader available. Retain checks unique to the original fixture, including collection listing and owner access. Keep the guest role protocol compatible with the relay and interactive console. Remove duplicate assertions only after comparing coverage.

| Owner action | Required reader observation on every path |
| --- | --- |
| Enroll Jo and grant Friday | The item grant alone cannot open the service circuits. Use the winning reader's identity when two people race for an offer. |
| Permit directory and storage separately, then withhold private lookup with both permitted | Identify the missing permission at each step. Reject a timeout or missing service as evidence of denial. |
| Permit lookup and both circuits | Verify Friday's exact revision, signature, receipt and content against the owner's evidence. Monday remains private. |
| Withdraw Friday after the live reader confirms success | Require an explicit item permission refusal on that same handle and on a fresh read. Mira can still read Friday. |
| Restart the operator and reconnect | The withdrawal persists. Retrying the winning enrollment recovers the original receipt. |

Keep extra checks for each adapter. The [reader boundary](../docs/decisions/0052-reader-attachment.md) must still reject provider callbacks, writes and administration. Retain [neighbor and service authentication](../docs/decisions/0051-service-transport.md), damaged pins, delivery interruption and link counters in the network lab. Keep FIFO path validation and IP denial in the IPC sandbox. Preserve the one-use offer race and the [per-read authorization rule](../docs/decisions/0025-item-readers.md).

## 3. Run one build in both sandboxes

At baseline [spec](../tests/sandbox/build_spec.py) published nine executables in `target/debug/acceptance/`. The [network launcher](../tests/netlab/launcher.c) opened ordinary debug programs and an example from `target/debug/examples/`. Equal source revisions can yield different executables.

- [x] Extend the acceptance build with the existing `note-reader` example in the same temporary target and profile. Include it in the manifest, [IPC file list](../tests/sandbox/launcher.c) and [guest verification](../tests/sandbox/run.py). Support the independent [source test build](../tests/acceptance/main.rs) too. Keep one published set and discard intermediates.
- [x] For the direct note workload, pin only `tn`, `tn-node`, `tn-agent`, `note-reader`, the manifest and the guest script in the network launcher. Verify the mounted programs in each guest. Compare the four actual executable digests, manifest ID and script digest across all runs. Update the [matrix runner](../tests/netlab/run.sh) and build instructions so changing medium never invokes Cargo.
- [x] Preserve [read-only descriptor mounts](../docs/decisions/0054-offline-acceptance-programs.md). Test mixed builds, missing files and writable mounts. Keep checkout code inside the guests. Never give the IPC guest IP sockets or the network guest a checkout mount.

**Host dependency.** The fixed file lists and embedded network supervisor require owner review and reinstallation of the [IPC](../tests/sandbox/README.md#install-a-trusted-copy) and [network](../tests/netlab/README.md#install) launchers. Keep approval scoped to each installed absolute path. Keep the previous launcher pair and matching artifacts available for rollback.

## 4. Compare observations and prove the check can fail

At baseline the [supervisor](../tests/netlab/supervisor.py) waited for guest assertions and stage acknowledgments, then emitted fixed summary values. Have the guests report the actual operation, stage, result and verification outcome. Forward only bounded, redacted records. Capture them from the focused IPC run too.

- [x] Extend the [independent checker](../experiments/network/lab/check.py) to validate each ordered trace against the table before comparing the four traces. Verify signatures and compare receipts inside each trial. Across trials compare the sequence of decisions and evidence checks. Fresh identities, timestamps and packet counts will differ. Exclude secrets, note contents and raw credentials from reports.
- [x] Check the selected path independently. Require the IPC isolation probe and FIFO exchange, or the requested virtual device with bidirectional workload traffic. A successful wiring probe alone cannot pass. A missing medium leaves the comparison incomplete.
- [x] Add [negative tests](../experiments/network/lab/test_lab.py) for a missing or reordered stage, mismatched executable digest, changed revision, unexpected success and disconnect in place of refusal. In a live trial, deliberately omit withdrawal and confirm the checker detects the second successful read.

## Verification and handoff

Use these existing entry points for the baseline and retain them through implementation. For the baseline only, [build the network programs](../tests/netlab/README.md#read-a-note) before running the commands below. After step 3 the single acceptance build should suffice for these four runs.

```sh
python3 -B tests/sandbox/build_spec.py
~/.local/bin/tn-ipc-test spec features/network/devices.feature
~/.local/bin/tn-net-test note veth
~/.local/bin/tn-net-test note tun
~/.local/bin/tn-net-test note tap
```

- [x] Provide one documented comparison command for the four saved reports. Require successful launcher exits, complete evidence, matching artifacts and every expected result. Retain the [existing network checks](../tests/netlab/README.md) for each run.
- [x] Measure build time, retained bytes and elapsed time per path against the [offline baseline](../docs/experiments/offline-tests.md). Keep real IP trials separate from offline development and integration. Target under five seconds for development and under thirty seconds for integration after building once. Run architecture, offline system, independent workspace and the network matrix before retiring the plan.
- [x] Repeat the method for public resolution and a selected range read with a verified digest. Add a service to the comparison only where both endpoints intentionally offer it. Record any remaining transport-specific dependencies, results and reproduction commands in the relevant guides and experiments.

## Verification record

On 20 December 2026 the owner installed both launchers. Their hashes matched the checkout builds. The [four saved reports](../docs/experiments/virtual-links.md#measurements) agree on build `e7557f65d1d15bff`, including the four executable digests and the shared script. All four readers resolved the winning credential, verified Friday, received an explicit refusal on the original circuit after withdrawal, recovered the enrollment receipt after restart and verified a 200-byte range across the 128 KiB boundary. The live FIFO control omitted withdrawal. The checker rejected the second successful read.

The [offline results](../docs/experiments/offline-tests.md#shared-reader-build) cover build cost, retained size, independent workspace and all three tiers. The [network matrix](../tests/netlab/README.md#screen-a-film-and-account-for-the-trip) passed all 34 trials. That includes three direct note and three calculator runs, plus probes, relays, three screening workloads, buyer races and capacity checks on each of veth, TUN, TAP and mixed links. The mixed console also completed link interruption, withdrawal and restart.

To replay the evidence offline or collect fresh reports after building once, follow the [reader guide](../tests/netlab/README.md#read-a-note). The installed IPC launcher passed the architecture suite, including the connection scan and agent policy tests. The [connection inventory](../tests/architecture/README.md#local-connections) records the remaining local dependencies. No service needed a new remote listener. The earlier launcher pair, matching programs, role scripts, fixture and reports remain under `target/transport-baseline/` on this host. Both retained nine-program sets verify as `5de43c9ccc491a05`. Keep those files together for rollback. Cleaning `target/` removes that local backup.
