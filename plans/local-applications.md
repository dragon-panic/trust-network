# Local Trust Network applications

**Completed local trial · 13 December 2026** · [Research](../docs/research/README.md) · [Application exercises](../docs/research/applications.md)

## Resume here

**Steps 1–5 are complete.** This plan is retired as an active task list and retained for reproducibility and a clean-context handoff. [Later experiments](#later-experiments) are demand-driven. The [verification commands](#verification-and-handoff) cover the native workspace and both standalone trials.

**Start with the [cached screening](../docs/applications/tn-app.md#play-cached-kerux-films-offline).** The [desktop build](../experiments/local-applications/build-player.sh) is separate from the [default simulation](../docs/applications/tn-app.md#take-a-seat). Use a fresh private directory for the lab. To reproduce the full demo without a window, run the [combined offline checks](../experiments/local-applications/README.md#check-the-offline-screening). See [step 5](#5-run-the-kerux-application-through-the-generic-host) for evidence and [ADR 0030](../docs/decisions/0030-local-application-authority.md) for the roles.

The next useful evaluation is a human screening with real speakers and a display on the slowest intended Linux machine. Look for sound or picture discontinuities at cuts, device latency and control responsiveness. Measure sustained playback and power there before changing the profile. Keep the two-component allowlist and trusted test media restriction. Require a separate security review before expanding either. The IPC launcher exercises virtual devices and checks isolation, and cannot certify a production sandbox.

Reproduce the [component trial](../docs/applications/tn-app.md#run-the-trusted-wasm-fixture) and [restricted worker checks](../experiments/local-applications/README.md#test-a-restricted-worker). The [component workspace](../experiments/local-applications/Cargo.toml), [media workspace](../experiments/local-applications/media/Cargo.toml) and main workspace have separate lockfiles. Use the installed offline launcher for socket tests. Native Rust is enough to use the included fixtures. On this checkout the official floor toolchain with the Wasm target was staged under the ignored `target/tn-rust-1.89/toolchain/bin`. If still present, prepend its absolute path to PATH for reproducibility tests outside the launcher. The [build instructions](../experiments/local-applications/README.md#rebuild-the-guest) also work on a fresh machine.

Use the existing checkout. Run `git status --short` and preserve work in progress, including untracked files. Read [AGENTS.md](../AGENTS.md), the [documentation map](../docs/README.md), and ADRs [0001](../docs/decisions/0001-workspace.md), [0006](../docs/decisions/0006-pre-release-compatibility.md), [0008](../docs/decisions/0008-participant-client.md), [0012](../docs/decisions/0012-action-execution.md) and [0029](../docs/decisions/0029-kerux-webm.md). This plan contains the implementation sequence. The research is optional background.

| Status at handoff | Where to look |
| --- | --- |
| Implemented in Kerux | [Local preparation](../experiments/kerux/kerux_webm.py), [WebM framing](../applications/kerux/src/media/webm.rs), [archive playback](../applications/kerux/src/media/mod.rs), [indexed playback](../applications/kerux/src/media/indexed.rs) and [output recovery](../applications/kerux/src/media/progress.rs). Both signed editions use AV1 Main 8-bit 4:2:0 and Opus. |
| Verified before the runner work | The offline workspace run passed 208 scenarios and 867 steps. The focused [indexed](../features/applications/indexed_media.feature), [archive](../features/applications/media.feature), [paid](../features/applications/paid_media.feature) and [operator](../features/applications/kerux_operators.feature) runs passed 30 scenarios. These are reference results for the existing system. |
| Implemented in [tn-app](../applications/tn-app/) | **Simulation** with two trusted lists, a private Rust event model, one-shot approval and an in-memory clock. [Step 1 results](#1-prove-the-interaction-with-no-guest-code) cover both terminal interfaces. |
| [Wasm trial](../docs/experiments/local-applications.md) | A reproducible WIT component runs in a separate Wasmtime worker. Compare Wasmi with a separate core adapter. The signed developer fixture requires the restricted worker. The exact component allowlist stays in force independently of its test signature. |
| [Local media trial](../docs/experiments/local-applications.md#local-media-trial) | Verified the restricted decoder, the signed list guest and SDL virtual outputs. The desktop build refuses missing devices. Physical output has not been checked. |
| [Offline screening](../docs/experiments/local-applications.md#offline-screening) | The signed [Kerux guest](../experiments/local-applications/screening/src/lib.rs) and the signed list both run on local files and the [authorized cached source](../applications/kerux/examples/tn-source.rs). No SDK, CLI or base protocol change is needed. |

## Goal and scope

Make [Kerux](#kerux-as-the-first-user-facing-app) the first user-facing app. Jo opens a signed bundle, chooses a film from a short list and plays it locally. Opening or browsing the list spends nothing. A cached film can play with the network offline. Reuse the [Kerux delivery format](../docs/applications/kerux-streaming.md#webm-cut-format) to test one demanding application end to end.

**Build only the generic controls the first screening needs.** A terminal list, text, selection, activation, an error message and an optional video surface are enough. The runner owns playback controls. Keep all Kerux commands, catalog schemas, wallets and provider-selection rules outside the host, sandbox and renderer. Preserve the existing CLI, signed formats and base protocols. Treat a film as a selected item that a separately authorized source can supply. Test the same player against a local file before connecting a remote provider.

## First screen

Target view after integration. Reserve the first and last lines for the host. In step 1 show a local test fixture and simulated state in those lines. Never claim a verified publisher or working decoder in that demo. The later presenter owns a separate native window.

```text
 TN    Kerux    Publisher: Mira       Offline       Exit: F10
 ────────────────────────────────────────────────────────────
 Library

 > Night screening                         00:40
   The ferry                               04:00

 [ Play selected ]
 ────────────────────────────────────────────────────────────
 Playing     00:12 / 00:40     Space: pause    Esc: stop
```

The app supplies the list and identifies the selected row. The host renders the publisher, access state and playback status from verified evidence and its own session. A media row contains an opaque item reference. The source behind that reference could be a file, an authorized cached edition or a separately approved remote provider. No path or provider credential crosses into Wasm. If the device lacks a supported presentation path, report that in the same view before contacting a provider.

### Keep the first vocabulary small

| Guest declaration | Host behavior |
| --- | --- |
| Heading, text or labeled value | Present literal text with wrapping and an accessible reading order |
| Video with an item reference and a label | Offer playback on a host-owned surface only after user activation |
| Choice with stable ID and labeled options | Return a selected option ID. Keep focus and scrolling local |
| Button with stable ID | Deliver an activation for the current view only |
| Flat list of rows | Preserve source order and focus by ID. Keep the selected row visible in a narrow terminal |
| Status or error message | Announce the outcome and preserve selection. Permission and playback status stay in host-owned space |

Use a flat ordered list for the first app. Defer form editing, nested groups and posters. Keep coordinates, stylesheets, expression evaluation, raw terminal sequences, executable callbacks, embedded URLs and remote assets out of this vocabulary. An idle catalog should cost no guest CPU while the user is thinking. Resize, cursor movement and focus changes belong to the renderer.

The prototype uses [standard Rust I/O](../applications/tn-app/src/main.rs) for line mode and the existing `rustix` dependency with `termios` for the [keyboard interface](../applications/tn-app/src/terminal.rs). The [workspace](../Cargo.toml) pins Rust 1.89 as its minimum. Keep terminal escapes under host control and continue testing transcripts, layouts and [pseudo-terminal behavior](../applications/tn-app/tests/terminal.py).

## Proposed boundary

```text
 tn actions / tn browse         local bundle or signed IDS item
             │                                │
             └──────────► trusted local runner ◄┘
                           │          │
             host-owned UI │          └── approved SDK operations only
             private state │              through trusted adapters
                           │ bounded request and response
                     isolated worker
                           │
                     Wasm component
                     no host imports
```

Use the separate [tn-app package](../applications/tn-app/). Keep the UI, host policy and eventual worker launcher there. The [trial worker](../experiments/local-applications/worker/) runs in a separate process. Keep file descriptors strictly limited. Compile and execute untrusted input only inside that boundary. A separate process by itself is insufficient isolation.

Keep the [participant client](../docs/decisions/0008-participant-client.md) and [public SDK](../src/lib.rs) free of UI and Wasm dependencies. Preserve the [workspace rules](../docs/decisions/0001-workspace.md) and [dependency checks](../tests/architecture/check.py). The existing [file inspection runner](../services/runner/README.md) has no role in launching local apps. The existing [interactive browser](../applications/tn/src/browser.rs) can eventually offer an explicit handoff to a locally configured runner. Never derive an executable path or shell command from a record. The runner must also work directly on a file without starting `tn`, an agent or a network.

Treat these choices as proposals. Prototype the local interface within the application. Before establishing a durable host contract, adding SDK surface or changing the signed protocol, record the decision under [ADRs](../docs/decisions/). Respect the current [compatibility policy](../docs/decisions/0006-pre-release-compatibility.md). A release intended for independent developers will need a support window and conformance fixtures.

### One call per committed action

The native fixture uses ordinary Rust values and a scripted model. The component trial uses a synchronous [WIT world](../experiments/local-applications/wit/list.wit) and passes the last validated view as state. Keep the contract private to the prototype while testing it.

```text
step(state, event) -> proposed state + ordered controls + optional request
                    | recoverable error

event   = open(items) | select(row) | activate(control) | playback(session, state)
request = present(item)
```

1. The host provides approved display metadata and opaque item references scoped to this app instance and item revision. Paths, streams and credentials stay with the source. The model can remember the selected row. Only the host can bind that row to a live item.
2. The host maps input to controls in the current view. Bind each activation to the current instance, view generation and selected item. Redraw and focus changes grant nothing. Reject unknown IDs, duplicate controls, stale events and a guest request for an item other than the one activated.
3. Validate the entire response before replacing the last good view. A valid `present` request is a proposal. Only a fresh user activation may authorize one start. Consume the activation once, even on denial. Never accept a request from open, selection, playback feedback or restored state as consent.
4. The host owns pause, resume, stop and exit. A playback session outlives a guest call. Drop late callbacks after stop or replacement. On a trap, invalid reply or timeout, retain the last good view and offer restart or exit. Closing the app cancels its sessions and expires references.

In-memory state suffices for the first screening. When adding persistence, isolate data by publisher, stable app name, local user or persona, installation and document. Store the release digest and state version. Stage migrations on copies. Never persist live handles or approval. Reopening a saved selection requires fresh resolution. Keep development and signed installations separate and avoid telemetry or logging private content.

## Kerux as the first user-facing app

Jo chooses a film in a terminal catalog and presses Play. The runner opens a video window. Jo can pause from the terminal, close the window and return to the same row. A graphical runner could put the video inside the view. Check for a usable display and a working decoder sandbox before fetching the film. If either is missing, keep the catalog usable and explain why playback is unavailable. Never silently launch the system viewer.

Borrow the small part of the [HTML media element](https://html.spec.whatwg.org/multipage/media.html#media-elements) that makes the same app work across players. Start with `video(item, label)`. Consider `image(item, description, fit)` when a second presentation path is warranted. A host can also offer a one-shot **View** action for a selected item. An app that only wants to show a photo needs no continuing access to the viewer.

```text
isolated Wasm app  ── selected item + requested action ──► trusted runner
                                                               │
                                                  user approves playback
                                                               ↓
                                               authorized byte source
                                                               │
                                              verified, decrypted segments
                                                               ↓
                                               isolated decoder per film
                                                               │
                                              bounded raw frames and audio
                                                               ↓
                                         host presenter ──► window and speakers
```

- **Item.** The host issues an opaque reference for one revision in one session. It can authorize display without giving the guest pixels, video bytes, keys, a path or an arbitrary URL. A photo editor can separately ask to read pixels. Repainting the view never starts a paid transfer.
- **Session.** Let the host supply ordinary controls. For custom controls, accept play, pause, stop and optional seek requests against that session only. Deliver playing, paused, buffering, ended, closed and error events, plus bounded position updates, optional duration and whether seeking is available. Keep playback alive between guest calls. Drop stale events and cancel delivery on close or loss of authority.
- **Source.** A trusted adapter for the [signed Kerux edition](../docs/applications/kerux-indexed.md) handles the share, provider, cache and verification. Enforce an approved cumulative delivery ceiling even for decoder probes, read-ahead and seeks. Use player time for watch history. [Output checkpoints](../applications/kerux/src/media/progress.rs) measure bytes written ahead of the viewer.
- **Presenter.** The runner owns the window, controls, audio output and clock. The decoder can supply arbitrary pictures and sound. Clip video to its assigned area. Reserve a visible host strip for exit and playback state. Pause and cover the video during trusted approvals. No picture, subtitle, player event or simulated button can authorize a purchase.

### Contain the media parser

Assume the publisher signed a malicious film and the decoder has failed completely. The signature still identifies the publisher. The Wasm sandbox still confines the app. Neither protects a native decoder running with the viewer's account privileges. Follow the separation in [Firefox's remote decoding guidance](https://firefox-source-docs.mozilla.org/media/review/ipc.html) and apply the same rule to posters and thumbnails. [GNOME Glycin](https://gnome.pages.gitlab.gnome.org/glycin/) is a candidate for isolated image loading.

1. **Before playback**, show text or a placeholder. No automatic media fetch, probing, thumbnail generation or autoplay. The app can propose an item. Only a host action can start a session. The host chooses a fixed decoder profile. Never accept player commands, paths, URLs, plugins or pipeline descriptions from a guest or catalog.
2. **Inside a fresh restricted process**, parse the container, select tracks and decode. Give it a minimal read-only runtime, the approved stream and bounded output pipes. Deny access to user files, network, desktop and audio sockets, GPU devices, clipboard, agent, keys and live service connections. Close unrelated descriptors. For the first trial use software decoding, one approved video/audio profile and no playlists, external tracks, subtitles, fonts or attachments. Enforce OS limits on memory, CPU and processes. Keep decoder packages patched.
3. **Across the return channel**, initially copy fixed-size video frames and PCM audio through separate pipes. The presenter sets dimensions, pixel format, sample rate and channel count. Reject truncated frames and invalid timing. Bound arithmetic, queues and output rate. Apply backpressure when paused. Keep native handles, mutable shared memory, arbitrary metadata and decoder logs out of the presenter. [GStreamer appsink](https://gstreamer.freedesktop.org/documentation/app/appsink.html) is one way to collect samples inside the worker. Bound its internal queue too.
4. **On close, crash, stall or withdrawal**, stop new requests, close pipes, discard queued media and terminate the worker. Keep an independent host stop control responsive. Account for already dispatched [Kerux orders](../docs/applications/kerux-hardening.md). Decoder output cannot authorize a retry, change a provider or raise a limit.

The trusted side still parses the bounded edition and verifies segments. The OS, isolation policy, output validation, desktop stack and presenter remain in the security boundary. Measure copy cost, synchronization and battery use before relaxing the software-only trial. Hardware decoding and direct GPU buffer sharing need a separate review.

### Match media capabilities locally

Kerux publishes [AV1 Main 8-bit 4:2:0 and Opus in WebM](../docs/applications/kerux-streaming.md#webm-cut-format). The [signed edition](../docs/applications/kerux-indexed.md) describes complete cuts. The Kerux adapter supplies one continuous stream per playback selection. A publisher can prepare the film locally or hire a specialist with access to the source. CAS providers handle encrypted bytes.

Offer a single generic WebM profile in the first runner. A source reports the profile and whether it can restart at a requested timestamp. The runner can decline unsupported media before delivery. A signed profile never substitutes for checking the actual stream inside the decoder sandbox. Test with two independent apps, one local file and one authorized Kerux stream. All four combinations must work without editing the runner. The worker and presenter must build without depending on Kerux.

Test [rav1d-safe](https://github.com/imazen/rav1d-safe) for the AV1 video step. The worker still needs a WebM demuxer and an Opus decoder. Compare decoded frames and sound against a reference. Start from an arbitrary segment, then check continuous playback across boundaries for dropped frames, audible gaps, repeated samples and clock drift. Measure encoding time, bytes delivered and sustained playback on the slowest target device at a useful resolution. Consider a second encoding only if those measurements warrant the extra storage and maintenance. Keep the runner's `video(item, label)` declaration and the base protocols unchanged.

### First playback trial

In step 4, generate trusted fixtures from the repository root. The second script uses a larger film to exercise indexed reads.

```sh
work=$(mktemp -d)
sh experiments/kerux/kerux-fixture.sh "$work/short"
sh experiments/kerux/kerux-indexed-film.sh "$work/long"
ffprobe -v error -count_frames -show_entries stream=codec_name,nb_read_frames "$work/short/film.webm"
```

Expect 100 video frames in the four-second film and 1,000 in the forty-second film. Check the [reference assertions](../tests/acceptance/media.rs) for audio counts. The [indexed walkthrough](../docs/applications/kerux-indexed.md#publish-seek-and-resume) generates its own fixture and demonstrates cache replay. Stored cuts include the same initialization. A fresh seek emits it once. A resumed output appends clusters only. Never concatenate standalone files as a continuous movie.

Compare the [indexed writer](../applications/kerux/src/media/indexed.rs) against the continuous reference film and use FFmpeg to check trusted fixtures. Start with 320 × 180 YUV420p at 25 frames per second and mono 48 kHz signed 16-bit PCM output. The fixed-rate fixture simplifies timing. General playback needs validated presentation timestamps. Use [mpv on standard input](https://mpv.io/manual/stable/) only as a reference with trusted test data. Its [IPC interface](https://mpv.io/manual/stable/#json-ipc) is unsuitable as a guest authority boundary.

A pipe supports sequential delivery. For a jump outside the buffer, have the source restart at an indexed segment and report the actual position. Discard old output. Keep delivery decisions in the source. Test pause, early window close, cache replay, audio synchronization and a second app trying to use an expired handle.

**Before accepting third-party media**, verify the effective OS policy independently of the test launcher. Run a benign stand-in worker under the same restrictions with dummy private resources. Verify it can use only its intended channels and runtime. Simulate an incomplete frame, excess output, a hang and a crash. Require bounded memory, responsive exit, no new dispatch after cancellation and a working subsequent session. With isolation unavailable, verify zero media reads, zero charges and no fallback. Apply this test to images before enabling posters.

**Decision.** Keep this a local runner convention while testing. The same bundle should work with a second backend without naming a player or interpreting native commands. If the source needs a new provider operation, describe it in the service profile independently of the choice of renderer.

## Safety criteria before running third-party bundles

Trust the installed runner, its policy and rendering code, the patched runtime and the local OS. Treat the package, its metadata, worker replies and displayed strings as untrusted. A publisher signature authenticates a release. It does not certify the quality of the code. A compromised host or user account is outside this trial's guarantees. The app sees every value handed to it. Minimize those inputs.

| Boundary | Required behavior | Evidence before release |
| --- | --- | --- |
| Loader | Verify exact bytes, size, publisher evidence, interface and declared features. One component first. Reject native executables, guest-supplied precompiled runtime images, unresolved imports and unsupported versions | Wrong digest, unexpected import and incompatible world all fail before document delivery. Inspected bytes are the bytes executed |
| Worker | Start under a reviewed Linux isolation policy before parsing or compiling guest code. Use private bounded pipes, a minimal runtime filesystem and no home, terminal, agent socket, network, inherited credentials or process-launch capability for guest work | Inspect the effective isolation in a dedicated fixture. Refuse third-party execution when the required policy cannot be established. Distinguish restrictions applied by the runner from restrictions inherited from the test environment |
| Media | Keep native parsing in a separate restricted process. Allow presentation through bounded outputs only | Pass the [playback trial](#first-playback-trial) before offering video or image display to third-party apps |
| Runtime | Use a fresh store per instance with an empty import set. Supply no default WASI environment. Limit compilation, memory, tables, instructions, wall time and total process resources | Oversize, slow and memory-heavy synthetic fixtures terminate within limits. Stopping one worker leaves the host and another instance usable |
| Boundary data | Bound frame length before allocation, including nested values, guest result conversion and error strings. Validate both directions. Limit queued events, draft size and disk use | Duplicate IDs, huge lists, malformed input and unexpected messages leave the previous state intact |
| Terminal | Render literal text only. Escape control characters and visibly disambiguate directional formatting in identity and approval fields. Reserve host actions and keep app text out of the confirmation surface. Restore terminal state on all handled exits | Golden layouts, narrow windows, unusual text, cancellation, worker loss and host error cases. Check keyboard-only and line-mode use |
| Authority | No raw SDK client, unrestricted signature request, open circuit or generic network bridge in guest code. Cancel outstanding handles when the instance or persona changes | The local film runs offline with the agent locked. Later denial and cancellation tests show no provider effect or release of unrelated items |

Use [Wasmtime's security model](https://docs.wasmtime.dev/security.html), [resource limits](https://docs.wasmtime.dev/api/wasmtime/runtime/limits/trait.ResourceLimiter.html) and [fuel and epoch controls](https://docs.wasmtime.dev/api/wasmtime/struct.Config.html) as layers. A host watchdog must also cover compilation and blocked work. Limit text and frame costs outside Wasm. Review OS containment independently. The [offline IPC launcher](../tests/sandbox/README.md) is test infrastructure and grants access to project files. It cannot establish the safety of the production worker.


## Work in order

### 1. Prove the interaction with no guest code

- [x] Create a separate Rust package and binary at `applications/tn-app/` with a README. The [workspace glob](../Cargo.toml) includes it automatically. Keep the host independent of other application crates. Update the workspace lockfile offline for the new member. Avoid changing unrelated dependencies.
- [x] Implement the [event model](#one-call-per-committed-action) with two synthetic rows, a scripted app and an in-memory presenter that records requests. Use a second unrelated list to prove the renderer has no special case for films or publishers. Use simulated time for playback state. No file reads for media, real decoders, subprocess players, Wasm, wallets, agent or network.
- [x] Drive the same model through a plain line interface and a keyboard TUI. Support selection, Play, pause, resume, stop and exit. Expose denial and unavailable presentation as testable outcomes. Document how to run both modes, including a noninteractive transcript.
- [x] Test the following traces against both views. Include narrow and wide layouts, hostile control characters in labels, focus after resize, invalid input, EOF and terminal restoration. Keep guest text out of host status and approval areas.
- [x] Add a feature at `features/applications/local_applications.feature` with steps under `tests/acceptance/`. Register the module and include the binary in the explicit build list in [the test harness](../tests/acceptance/main.rs). Add a guide under `docs/applications/` and link it from [the map](../docs/README.md). Run the [checks](#verification-and-handoff).

| Trace | Expected outcome |
| --- | --- |
| Open, select the second row, redraw, resize | The same row remains selected. Zero presentation starts |
| Activate Play, pause, resume, stop, return to list | One start for the selected item, no restart on resume, same row focused after stop |
| Deny or simulate a missing presenter, then retry | Zero starts until a new approved activation. The list remains usable |
| Replay activation, change the source revision, substitute an item, or deliver an event after stop | No additional starts, no revived session and no transfer of authority |
| Switch fixture or exit during playback | Cancel the session, invalidate handles and restore the terminal |

**Verified 13 December 2026 on Linux.** Run these commands from the repository root. The [guide](../docs/applications/tn-app.md) includes the empty-directory walkthrough and denial transcript.

```sh
cargo build --locked --offline -p tn-app
app="$PWD/target/debug/tn-app"
work=$(mktemp -d)
(cd "$work" && "$app" --tui)
printf '%s\n' 'select 2' redraw play yes 'tick 12' pause 'tick 5' resume stop quit |
  (cd "$work" && "$app" --line)
```

- The keyboard and line interfaces both ran in an empty directory and left it empty. The ferry stayed selected after stop. The line transcript paused at 00:12, ignored the next five seconds and finished with one start. Denial, unavailability and revision replacement consumed the pending request. Switching lists cancelled playback.
- All [verification commands](#verification-and-handoff) for the runner passed. The package passed eight unit tests and a [pseudo-terminal test](../applications/tn-app/tests/terminal.py), including resizing, cancellation, terminal restoration and loss of output. The focused feature passed 3 scenarios and 6 steps. Architecture verified 49 local packages and the independent SDK consumer. The full offline workspace passed 211 scenarios and 873 steps. `cargo clippy -p tn-app --all-targets --locked --offline -- -D warnings` also passed.
- The renderer uses printable ASCII and visible escapes. The keyboard view requires 26 × 9 cells. The script and presenter run in the same process with trusted data. These results cover interaction and host state transitions only. The native baseline has no Wasm engine, decoder, publisher verification or live source.

### 2. Build one component and measure the price of the runtime

- [x] Create a standalone guest example with its own build instructions, pinned WIT and generated bindings. Use a guest build outside the native workspace member globs. Supply a reproducible fixture and expected digest so the ordinary offline tests do not need a Wasm target installed.
- [x] Try [Rust guest bindings](https://component-model.bytecodealliance.org/language-support/building-a-simple-component/rust.html) and [Wasmtime host bindings](https://docs.wasmtime.dev/api/wasmtime/component/macro.bindgen.html). Inspect the compiled imports. Strip incidental runtime dependencies in the guest build or select a compatible build target. Do not enable ambient WASI to make a fixture pass.
- [x] Build a worker for trusted fixtures first. Replay the same event trace in independent sessions using the same artifact. Restart between events to expose hidden state. Serialize test vectors independently of terminal layouts.
- [x] Check candidate versions against [Rust 1.89 and offline builds](../README.md#build-and-test-on-linux) and the [Wasmtime support window](https://docs.wasmtime.dev/stability-release.html). Start with the [minimal embedding guidance](https://docs.wasmtime.dev/examples-minimal.html). Keep optional dependencies out of normal client builds. Verify the workspace and standalone SDK consumer before merging a dependency change.

Measure identical release builds on one recorded Linux machine. Report installed bytes including required shared libraries, incremental dependencies, clean build time, peak resident memory of host and worker, cold launch to first usable frame, warm selection latency and idle CPU. Compare line-only, TUI with fixture and TUI with Wasm. Use 20 cold processes and 100 selections per configuration. Record cache conditions and report median and slow cases. Do not call a fresh process a cold filesystem cache.

**Initial pilot targets.** No additional runtime dependency for `tn` or SDK users. Aim for under 500 ms median launch, under 50 ms at the 95th percentile for a selection and under 64 MiB combined peak resident memory for the idle two-row catalog, excluding the decoder and video window. These are design targets to revisit with measurements. If the engine dominates, compare a [Wasmi](https://github.com/wasmi-labs/wasmi) core-Wasm interpreter with an explicit bounded adapter and the same workload. Account for the cost of maintaining another ABI. If a supported runtime cannot meet the workspace compiler floor, isolate the experiment in a separate build until a compatibility decision is made.

**Trial results on 13 December 2026.** Follow the [guide](../docs/applications/tn-app.md#run-the-trusted-wasm-fixture) and [guest build](../experiments/local-applications/README.md). The standalone workspace pins generated bindings, both engines and [two guest artifacts](../experiments/local-applications/fixtures/list.sha256). Both artifacts matched byte for byte after rebuilding with Rust 1.89.0 in a different source directory and Cargo home. The 28,212-byte component has no host or core module imports. The 12-event trace matched twice in independent workers and once with a fresh process per event. Native line transcripts and keyboard traces passed against both engines.

See the [comparison](../docs/experiments/local-applications.md) and [recorded results](../experiments/local-applications/results.json). Both engines met the pilot targets. Median launch was 27.9 ms with Wasmtime and 3.2 ms with Wasmi. The interpreter saves about 14 MB per installation but requires a separate core adapter and JSON support in each guest. Continue the isolation trial with typed Wasmtime bindings while keeping the interpreter comparison reproducible. No production engine or public ABI has been selected.

**Verification.** The native, line-only and component-enabled host tests passed. On Rust 1.89.0 both trial workers built offline with the standalone lockfile. The focused offline launcher run passed 3 scenarios and 6 steps. The architecture run verified 49 local packages and the independent SDK consumer. The full workspace passed all 33 features, 211 scenarios and 873 steps. Formatting, Clippy for the trial packages, and `git diff --check` passed. The main workspace snapshot covers the native workspace changes. The standalone restricted-worker experiment has its own tests below.

### 3. Isolate the worker and recover from failure

**Developer trial on 13 December 2026.** Follow the [signed walkthrough](../docs/applications/tn-app.md#open-a-signed-developer-fixture), [experiment](../experiments/local-applications/README.md#check-the-signed-fixture) and [review of limits and measurements](../docs/experiments/local-applications.md#signed-release-and-failure-recovery). The [authority decision](../docs/decisions/0030-local-application-authority.md) leaves the engine, package, WIT and pipe format private. The public test seed cannot authenticate a real publisher. Only the approved fixture bytes can reach compilation. The independent production review is outstanding. Third-party execution stays disabled.

- The [offline probe](../experiments/local-applications/isolation.py) passed, including the actual worker session and additional filter, the signed loader, both renderers and process restart. The 12-event replay and terminal checks also passed with both ordinary engines. The [runtime tests](../experiments/local-applications/worker/src/component.rs) verified lifting, imports, incompatible worlds, native image refusal, memory and instruction limits. The 127-row activation used 73,845 of 200,000 fuel units.
- The [failure tests](../applications/tn-app/tests/failure.py) exercised startup, blocked writes, slow and invalid replies, pending approval, playback failure, reaping, restart and concurrent instances. The host passed nine unit tests and two terminal integration tests with all features enabled. The targeted offline launcher passed 3 scenarios and 6 steps. Architecture verified 49 local packages and an independent SDK consumer. The step 3 workspace snapshot passed 33 features, 211 scenarios and 873 steps.
- A clean Rust 1.89.0 signed pair with the fixture and libraries occupied 20,831,172 bytes. Median startup was 30.71 ms, selection p95 was 0.067 ms and combined peak memory was 17 MiB. No production engine or media architecture is selected.

- [x] Implement the loader, worker, runtime, boundary data, terminal and authority rows of the safety table with the simulated presenter. Keep the worker and runner communication independent of TN circuits. Reject a failed isolation setup before loading third-party code. Pin engine dependencies and assign responsibility for patching them.
- [x] Begin with trial ceilings of 1 MiB for app state, 64 KiB for view text and 128 controls. Bound the total encoded reply separately. Cap guest linear memory at 16 MiB for the sample. Calibrate instruction limits against the measured guest and set independent deadlines for compilation and calls. Document limits and refusal behavior. These are host budgets, unrelated to IDS storage limits.
- [x] Exercise interruption before and after view validation. Verify that a restart drops stale sessions and cannot replay an activation. Keep error reporting local, bounded and free of user content.
- [x] Review the effective OS, runtime and UI boundaries before enabling untrusted packages. If the review or required isolation fails, keep the prototype restricted to developer fixtures.
- [x] Test a signed local release against an independently pinned publisher credential. Show an unknown publisher as unverified and leave the release unopened. Keep the signed fixture independent of the network publishing workflow in [the sharing experiment](#publish-and-share-without-a-developer-operated-application-server).

### 4. Isolate media decoding and present a local stream

**Local trial on 13 December 2026.** The [desktop walkthrough](../docs/applications/tn-app.md#play-a-trusted-local-film) and [offline checks](../experiments/local-applications/media/README.md) use separate component, decoder and presentation processes. The third [Cargo workspace](../experiments/local-applications/media/Cargo.toml) builds the media binaries. The main workspace and the component worker link no codecs or SDL. The local source supports one to nine operator-selected files. It checks file identity before reading and can seek by discarding a prefix.

- [Reference checks](../docs/experiments/local-applications.md#local-media-trial) passed for installed dav1d and an optional rav1d-safe comparison with libopus. All 100 short frames, 1,000 long frames, 750 cold-seek frames, corresponding audio and 40 ms timestamps matched. A cold start supplies 20 ms of silence for a preceding packet outside the selected range.
- [Virtual device tests](../experiments/local-applications/media/presentation.py) checked the real decoder without a guest, desktop refusal on dummy devices, policy refusal before file reads, pause, resume, end, window close, truncated, excessive and mistimed output, a hang, crash and recovery. The signed [host checks](../experiments/local-applications/media/host.py) then exercised both terminal interfaces, denial, file replacement, stopping and seeking, worker loss and recovery.
- The combined isolation and media tests passed inside the offline launcher, including both policy probes. Only the **headless test build** accepts the virtual devices. The desktop build compiled. Actual speakers, display quality and lower-end hardware have not been checked here. Continue to require trusted developer material and a working policy. No general decoder, arbitrary third-party app or remote playback path is enabled.

- [x] Implement the [media boundary](#contain-the-media-parser) separately from the guest. Run the [playback trial](#first-playback-trial) with a host-selected file and no guest. Verify both containment and display availability before enabling real presentation.
- [x] Connect the same `present(item)` request to the host presenter backed by the isolated decoder. Play, pause, stop and close a local film. Test position reporting, audio sync, truncated output, cancellation, worker loss and denial when isolation is unavailable. Offer seeking only when the source supports it.
- [x] Record supported formats, isolation evidence, resource measurements and unsupported devices. Keep untrusted content disabled until the corresponding safety checks pass.

### 5. Run the Kerux application through the generic host

- [x] Move the two-row sample's application behavior into a signed Kerux guest. Keep the item picker, media controls and authorization decisions host-owned. The host sees labels, references and capabilities. Kerux owns its catalog and edition semantics.
- [x] Supply a trusted source outside the renderer and guest that verifies the selected edition, handles access and emits a continuous stream. The [dependency check](../tests/architecture/check.py) forbids one application crate from importing another. Try a separately configured source process with a private bounded channel. Never pass CLI arguments, a wallet or arbitrary command execution to the guest.
- [x] Repeat the local-file trace with a fully cached authorized edition, its required decryption material and no reachable provider. Confirm no new dispatch or spend. Exercise a cold segment seek on the indexed source and reject events belonging to the previous playback session.
- [x] Run the same guest against both sources and a different guest against the same presenter. Before claiming portability, run the [independent host trial](../docs/research/experiments.md#one-component-two-runners).

**Verified 13 December 2026.** The [desktop guide](../docs/applications/tn-app.md#play-cached-kerux-films-offline) uses a separate [trusted source](../applications/kerux/examples/tn-source.rs) with no dispatch path. A single [build script](../experiments/local-applications/build-player.sh) assembles the desktop executables. The signed Kerux component reproduced byte for byte at 28,727 bytes. The signed package is 29,155 bytes, SHA-256 `b0a27e9681f9b37f2dee5941ce46b24ed35845742d6857b8ef4a6aed463a425d`. It uses a public test seed. The allowlist still gates the exact bytes of both trial components.

- The [combined experiment](../experiments/local-applications/README.md#check-the-offline-screening) passed under the installed launcher. The [results](../docs/experiments/local-applications.md#offline-screening) cover all four guest/source combinations. With the agent locked and the original service paths absent, each line trace denied, approved, paused, resumed, sought, stopped and exited. The Kerux keyboard run reached the 10-second cut. Linux read notifications confirmed denial left the share unread. The continuous 40-second screening finished in 39.613 seconds on virtual devices with all 40 positions and one start.
- With the first ciphertext data block withheld, opening at zero failed while the 10-second seek reproduced all 14,731,220 expected bytes. Invalid grants, share, index, edition, slot and viewer failed. The agent home and provider lab hashes were unchanged. Jo still had 9,800 credits after the two initial 100-credit purchases. The library contains decryption material and local output checkpoints. Keep it private.
- The desktop build opened the signed catalog from a fresh directory in both terminals. With dummy devices it refused playback and stayed usable at zero starts. Actual speakers and display have not been evaluated. This is a single-host result. No third-party input or portability claim follows from it.

**Verification.** The final offline workspace passed 33 features, 211 scenarios and 873 steps, including the runner and existing delivery paths. The focused runner and Kerux runs passed 33 scenarios and 107 steps. The architecture check passed for 49 packages and the independent SDK consumer. Formatting, Clippy, fixture regeneration, the four restricted runtime tests, the nine all-feature host unit tests, both terminal integration tests and `git diff --check` passed.

An earlier workspace snapshot run alongside several builds reported two failing scenarios, including a timed retention audit. A focused `/home/dragon/.local/bin/tn-ipc-test spec features/services/cas_swarm.feature` rerun passed all 12 scenarios and 47 steps. The complete final rerun passed with no change to those tests. Avoid overlapping heavy builds with timed checks when reproducing the results.

**First usable player.** Jo opens the signed app with the agent locked, chooses a film, watches it offline, pauses, seeks and exits. Neither guest receives media bytes, local paths or provider credentials. The runner contains no Kerux branches. Leave remote delivery, payments and publication of app bundles for later work.

## Later experiments

The [sandbox storage plan](sandbox-storage.md) follows this trial. It covers private workspaces and independent access to service resources in Files and a player. The host handles caching and synchronization.

**Deferred by design.** Open boxes below describe optional experiments. Start a separate plan if someone needs a second handler, remote operation or distribution path. Keep browser integration, persistence and additional control types out until an application needs them. Revisit a public ABI only after another developer builds an app and a second host runs the same component. Do not claim portability from the two-app test. The private package, runtime, decoder and presenter are replaceable trials. No engine, media stack or support window is committed for production.

### Bring mobile-style intents to the action menu

- [ ] Use the existing [schema matcher](../crates/trust-protocol/src/profiles.rs) and [action menu](../applications/tn/src/actions.rs). Preserve [discovery without execution](../docs/decisions/0012-action-execution.md). Keep application declarations separate from signed service profiles. Match a recognized profile definition, permission and required schemas to a local handler. A match supplies no authority.
- [ ] Add a runner-owned picker in both directions. Start from a service resource and choose a handler, or let an app ask for one compatible resource. The handler opens it independently. Private sandbox files are ineligible. Support cancellation, a remembered handler preference and fresh item selection. Always support a standalone app with no selected item.
- [ ] Implement two independent handlers for the existing [photography action](../docs/protocols/service-profiles.md#offer-actions-locally). One takes a manual rectangle. The other proposes a centered square. Start with dimensions and a tiny host-rendered grayscale preview. No full graphics toolkit is needed to decide whether the returned crop is valid.
- [ ] For this operation, the host can supply dimensions and the prior recipe alone. Keep the exact source revision in the host. Accept only a bounded rectangle inside the image, attach it to the reviewed revision and offer to save a new linked recipe. Use the [existing example](../applications/trust-share/src/photo.rs) for behavior, without importing its fixture wallet into a guest. A later app that needs pixels can request a read-only, short-lived selected-item handle.
- [ ] Test a composer requesting one image. Select a private IDS original, apply either recipe, then approve saving a flattened rendition as a separate private IDS item. The composer requests only that accepted rendition through the IDS. Do not include the original, source links or private metadata. Expire handles on close, persona change or release switch. A recipient can retain bytes already delivered.

**Decision.** The composer and renderer stay unchanged when the editor changes. Listing handlers discloses no photo data. A new source revision cannot silently replace the reviewed input. Existing [resource scenarios](../features/applications/resource_actions.feature) continue to pass. Expand the common interface only where two implementations need the same behavior.

### Add one optional remote operation

Use the [estimator example](../docs/research/README.md#how-to-build-an-app) as an independent consumer when adding field editing. It can compute an estimate offline and ask a supplier for one price.

- [ ] Introduce a typed request for live stock and explicit denied, unavailable, pending, failed and completed outcomes. The host selects a permitted provider. Show the exact part number, recipient, price and spending ceiling outside the guest view. A periodic common price table should remain usable locally without disclosing individual projects.
- [ ] Bind approval to the exact request, session, provider, persona and operation. Save the operation reference before dispatch. Follow [each service's retry rules](../docs/protocols/service-profiles.md). Restart, redraw and replay must never commit a second purchase. If a reply is lost and no status operation exists, show uncertainty and stop.
- [ ] Keep [agent custody](../docs/decisions/0013-participant-signing-agent.md), [persona selection](../docs/decisions/0014-personas.md), [item access](../docs/decisions/0025-item-readers.md) and [service enforcement](../docs/decisions/0003-authorization-intent.md) separate. Use the normal trusted authorization flow for any signed write. Keep the app out of credential selection. Start with a simulated supplier and test credits. Count a real provider adapter as separate work.

**Decision.** Declining the lookup leaves the estimate usable. The app sees only the agreed result. An offline or interrupted purchase can be reconciled without relying on guest state. Measure whether the additional remote feature actually saves more time than it costs.

### Publish and share without a developer-operated application server

- [ ] Give the developer one sample project, a local preview mode, package inspector and reproducible release instructions. Verify that a second developer can build another app using the kit alone. Preview and production must agree on the interface and effective permissions.
- [ ] Bind the publisher, app name, exact artifact digest and length, interface version, state format, actions and requested capabilities in signed release metadata. Support a direct file and a signed IDS resource. Separate the [current inline implementation bound](../docs/services/identity.md#open-a-collection) from resource size. Do not make larger packages depend on one storage provider.
- [ ] Rehearse [sharing an exact release](../docs/research/experiments.md#share-a-release-from-a-personal-network), offline reopening and optional peer retention. Record missing transport and large-object support independently. The [current local attachment](../docs/architecture/transport.md) cannot serve an arbitrary remote user. Do not count a shared filesystem as successful Internet distribution.
- [ ] Keep follow, voluntary support and paid service calls independent. A copy must run without payment credentials or a license check. Cancel a contribution, change suppliers and install the same public update on two installations. Never expose supporter status to guest code.

## Verification and handoff

Run from the repository root. Follow the [offline IPC instructions](../tests/sandbox/README.md). On this checkout use the installed launcher outside the parent socket filter for socket-dependent checks. Keep all paths passed to `spec` repository-relative. Do not fall back to unrestricted execution.

```sh
cargo fmt --all --check
cargo test --locked --offline -p tn-app
/home/dragon/.local/bin/tn-ipc-test spec features/applications/local_applications.feature
/home/dragon/.local/bin/tn-ipc-test architecture
/home/dragon/.local/bin/tn-ipc-test workspace
git diff --check
```

For the full screening use the [media prerequisites](../experiments/local-applications/media/README.md) and the combined experiment below. For the standalone runtime, also use the [fixture build and comparison](../experiments/local-applications/README.md). The main workspace tests do not compile either engine.

```sh
trial=experiments/local-applications
cargo fmt --manifest-path "$trial/Cargo.toml" --all --check
cargo fmt --manifest-path "$trial/media/Cargo.toml" --all --check
python3 "$trial/sign.py"
cargo test --locked --offline -p tn-app --all-features
cargo test --manifest-path "$trial/Cargo.toml" --locked --offline --release -p tn-worker --features restricted -- --nocapture
/home/dragon/.local/bin/tn-ipc-test experiment experiments/local-applications/isolation.py experiments/local-applications/media/test.py experiments/local-applications/offline.py
```

Check the reported scenario count. Confirm the documented invocation of each interface works from a fresh directory. The launcher copies the current workspace when starting a workspace run, so finish edits first. If the media source changes, also exercise the existing delivery paths.

```sh
/home/dragon/.local/bin/tn-ipc-test spec features/applications/indexed_media.feature features/applications/media.feature features/applications/paid_media.feature features/applications/kerux_operators.feature
```

At handoff, update the resume section and check off only verified work. State the first remaining task and distinguish a simulated result, a trusted fixture and a tested isolation guarantee.

For each milestone, publish the working commands and limits in an application guide, measurements with reproducible fixtures under [experiments](../docs/experiments/) and any lasting decisions under [ADRs](../docs/decisions/). Leave the normal client usable without an installed runner. Retire this plan when its remaining decisions have been resolved.

**Defer** a web engine, a new general-purpose layout language, unrestricted background tasks, automatic code execution on receipt, universal remote invocation, a mandatory store and any new base protocol requirement. The first question is whether a small application can do useful work under a tight, intelligible grant of authority.
