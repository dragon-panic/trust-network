# Graphics for games and interactive applications

**Offline trial · 25 December 2026** · [Desktop design](../docs/design/trust-network-desktop.md#choose-your-own-host) · [Portable applications](../docs/decisions/0058-portable-host-interface.md) · [Sandbox](../docs/decisions/0060-application-sandbox.md)

[Run the optional experiment](../experiments/graphics/) · [Measurements, decisions and limits](../docs/experiments/graphical-applications.md)

The automated trial uses reviewed synthetic packages and a separate Wasm profile. Keep the small command batch for further trials. Leave the installed host, trusted devices and ordinary worker alone. The [repeat measurements](../docs/experiments/graphical-applications.md#repeat-on-the-same-desktop) found no 2D bottleneck to justify acceleration.

## Follow-up

- [ ] Before proposing a worker change, measure the same simulation through a restricted worker. Separate serialization, pipe transfer and presentation from Wasm execution. Compare the command payload with the full RGBA transfer used by the live GTK display. Keep ordinary component limits in force.

### Physical-display follow-up

- [ ] Run [the live map and chart](../experiments/graphics/README.md#use-the-trial) with participants. Record input to first visible change, navigation and assistive technology feedback, focus after review and behavior under resizing. The private display supplied no after-paint timestamp. The frame measurements below end at a software buffer.

## Scenario

Mira opens a settlement game. She pans across the river, selects a mill and pauses. The mill still turns when she resumes. She changes the language of the menus and the size of the text. The river stays where it was. When she saves, the host can ask where the save should go without passing the next keystroke to the game.

Try one graphical surface inside an ordinary declarative view. The application supplies the artwork, rules and simulation. The surrounding menus, settings, accessible controls and host reviews use the [shared presentation contract](presentation-and-localization.md). A map editor or chart should be able to use the same surface without running a game loop.

Coordinate with the [A2UI compatibility plan](a2ui-compatibility.md#leave-room-for-graphics). Reuse its proposed drawing area description, capability cases and accessible alternative. This trial must establish how to draw and deliver focused input within that area. Keep the drawing session local and independently bounded. Replaying an exported form cannot restore a live graphics session.

**Acceptance test.** Freeze two supporting renderers. Give an independent author the public kit. Install their signed application on both without changing either renderer or adding an application-specific host path. Then add a renderer from the contract and run the same package unchanged. Record the package and executable digests before and after each trial.

## 1. Establish the cost and the limits

The [current worker](../runtime/tn-app/linux/worker/src/component.rs) compiles once, instantiates a component per step, accepts no imports and limits carried state to 16 KiB. Its [pipe](../runtime/tn-app/linux/worker/src/main.rs) caps an encoded frame at 256 KiB. A single 1280 × 720 RGBA image takes about 3.5 MiB before encoding. The existing [SDL presenter](../runtime/tn-app/linux/media/src/present.rs) owns devices and consumes bounded media blocks. It has no game input or drawing interface.

- [x] Build a disposable, offline benchmark with an original tile map, moving figures, a camera, selection and a pause control. Fix the seed and record a sequence of inputs and simulation steps. Also draw a static map that changes only on interaction.
- [x] Compare redrawing a small pixel buffer, uploading only changed regions and submitting one batch of drawing commands against cached images. Test at two viewport sizes and increasing object counts. Measure bytes copied on each boundary, queue depth, CPU, memory, startup, input to the completed software buffer and median and 95th percentile frame times. Measure input to visible response in the [physical-display follow-up](#physical-display-follow-up). Separate simulation, transfer and presentation costs. Report hardware, resolution and software rendering.
- [x] Use 60 Hz at 1280 × 720 on a named reference desktop as a first target. Report missed 16.7 ms deadlines and results at 30 Hz. Check idle work on the static map and while paused. Compare installation size and terminal startup with graphics disabled.

**Decision.** Choose the smallest useful drawing vocabulary from the traces. Keep a pixel path if it earns its cost. Do not raise the ordinary application limits to accommodate an experiment.

## 2. Specify a portable surface

| Boundary | First trial |
| --- | --- |
| Declarative view | A stable surface ID, logical size, aspect and scaling policy, accessible name, description and companion actions. The host assigns the visible rectangle, clip and focus. |
| Resources | Load a bounded set of digest-checked package assets once. Return opaque handles scoped to the instance and session. External files and network assets require their usual independent approvals. |
| Drawing | Try clear, transformed sprites, rectangles, paths, clipping, blending and text. Define coordinates, draw order, colour, alpha, font selection and missing resources. Submit a bounded binary batch per frame. |
| Input | Deliver focused keys, pointer or touch positions in logical coordinates, resize and focus changes. Try gamepad actions and remapping. Host navigation and cancellation remain reachable. |
| Time and audio | The host supplies elapsed time and schedules draws. The game advances in fixed steps. Try a separate bounded mixer for short sounds, with host volume, mute and stop. |

- [x] Define versioned required and optional features, including which combinations can run without continuous updates, sound or acceleration. Reject missing requirements before disclosing participant data. Demonstrate an optional text map or a separately installed graphical presenter from a terminal. Explain unsupported games before launch.
- [x] Compare a Canvas-style command set with a small guest library translating the drawing and input subset of SDL. Publish the supported operations and the cost of porting a small example. Keep native window creation, device handles, filesystem calls, arbitrary scripts and raw graphics contexts outside the guest.
- [x] Specify how localized text, zoom, high contrast, reduced motion, keyboard navigation and an accessible selection list work alongside custom art. Verify that selecting the mill through the list and through the canvas yields the same selection.

**Exit.** Replay a recorded batch in a software reference renderer. Reject unknown commands, non-finite coordinates, oversized images, stale handles, overflowing lengths and excessive nesting or draw work before submission. A malformed batch leaves the last good picture and an operable host.

## 3. Decide when a persistent session is justified

- [x] Compare the existing step model with an opt-in long-lived Wasm instance for the same simulation. Keep ordinary forms and static graphics on the simpler path wherever possible. Measure keeping world state resident and sending only inputs and draw batches.
- [x] For the persistent trial, bind the session to the admitted release, instance, persona and context. Set and test explicit memory, execution, asset, audio, frame and wall-time budgets. Bound the queue and discard obsolete pictures under load. Never drop a release of a held key, a participant decision or a pending service result.
- [x] Test pause, backgrounding, resize, device loss, review, resume and exit. Revoke focus during a review, clear held inputs and reject queued events from the old surface. Clip game drawing below protected host controls. Test a game painting a counterfeit approval and one that never yields.
- [x] Model a [phone interruption](presentation-and-localization.md#keep-the-operating-system-replaceable). Rotate the display, lose the surface during a touch, suspend audio and recreate the display after a long sleep. Rebuild textures from authorized assets. Check for a stuck gesture, a burst of missed ticks, duplicate sound or an unintended network request. Measure idle wakeups and distinguish resuming a live session from reopening a confirmed save after termination.
- [x] Distinguish live simulation state from an explicit save. Round-trip a versioned snapshot through an authorized save, deny a second save and recover from the last confirmed snapshot after worker loss. Never persist live handles. Tear down dependent resources and sound on instance loss or context change.

**Decision.** Review the measured benefit and failure containment before adopting a persistent worker. Keep [accepted service operations](../docs/architecture/host-interface.md#optional-presentation-and-jobs) independently recoverable. A simulation tick cannot authorize a purchase, publication, file handoff or network request.

## 4. Run the same game on two displays

- [x] Compare native [SDL rendering](https://wiki.libsdl.org/SDL3/CategoryRender) with browser [Canvas](https://developer.mozilla.org/en-US/docs/Web/API/Canvas_API) using the same signed guest and Rust host. Test embedding in a GTK view or opening a host-owned companion window. Measure focus, scaling and accessibility before choosing. Keep simulation and hit-testing rules in the game.
- [x] Replay identical input and time sequences. Compare world state, selected objects, save contents, effects and refusals exactly. Compare representative images with documented tolerances for fonts and rasterization. Test constrained hardware, stalled presentation and a host with graphics unavailable.
- [x] Run the independent application and renderer tests above. Use a second example outside games, such as an interactive chart. Check contract behavior and refusal with the [independent host](../tests/architecture/compat/). Two displays sharing one dispatcher count as one host.

## 5. Evaluate accelerated graphics separately

Only pursue this stage for a measured 2D bottleneck or a concrete 3D application. Compare a shared Rust [wgpu](https://wgpu.rs/) presenter with a browser WebGL or WebGPU backend on the same scene. Start with meshes, textures, cameras, instances and fixed materials. Measure startup, upload bandwidth, frame pacing, GPU memory and device recovery. Keep custom shaders, compute, readback and direct buffer sharing out of the first trial. Each needs a separate analysis of isolation, resource accounting and failure recovery.

## Handoff

Keep prototypes optional under [the experiment policy](../docs/decisions/0071-ordinary-checks.md). Publish the seed, input trace, measurements, unsupported operations and failure cases. Record a [decision](../CONTRIBUTING.md#record-architecture-decisions) before changing the signed interface, worker lifecycle or trusted device boundary. If adopted, update the [guest kit](../guest-kit/), worker, admission, packages, host contract, author examples and comparison host together under the [pre-release policy](../docs/decisions/0006-pre-release-compatibility.md).

For a proposed implementation, start with the batch validator and deterministic replay. Then follow [the checkout instructions](../AGENTS.md) to rebuild application checks and run the relevant [IPC checks](../tests/sandbox/README.md#check-local-applications), including isolation, media, graphical, compatibility, releases and architecture. Add named graphics tests before making support available. Keep a separate real-display run for latency and human feedback. The trial selects no production backend. See the [offline results](../docs/experiments/graphical-applications.md) for what the comparison establishes.
