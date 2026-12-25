# Share a machine among applications

**Completed local trial · 25 December 2026** · [Resources and allocations](../docs/design/trust-network-resources.md) · [Desktop](../docs/design/trust-network-desktop.md#choose-your-own-host) · [Portable host](../docs/architecture/host-interface.md#what-an-implementation-agrees-to)

Mira leaves a settlement running while she edits a film. The editor needs room for the next scene. The game can rebuild its terrain tiles, but losing the last hour of play would ruin her evening. Let Mira give the editor priority, see what the change costs and return to the same settlement.

**First deliverable.** Measure a restricted worker and replay contention between two applications under a participant-selected budget. Demonstrate that spare capacity can move between them while the host remains responsive. Do this before adopting production graphics or changing the signed guest interface.

## Outcome and handoff

- The [worker traces and live data sweep](../docs/experiments/runtime-resources.md) support keeping per-turn execution and the current Linux policies. The first failed resident size was 16 MiB. Binary page delivery is a candidate for another experiment if data cannot be regenerated.
- The [allocator replays](../docs/experiments/desktop-allocation.md) demonstrate the two shortages, competing grants, release after failure, protected storage and metered delivery. [ADR 0104](../docs/decisions/0104-desktop-budgets.md) scopes the installed controls to one desktop. It enforces worker count and paces CPU between calls. Storage and delivery accounting beyond the existing host limits remain trials. A second process has a separate budget.
- [App limits](../docs/applications/tn-app.md#give-an-application-more-room) works in the terminal and GTK. The [named regressions](../tests/application-runtime/README.md#exercise-desktop-budgets) cover two processes, a delayed review, worker loss and recovery. No WIT, signed package or service permission changed. The comparison host matched both desktop policies.
- The [shared media handoff](../docs/experiments/graphical-applications.md#give-the-editor-the-map-texture) moved a 1,440,000-byte picture between applications. The scripted path restored the game, save and seven pins. The participant chose to cancel the export and keep playing in both publisher cases. Keep the optional game and editor out of ordinary admission.

The checklist below records the scope of this trial. Production graphics, a hard machine-wide guarantee, new provider agreements and cross-device capacity remain outside it.

## Start with the limits we have

| Boundary | Current Linux implementation | Question for the trial |
| --- | --- | --- |
| [Worker process](../runtime/tn-app/linux/policy.c) | 256 MiB address space and 10 cumulative CPU seconds. The worker, media decoder and confined CLI share policy source. | How long can a busy session run? What must stay separate for each role? |
| [Component turn](../runtime/tn-app/linux/worker/src/component.rs) | Compile once, instantiate per step. 16 MiB linear memory, 200,000 guest fuel units and 96 KiB host-call fuel per turn. | What does a turn actually consume, including instantiation and lifting the result? |
| [Host and pipe](../crates/trust-app-runtime/src/worker.rs) | One outstanding call, two seconds to start, 250 ms per call and 256 KiB per encoded message. | How much time and space go to encoding, copies, queueing and validation? |
| [Carried state](../crates/trust-app-runtime/src/lib.rs) and [private drafts](../runtime/tn-app/src/desktop/installed.rs) | 16 KiB carried between turns. Separately, up to 256 drafts of 16 KiB each per active copy and context. The installation cache has its own quota. | Which bytes must survive a turn, an interruption or loss of the entire worker? |

The [graphics repeat](../docs/experiments/graphical-applications.md#repeat-on-the-same-desktop) saved 8.6 µs per median turn with a resident world of **28 bytes**. The command payload was about 1/46 of the full logical image on an in-memory boundary. The live GTK pipe still sent full images. Neither measurement settles the cost of a large world behind a restricted worker.

## 1. Measure the whole operation

Start with the [restricted worker checks](../tests/application-runtime/README.md#test-a-restricted-worker) and [previous measurements](../docs/experiments/local-applications.md#worker-limits). One configuration mapped over 4 GB of virtual memory. Using that number as the amount of RAM consumed would distort every allocation that followed.

- [x] Start with an unchanged signed editor and a reviewed synthetic workload in the restricted worker. Record cold start, repeated turns, idle, foreground contention, review, cancellation and restart. Separate compilation, Wasm execution, host calls, serialization, pipe waits and presentation. Record CPU time, wall time, peak resident and mapped bytes, bytes copied, queue depth and longest stall. Report missing observations explicitly.
- [x] Repeat the [valley trace](../experiments/graphics/trace.json) with an optional test component and restricted harness. Reuse the simulation and compare state and picture hashes. The trial packages use a different Wasm interface. Keep them out of ordinary admission. Compare command and pixel delivery, including both worker and display boundaries. Count refusals when the current envelope cannot carry a result. See the [restricted comparison](../docs/experiments/graphical-applications.md#the-restricted-worker).
- [x] Sweep live world sizes independently of the carried state. Begin with 28 bytes and the 16 KiB boundary. Compare regenerating tiles, paging through bounded host-managed buffers and keeping a world resident where supported. Include sparse edits and a full scan. Record the first unsupported case. A 500 MiB resident world exceeds today's entire process ceiling.
- [x] Sustain demand past ten CPU seconds across the session. Observe worker loss, references, recovery and cumulative usage. Exercise stalled pipes and a guest that never yields. Keep the shipped deadlines and isolation intact during baseline measurement.

**Exit.** Publish reproducible traces, resource totals and failure points for a quiet desktop and a constrained one. Identify which cost would justify changing a boundary. Keep the [experiment optional](../docs/decisions/0071-ordinary-checks.md).

## 2. Allocate a shared pool

Build a deterministic allocator with a synthetic clock and pressure inputs first. Use the [transit scheduler](../docs/services/transit.md#compare-demand-with-departures) as a worked example of sharing spare capacity. Keep runtime policy local. No supplier, price, network claim or new service is needed.

- [x] Derive each pool from what the installation can enforce, the participant's policy and current device conditions. Protect capacity for review, cancellation, recovery and accounting before admitting applications. Define who serializes competing grants. Test two simultaneous desktop processes. If a common budget cannot be enforced, partition it explicitly or decline the shared guarantee.
- [x] Let an application describe the minimum for each usable mode, preferred capacity and useful maximum. The host chooses the reservation, current allowance, ceiling, priority, reclaimable portion and lifetime. Check that all required resources fit together before disclosing participant data. Release partial holds on refusal or timeout. Offer a cheaper mode when one exists.
- [x] Charge windows, helpers, buffers and background tasks to their parent allocation. Opening ten windows must not buy ten shares. Bind each child to the admitted release, instance, persona, context and generation. Count shared physical storage once. Preserve logical ownership and independent access checks.
- [x] Serve eligible reservations first. Divide surplus by participant-selected weights up to demand and ceilings. Lend only what can be recovered when needed. If capacity falls below outstanding commitments, stop new reservations, apply the disclosed shortage policy and record the shortfall against the original promise.

### Replay two shortages

Use these numbers as synthetic test inputs. Pick deployment defaults from the measurements.

- [x] **Memory.** After the host reserve, 768 MiB is available. The game holds 192 MiB of world data and borrows 256 MiB for tiles. The editor asks for 512 MiB. Only 320 MiB is free. Recover and verify at least 192 MiB before granting the editor's request. If only 128 MiB comes back, offer a 448 MiB mode if the editor accepts it, or decline. After the editor closes, allow the game to rebuild its cache. Verify the same world and selection throughout. See the [scaled replay](../experiments/graphics/pool.md).
- [x] **CPU.** Give the applications 100 ms of CPU time per interval. Reserve 20 ms each and divide the 60 ms surplus two to one in favor of the editor. With both busy and neither capped, expect 60 ms for the editor and 40 ms for the game. Split the game across ten workers and expect the same totals. Pause the game and let the editor take all 100 ms. Resume and restore the split in the next interval. Cut supply to 30 ms and report the 10 ms aggregate shortfall against the original reservations.

## 3. Enforce each grant where the work happens

| Resource | Implementation trial | Under pressure |
| --- | --- | --- |
| CPU | Measure scheduled CPU time per interval, eligible wait, parallelism and burst usage. Keep fuel and independent wall deadlines for runaway turns. | Defer lower-priority work and bound bursts. Restarting a process must not replenish the parent's allowance. |
| Memory | Track guest growth, compiler and worker overhead, host buffers, decoded assets and temporary copies. Distinguish address space, committed capacity and resident use. | Reclaim disposable host caches first. A guest acknowledgement alone frees no capacity. Measure actual release or retire the owning instance safely. |
| Storage | Account separately for scratch, reusable cache, pinned downloads, drafts, confirmed saves and pending writes. | Evict disposable copies only. Refuse growth before damaging a draft, a pin or the evidence needed to reconcile a save. |
| IPC and graphics | Bound individual messages, total in-flight bytes, outstanding transfers, draw work and decoded dimensions. Try bounded chunks for large objects. | Apply backpressure. Replace obsolete pictures while preserving key releases, decisions and service results. Stop idle clocks. |
| Audio and media | Charge the dependent decoder, buffers and presentation work. Measure underruns and queue latency. | Protect short playback deadlines under the selected policy. Stop dependent playback on instance loss. |
| Network and jobs | Track sustained rate, bursts and cumulative bytes separately. Require explicit authority for background execution, delivery and spending. | Pause eligible local work. Recover accepted operations with the provider. Persist consumed allowances across restarts where exhaustion matters. |

- [x] Exercise request, partial grant, refusal, renewal, voluntary return, pressure notice, expiry and revocation. Bound the request rate. Reject stale replies after replacement. Verify release exactly once on cancellation, crash or lost acknowledgement. Prevent rapid oscillation when capacity fluctuates.
- [x] Test a cooperative guest and one that ignores pressure. Keep a path to close either from trusted controls. Separate resumable state, a private recovery copy and an approved save. Explain any risk to unsaved work before a voluntary stop. Never report an interrupted save as successful.
- [x] Exhaust each resource alone, then combine memory pressure, a busy CPU and a stalled display during review. Race two admissions for the last reservation. Check that commitments fit, held capacity is counted and the surviving application can still cancel and save.

**Decision.** Choose the smallest enforceable design from the measurements. Compare per-turn execution, host-managed working data and opt-in resident sessions with the same workloads. If a new Linux policy is justified, test it separately for each affected role. Retain independent hard bounds on parsing, execution and confinement. Refuse unsupported guarantees.

## 4. Give the participant control

- [x] Try Automatic, Economical, Performance and Custom policies. Make Automatic usable without tuning. Let Mira change the pool, favor one application temporarily, limit background work and restore defaults. Test focus changes, battery pressure, sleep and resumption. A guest cannot promote itself by asking repeatedly.
- [x] Show demand, reservation, current grant, actual use and cause of delay together in the trusted terminal and GTK displays. Label estimates and gaps. Explain a refusal in terms of what would make the task fit. Keep other applications' identities and usage out of guest responses.
- [x] Ask a participant to diagnose a stalled export, release enough capacity and resume the game without losing work. Repeat with two competing applications from the same publisher. Check that increasing memory never expands file, signing, network or spending permissions.

## 5. Agree on the portable contract and ship

- [x] Keep local scheduling, Wasmtime fuel and operating system controls behind the host. Specify portable units and observable outcomes only where the guest must adapt. Decide which needs belong in signed release declarations, which can change at runtime and how to handle applications that declare none. Test changes of release, rollback and refusal before opening a private document.
- [x] Before changing a lasting boundary, [record the decision](../CONTRIBUTING.md#record-architecture-decisions). Review [host authority](../docs/decisions/0030-local-application-authority.md), [private storage](../docs/decisions/0034-sandbox-storage.md), [portability](../docs/decisions/0058-portable-host-interface.md), [confinement](../docs/decisions/0060-application-sandbox.md) and [participant rules](../docs/decisions/0079-participant-rules.md). A pressure event must never supply the activation for a service effect.
- **Conditional, unchanged interface.** If the interface changes, update the [guest kit](../guest-kit/), signed fixtures, admission, worker, [host contract](../docs/architecture/host-interface.md) and [independent host](../tests/architecture/compat/) together. Compare the same signed guests under equal and unequal grants. Verify that a small terminal can still run ordinary forms and decline unsupported workloads.
- [x] Add named regressions under [runtime tests](../tests/application-runtime/) and [features](../features/applications/). Follow [checkout instructions](../AGENTS.md) for focused tests, the application rebuild and offline isolation, activity, files, media, graphical, compatibility, release and architecture checks. Verify the ordinary installation with experiments absent.

**Handoff.** Use the measured allocations in the [shared media trial](graphical-applications.md#5-share-media-across-games-and-ordinary-views). Check that the host can reclaim disposable textures for the editor while the game keeps its world and [offline packs](graphical-applications.md#6-distribute-a-game-and-its-media). Publish results, remaining constraints and the participant guide with the implementation. Remote compute, trading capacity and transferring allowances between devices remain separate projects.
