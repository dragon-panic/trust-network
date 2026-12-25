# Graphics and media for games and interactive applications

**Graphics and multimedia trials · 25 December 2026** · [Desktop design](../docs/design/trust-network-desktop.md#choose-your-own-host) · [Portable applications](../docs/decisions/0058-portable-host-interface.md) · [Sandbox](../docs/decisions/0060-application-sandbox.md)

[Run the optional experiment](../experiments/graphics/) · [Measurements, decisions and limits](../docs/experiments/graphical-applications.md)

The automated trial uses reviewed synthetic packages and a separate Wasm profile. Keep the small command batch for further trials. Leave the installed host, trusted devices and ordinary worker alone. The [repeat measurements](../docs/experiments/graphical-applications.md#repeat-on-the-same-desktop) found no 2D bottleneck to justify acceleration.

## Trial status

**Complete for this round.** Further [physical-display observations](#physical-display-follow-up) are deferred. The optional [game and programme](../experiments/graphics/README.md#try-the-game-and-friday-programme), [asset delivery](../experiments/graphics/delivery/) and [decoder replacement](../experiments/graphics/media/) trials run alongside the [runtime resource work](runtime-resources.md). They leave the installed interface, worker and trusted devices unchanged. Acceleration remains conditional on measured need.

- [x] Run the [restricted worker comparison](runtime-resources.md#1-measure-the-whole-operation) with the same simulation. Use the [shared pool trial](runtime-resources.md#2-allocate-a-shared-pool) to test what happens to the map when another application needs the memory. Keep ordinary component limits in force. See the [worker results](../docs/experiments/graphical-applications.md#the-restricted-worker) and [memory replay](../experiments/graphics/pool.md).

### Physical-display follow-up

- [x] Run [the live map and chart](../experiments/graphics/README.md#use-the-trial) on a physical desktop. Record keyboard and mouse responsiveness, navigation, map resizing and GTK after-paint samples. See the [first participant run](../docs/experiments/graphical-applications.md#live-desktop-trial).

**Deferred.** The first desktop session did not enter Save review. The private GTK checks verified that Cancel and Keep returned focus to Save in both windows. Participant observations of focus and assistive technology announcements remain uncollected. The [review log](../experiments/graphics/physical-display.md#focused-checks) distinguishes both decisions.

The desktop timings end at GTK after-paint. Time from a physical press to the first visible change remains unmeasured. The [camera procedure](../experiments/graphics/physical-display.md#find-the-first-visible-change) and [summary tool](../experiments/graphics/physical-display.md#pair-the-camera-notes-with-the-log) remain available for a future study.

## Scenario

Mira opens a settlement game. She pans across the river, selects a mill and pauses. The mill still turns when she resumes. She changes the language of the menus and the size of the text. The river stays where it was. When she saves, the host can ask where the save should go without passing the next keystroke to the game.

Try one graphical surface inside an ordinary declarative view. The application supplies the artwork, rules and simulation. The surrounding menus, settings, accessible controls and host reviews use the [shared presentation contract](presentation-and-localization.md). A map editor or chart should be able to use the same surface without running a game loop.

Coordinate with the [A2UI compatibility plan](a2ui-compatibility.md#leave-room-for-graphics). Reuse its proposed drawing area description, capability cases and accessible alternative. This trial must establish how to draw and deliver focused input within that area. Keep the drawing session local and independently bounded. Replaying an exported form cannot restore a live graphics session.

**Acceptance test.** Freeze two supporting renderers. Give an independent author the public kit. Install their signed application on both without changing either renderer or adding an application-specific host path. Then add a renderer from the contract and run the same package unchanged. Record the package and executable digests before and after each trial.

## 1. Establish the cost and the limits

The [current worker](../runtime/tn-app/linux/worker/src/component.rs) compiles once, instantiates a component per step, accepts no imports and limits carried state to 16 KiB. Its [pipe](../runtime/tn-app/linux/worker/src/main.rs) caps an encoded frame at 256 KiB. A single 1280 × 720 RGBA image takes about 3.5 MiB before encoding. The existing [SDL presenter](../runtime/tn-app/linux/media/src/present.rs) owns devices and consumes bounded media blocks. It has no game input or drawing interface.

- [x] Build a disposable, offline benchmark with an original tile map, moving figures, a camera, selection and a pause control. Fix the seed and record a sequence of inputs and simulation steps. Also draw a static map that changes only on interaction.
- [x] Compare redrawing a small pixel buffer, uploading only changed regions and submitting one batch of drawing commands against cached images. Test at two viewport sizes and increasing object counts. Measure bytes copied on each boundary, queue depth, CPU, memory, startup, input to the completed software buffer and median and 95th percentile frame times. Separate simulation, transfer and presentation costs. Report hardware, resolution and software rendering.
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

## 5. Share media across games and ordinary views

Mira opens the jazz club’s Friday programme. A poster, a performance video, an audio interview and a seating map sit beside **Reserve seats**. She starts the interview and opens the map. The interview keeps playing. Choosing a seat changes the map. Only the separate reservation action can start a purchase review.

Start with the existing [image operations](../docs/architecture/host-interface.md#optional-images-prices-and-orders), [playback sessions](../docs/architecture/host-interface.md#optional-presentation-and-jobs) and [restricted decoder and presenter](../runtime/tn-app/linux/media/src/). Try the following portable capabilities in the optional experiment. The names describe proposed behaviour.

| Capability | Author controls | Host provides |
| --- | --- | --- |
| Image | Gallery order, captions, alternative text and crop | Bounded decoding, scaling, zoom and rotation |
| Video | Placement, poster, captions and playback requests | Embedded playback, audio synchronisation, seek and trusted controls |
| Audio | Tracks, playlists, looping and a request to continue in the background | Streaming, audio focus, volume, mute and stop |
| Sound effects | Trigger a cached clip at a game event, set its position and gain | Low-latency mixing with limits on simultaneous sounds and duration |
| Drawing area | Scene, animation, hit testing and placement of approved images and video | Clipping, scaling, scheduling and composition below protected controls |

- [x] Build the programme and a settlement game with a mill sound, background music, an inventory photograph and a short film. Use the same media operations in both. Start with reviewed local assets. The [current WebM profile](../docs/experiments/media-streaming.md#webm-cut-format) pairs AV1 video with Opus audio. Try a separate audio-only profile for the interview and music. Measure additional formats and resolutions separately.
- [x] Specify required and optional features, supported formats, accessible alternatives and playback events. Try the same signed guest on Linux and an independent browser host. Check captions, keyboard control, silent play and refusal on a text host before disclosing a private selection. Repeat with a phone interruption and device loss.
- [x] Give the application scoped handles. Keep decoded frames, audio samples, device access and private file paths outside the guest. Exchange descriptions and alternatives through the [typed view](../docs/decisions/0102-a2ui-compatibility.md). Replaying a form must neither fetch media nor resume a session.
- [x] Test [leaving a view and stopping playback](../docs/design/trust-network-desktop.md#what-keeps-running) separately. Keep approved background controls reachable. End dependent playback on instance loss or context change. Under [resource pressure](runtime-resources.md#3-enforce-each-grant-where-the-work-happens), charge helpers and buffers to the application. Measure time to first picture and sound, cue delay, audio underruns, drift, dropped frames and time to stop.

[Linux and Firefox results](../docs/experiments/graphical-applications.md#a-programme-and-a-game-on-two-hosts) cover the same signed guests, [inert projections](../experiments/graphics/fixtures/views/) and [65 media commands](../experiments/graphics/browser/linux.json). The [interactive preview](../experiments/graphics/browser/) lets the participant play the interview while choosing seats. A participant enjoyed the inventory image, audio, video and controls. The [Linux timings](../experiments/graphics/media/results.json) use virtual devices. The film is a projection test and the phone interruption is simulated. The capability table describes a wider design than the [tested subset](../experiments/graphics/kit/README.md#media-turns).

## 6. Distribute a game and its media

### Load resources from the Wasm guest SDK

The [guest kit](../guest-kit/) generates Rust bindings for the [portable WIT interface](../guest-kit/wit-host/host.wit). Today a guest can propose specific file, reading and playback operations. It has no general binary read. The host opens authorized circuits and handles credentials, supplier selection, verification and caching.

- [x] Prototype language-independent resource requests and replies in the optional trial. Build Rust helpers first. Use the existing turn model so the guest can request a resource, return control and handle a later result, refusal or cancellation. Keep ordinary worker limits in force.
- [x] Resolve names such as `maps/valley.json` through the [signed asset manifest](#publish-and-deliver-asset-packs). Also accept a Trust Network resource address supplied at runtime. Check access independently and bind the result to the approved revision, instance, persona and context.
- [x] Distinguish permission to **read data** from permission to **present media**. Return bounded chunks of authorized game data for the guest to interpret. Give drawing and playback helpers opaque handles for textures, sounds and streams. Presentation alone must never expose the underlying bytes.

**First test.** Load the same map from an installed copy and through an authorized network read. Compare the resulting world and selection. Change the map format in the game without changing the host. Verify that a presentation-only image cannot be read back and a cancelled request cannot deliver bytes to a replacement instance.

The [two map encodings](../experiments/graphics/river/) use the same [resource turns](../experiments/graphics/kit/README.md#resource-turns). The [direct and installed reads](../docs/experiments/graphical-applications.md#the-same-map-from-two-sources) matched. The optional host accepts exact qualified addresses for the approved packs.

### Publish and deliver asset packs

- [x] Publish the [signed application release](../docs/decisions/0086-application-releases.md) and a [signed IDS document](../docs/decisions/0044-merkle-subarchives.md) listing passive assets. Bind the release to the exact document revision. Give each pack a format, size, verified content identity and independent retention policy. Keep supplier choice separate from [content identity](../docs/decisions/0043-merkle-editions.md).
- [x] Show the download size and what works offline. Pin the complete verified application and everything promised for offline launch before activation. Play the opening valley before downloading later chapters, music or films. Offer **Download for offline play** for additional packs. Test a missing chapter, a full disk and rollback. Offload one application and verify that another can still use its own pin on the same pack.
- [x] Serve the same assets from a local cache, another authorized device and competing suppliers. Verify blocks before use. Interrupt a download, change suppliers and resume without changing the game or accepting substituted bytes. Keep access, [supplier disclosure and spending](../docs/decisions/0062-screening-approval.md) independent. A cache hit grants no access. A scene change authorizes no purchase.

**Acceptance test.** An independent author publishes the game with the public kit. Jo installs it by exact link. Lee finds it through a curator. Both play offline, choose different suppliers for the same next chapter and reopen their saves after an interrupted download. Compare release and asset digests, bytes needed before play, delivery charges and recovered state.

The [delivery report](../experiments/graphics/results/distribution.json) compares both routes through the signed IDS and Archive services in a disposable process. The [trial release](../experiments/graphics/delivery/README.md#what-the-trial-checks) binds the exact catalog and graphics package. The hosts use zero-price orders. The Linux playback check reopens the game and media from Jo’s encrypted pins after delivery exits. The [disk test](../experiments/graphics/delivery/full.sh) fills a private filesystem. Rollback restores the prior offline pack selection within the same release.

The [runtime allocation replay](../docs/experiments/graphical-applications.md#give-the-editor-the-map-texture) brings the two trials together. The editor reused the entire map texture during playback. The live game recovered the picture and the offline installation kept every pin.

## 7. Replace a runtime extension

Try independently distributed codecs, audio engines and presenters behind the portable capabilities. The installation selects the implementation. A game can require a format. It cannot select an executable or install native code.

- [x] Distribute a second decoder through the network. Require independent verification and installation approval. Keep [decoding isolated from application code and device access](../docs/decisions/0060-application-sandbox.md). Treat a replacement presenter as a change to the trusted installation. Keep supplier credentials and signing authority outside these helpers.
- [x] Run the same game and programme before and after changing the decoder. Compare playback, controls and refusals. Crash it, withdraw it and roll back. Confirm that the host can still cancel, an unsupported format gets a clear explanation and no new file, network or spending authority appears.

The [installation trial](../experiments/graphics/media/) verified the replacement against an independent local build. Both guests matched through dav1d, rav1d-safe and rollback. Both guests recovered after decoder loss and rejected a stale event. Each decoder needs its own locally pinned presenter. [Results and limits](../docs/experiments/graphical-applications.md#a-programme-and-a-game-on-two-hosts) distinguish software timing from physical response.

## 8. Evaluate accelerated graphics separately

Only pursue this stage for a measured 2D bottleneck or a concrete 3D application. Compare a shared Rust [wgpu](https://wgpu.rs/) presenter with a browser WebGL or WebGPU backend on the same scene. Start with meshes, textures, cameras, instances and fixed materials. Measure startup, upload bandwidth, frame pacing, GPU memory and device recovery. Keep custom shaders, compute, readback and direct buffer sharing out of the first trial. Each needs a separate analysis of isolation, resource accounting and failure recovery.

## Handoff

Keep prototypes optional under [the experiment policy](../docs/decisions/0071-ordinary-checks.md). Publish the seed, input trace, measurements, unsupported operations and failure cases. Record a [decision](../CONTRIBUTING.md#record-architecture-decisions) before changing the signed interface, worker lifecycle or trusted device boundary. If adopted, update the [guest kit](../guest-kit/), worker, admission, packages, host contract, author examples and comparison host together under the [pre-release policy](../docs/decisions/0006-pre-release-compatibility.md).

Keep the batch validator and deterministic replay as the baseline. Add named graphics, media and distribution tests before making support available. Follow [the checkout instructions](../AGENTS.md) to rebuild application checks and run the relevant [IPC checks](../tests/sandbox/README.md#check-local-applications), including isolation, media, graphical, activity, files, compatibility, releases, distribution and architecture. Report any future [physical-display observations](#physical-display-follow-up) separately from automated results. The trial selects no production backend. See the [graphics results](../docs/experiments/graphical-applications.md) for what the comparison establishes.
