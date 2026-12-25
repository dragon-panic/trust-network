# 0060. Run portable applications and media in separate sandbox processes

Accepted on 2026-12-21.

[ADR 0104](0104-desktop-budgets.md) adds admission and pacing across the desktop’s restricted workers.

A participant opens one recording in Viewer. Even a trusted player can encounter a malformed recording. A faulty player could also ask for every other item in the library. Running the application and the codec together would expose application state to a parser failure and give both programs the combined permissions of the process.

## Decisions

Adopt the [portable host contract](0058-portable-host-interface.md) for local sandboxed applications, including [Home](0057-desktop-intents.md). The reference Linux application sandbox includes a restricted Wasm worker and a separate restricted media decoder. Under [ADR 0030](0030-local-application-authority.md), the worker is required for every guest and the decoder is required for media playback. A text-only installation can omit playback. A host unable to enforce a required boundary refuses that operation.

| Responsibility | Owner and limit |
| --- | --- |
| Decide what may run | The trusted installation admits exact releases and selects the worker binaries. The host validates proposals and owns input, prompts, grants, cancellation and recovery. Guests cannot choose executables. |
| Run application code | The [restricted worker `tn-worker`](../../runtime/tn-app/linux/worker/src/main.rs) compiles and executes the admitted Wasm component behind bounded pipes. It receives only that instance's state, events and scoped references. Keep filesystem, network, agent and device access outside. |
| Obtain the selected bytes | The [host](../../runtime/tn-app/src/media.rs) binds the approved selection to a trusted source. An [installed source](../../tests/fixtures/tn-source.rs) verifies the revision and delivery terms. Paths, keys and supplier selection stay outside both workers. |
| Decode a stream | The [restricted decoder `tn-decode`](../../runtime/tn-app/linux/media/src/main.rs) receives bounded media input. It can return only the agreed raw audio and picture blocks with timing. Give it neither executable mappings nor the application worker's state. |
| Present a session | The trusted [presenter `tn-present`](../../runtime/tn-app/linux/media/src/present.rs) owns devices, validates output, bounds queues and stops the decoder. The host binds the session to the approving context and responsible instance. |

Apply confinement before consuming component or media input. Keep separate [process policies](../../runtime/tn-app/linux/policy.c) for the two roles. A runtime that publishes compiled code needs permissions the decoder can do without. A failed check, lost worker or stalled decoder must leave the host able to end dependent work, discard stale approvals and recover. Never retry through an unrestricted executable. Reconcile previously dispatched service operations with their provider.

## Consequences

The Linux installation owns maintenance of the runtime, policy, codecs and presenter. Keep them out of the participant SDK and network services. Keep [Kerux delivery rules](0029-kerux-webm.md) in the source and application. A desktop or player can change without acquiring access to the other application's [private files](0034-sandbox-storage.md).

A host on another platform can implement the same semantic contract with different isolation mechanisms. Report its protections separately. The [independent host comparison](../experiments/local-applications.md#portable-desktop-trial) establishes agreement on synthetic cases. It gives no evidence of process isolation.

The [policy probes](../../tests/application-runtime/isolation.py), [worker fault tests](../../runtime/tn-app/tests/failure.py) and [media checks](../../tests/application-runtime/media/README.md#check-both-decoders-and-the-presenter) exercise different failure paths. Keep the [reviewed input limits](../experiments/local-applications.md#scope-of-the-review) in force. This decision grants no admission to arbitrary downloaded code or media.
