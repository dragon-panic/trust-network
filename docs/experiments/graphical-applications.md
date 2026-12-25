# One drawing area, three displays

25 December 2026 · [Run the trial](../../experiments/graphics/) · [Drawing kit](../../experiments/graphics/kit/) · [Trial plan](../../plans/graphical-applications.md) · [Choose your own host](../design/trust-network-desktop.md#choose-your-own-host)

The camera panned 32 units. A click at (435, 290) selected the watermill. Four simulation steps arrived while paused. The [valley trace](../../experiments/graphics/results/valley-trace.json) shows identical state, batch and pixels across those steps. After resume the mill advanced two ticks. Selecting the ridge windmill from the list changed the selection and kept the camera where it was.

**Use a bounded command batch for the next trial. Keep the ordinary worker.** At 500 moving figures a batch averaged 31,319 bytes. Even sending only changed spans of the image took about 1.15 MB per frame. Keeping a Wasm instance resident saved 13.6 µs at the median in the first run and 8.6 µs in the [repeat](#repeat-on-the-same-desktop). The experiment found no 2D deadline problem to justify acceleration or a new trusted device boundary. The signed application interface, installation, Linux worker and media presenter remain unchanged.

## Where the bytes went

The [software benchmark](../../experiments/graphics/src/bin/measure.rs) ran on an AMD Ryzen AI 7 350 with 16 logical CPUs, Linux 7.2.11-arch1-1 and Rust 1.99.1 in release mode. The Wasm guests used Rust 1.89.0. The Radeon 860M did no rendering. Seed 42 determines the map and the figures. Each case opens a fresh program, draws once, then measures 120 frames. Frames 20, 40 and 80 pan right, select and pan left. Other draws advance one 60 Hz step or two at 30 Hz. Four checkpoints per case had identical pixels across transports.

The [36 cases](../../experiments/graphics/results/transport.json) cover 800 × 450 and 1280 × 720 output, 1, 100 and 500 figures, two rates and three transports. These are the 500-figure results at 1280 × 720. Times are milliseconds from input or scheduled step to completion of the software output buffer.

| Transport | Rate | Mean bytes per draw | Median | 95th percentile | Misses / 120 |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full logical image | 60 | 1,440,000 | 1.342 | 1.356 | 0 |
| Changed spans | 60 | 1,149,626 | 1.405 | 1.425 | 0 |
| Commands | 60 | 31,319 | 1.318 | 1.333 | 0 |
| Full logical image | 30 | 1,440,000 | 1.345 | 1.362 | 0 |
| Changed spans | 30 | 1,154,537 | 1.405 | 1.428 | 0 |
| Commands | 30 | 31,319 | 1.317 | 1.329 | 0 |

Every case uses the same guest simulation and command generation. The Wasm boundary carries 16 input bytes plus the returned batch. The table counts a **second**, in-memory transport. The pixel cases validate and paint on the sending side. Full copies all 800 × 450 RGBA pixels. Dirty scans each row, copies from its first to last changed pixel and charges eight bytes of span metadata. Two figures moving at opposite ends of a row make that a long span. With one figure at 60 Hz the average fell to 24,259 bytes. The command case copies the batch, validates and paints on the receiving side with a cached 256-byte asset. The three paths then write the same final buffer, 3,686,400 bytes at 720p.

The raw rows separate guest time, preparation and copy, and presentation. Painting moves from preparation to presentation for commands. Input samples cover just the three interactions. There is one synchronous frame in flight. The 4,320 unpaced draws all fit their respective 16.67 or 33.33 ms compute budgets. First frame including admission and compilation took 9.6–13.1 ms. CPU ranged from 26 to 185 ms per 120 draws including checkpoint hashing. Peak RSS is a process high-water mark, up to 19,792 KiB. A [second run](../../experiments/graphics/results/constrained.json) pinned the process to logical CPU 1 during other builds. At 500 figures the 60 Hz command p95 reached 2.49 ms. This bounds one constrained desktop case. A phone, a compositor and physical scanout can add costs outside these measurements.

## Repeat on the same desktop

The participant reported that the examples worked and repeated the five measurements on 25 December. The [ordinary run](../../experiments/graphics/results/repeat/transport.json) and [run pinned to logical CPU 1](../../experiments/graphics/results/repeat/constrained.json) each covered 36 cases and 4,320 draws. All byte counts matched the original transport trial. Neither run missed a software deadline.

At 1280 × 720 with 500 figures and a 60 Hz budget, the command path took 1.30 ms at the median and 1.31 ms at p95. Pinned to one logical CPU, those times were 1.96 and 1.97 ms. The main gain was the number of bytes crossing the second in-memory boundary. Commands used about 1/46 of the full image payload, while the two median frame times differed by only 0.021 ms in the ordinary run. The [live GTK link](../../experiments/graphics/src/bin/live.rs) still sends the full logical RGBA picture over its display pipe.

The [lifetime repeat](../../experiments/graphics/results/repeat/lifetime.json) used the same Wasm digest and seed. All three final state hashes matched. At 500 figures the median fell from 19.4 to 10.8 µs with a resident instance. That saves about 0.05% of a 60 Hz frame budget. The [restricted run](#the-restricted-worker) measures the worker pipe with the same simulation.

The [four idle samples](../../experiments/graphics/results/repeat/idle.json) again recorded zero host-thread scheduling events. Across [30 terminal launches per directory](../../experiments/graphics/results/repeat/terminal.json), the median was 1.19 ms alone and 1.28 ms with optional files. The p95 went the other way, from 1.84 to 1.63 ms. The same terminal binary ran in both directories. These small differences give us no reason to change startup.

## The restricted worker

At 143 figures the map opened, panned and selected the watermill. **Adding the two pause bars made the reply too large.** The [test component](../../experiments/graphics/restricted/guest.rs) fits the world and drawing commands into the 16 KiB state field. Each extra figure adds two 21-byte rectangles. The selection adds one and the pause bars add two more. An opening frame with 144 figures fit by three bytes. At 145 even the opening frame failed. All nine events fit at 142. Keep the world and disposable drawing data separate in any future interface.

The [comparison](../../experiments/graphics/restricted/) ran the original 100-figure trace through a copy of the stock Linux worker. The driver passed only the 28 world bytes into the next turn. Every state byte, command digest and painted image digest matched the [recording](../../experiments/graphics/results/valley-trace.json). The second worker ran unchanged signed Notes. Both workers used zero measured CPU during a 100 ms wait for a scripted save decision. The refusal left the draft intact. The driver interleaved their turns, so this gives no throughput estimate for simultaneous busy applications.

The [ordinary run](../../experiments/graphics/results/restricted.json) and [run pinned to CPU 1](../../experiments/graphics/results/restricted-one-cpu.json) used the same Ryzen desktop, Rust toolchains and software drawing as above, with Python 3.14.8 driving both pipes. Startup took 50.8 and 65.5 ms respectively for the valley. The first worker peaked at 17,760 KiB resident and 39,640 KiB mapped. Each timing below is an independent median in microseconds over nine events. Scheduling and buffering affect these short samples.

| Operation | Ordinary | CPU 1 |
| --- | ---: | ---: |
| Stock worker call including Python JSON | 687 | 703 |
| Of that, Python reply decoding and checks | 400 | 559 |
| Send commands to the software renderer and receive acknowledgement | 19 | 11 |
| Validate the batch | 14 | 12 |
| Paint the logical picture | 297 | 296 |
| Request and read the full RGBA picture | 650 | 257 |

The median batch occupied **14,526 bytes**. Encoding the result as a JSON list of bytes produced a 41,312-byte median worker reply. The [renderer](../../experiments/graphics/src/bin/pipe.rs) received 130,755 command bytes across nine draws and returned 12,960,000 pixel bytes. The two transfers bracket validation and painting. They exclude GTK and scanout. A separate full-size pixel result probe closed the worker pipe in both runs. Even the 1,440,000 raw bytes exceed the 256 KiB message ceiling.

A [timed worker copy](../../experiments/graphics/restricted/timing.patch) measured compilation and the initial check at 57.4 ms in the ordinary run. Median instantiation took 26 µs, the component call including WIT conversions took 36 µs and worker serialization took 138 µs. The remaining 55 µs after accounting for request parsing and those three stages includes pipe waits, scheduling and cleanup. The guest used a median 89,728 of 200,000 fuel units. The adapter has no imports. These costs include the chosen encoding and test harness. They give us a reason to test a bounded binary drawing channel before changing instance lifetime.

The stock worker accepted 16,384 input state bytes and closed on 16,385. A non-yielding guest lost its worker. Stopping another worker triggered the driver's 250 ms deadline. Repeating the final selection from a fixed checkpoint produced 123,857 replies before the process died at 9.94 measured CPU seconds under the ten-second limit. A fresh worker returned the identical reply. Counting across both processes reached 10.10 CPU seconds. A per-process ceiling cannot enforce a session allowance across restarts.

## The editor needs memory

The [scaled pool](../../experiments/graphics/pool.md) protected the world and let the editor overwrite reclaimed cache bytes. With 320 synthetic MiB free, the host recovered 192 before granting 512. Recovering only 128 left room for the 448 mode if accepted. A refusal or no release left the editor with zero. The [four cases](../../experiments/graphics/results/pool.json) kept the paused watermill selected. A fresh guest regenerated the same picture while the editor held its grant. After the cache refill all four remaining events agreed with uninterrupted play.

This is a single host reusing space in a fixed array. Its world occupies 28 real bytes. It establishes when an allocation can safely change hands. It leaves operating system memory reclamation, large resident worlds and coordination across desktop processes open.

## What the host owns

The [form](../../guest-kit/compat/a2ui/graphics/map.json) describes an accessible drawing area and ordered buttons. The [trial package](../../experiments/graphics/src/package.rs) carries its own domain tag, signature, view, feature requirements, Wasm and one digest-checked image. The fixture signing seed is public. This envelope is for reviewed test data. The installed [WIT comparison host](../../tests/architecture/compat/) passed its pinned suite and refused both experimental envelopes at the length check. These files grant no authority on a Trust Network installation.

Only the form description travels through the presentation model. Drawing, the clock, image IDs and host review stay local. A text host gets the counts or mill names for optional drawing. It declines a game requiring drawing or ticks before starting the guest. The static map uses the same Wasm without a clock. The [terminal trial](../../experiments/graphics/results/terminal.json) alternated 30 launches per directory of the same text executable on the A2UI mill list. Median time through the first terminal frame was 1.21 ms alone and 1.26 ms with the optional helper, GTK script and two packages alongside it. File bytes grew from 18,279,216 to 32,653,059 excluding shared libraries, Python and common installation files. A normal installation takes none of the extra files.

The [kit](../../experiments/graphics/kit/README.md#replay-contract) exposes opaque clear, colored rectangles, scaled and mirrored sprites, nested rectangular clips and straight line segments with source-over blending. One 64 KiB batch can contain 4,096 operations, eight nested clips and eight million units of draw work. A [source-level SDL subset](../../experiments/graphics/kit/sdl.rs) translates pointer and list input, clear, color, fill, texture copy and present. The [one-tile port](../../experiments/graphics/kit/port.rs) adds a draw-color call and an event match. Four steps matched byte for byte. The Wasm sizes were 6,921 bytes direct and 6,919 through the adapter. Neither example needed general curves, guest font loading, arbitrary transforms, raw pixel upload, device access or graphics contexts. Use ordinary controls for localized text. Canvas logs use integral coordinates. The renderers can disagree on fractional texture scaling, translucent rounding and diagonal line ties. These fixtures require exact RGBA equality and keep font rasterization outside the compared image.

## What survived a change of renderer or host

1. The Rust validator replayed the [recorded batch](../../experiments/graphics/fixtures/valley.gfx) before either comparison display ran. [Rejection cases](../../experiments/graphics/tests/replay.rs) cover malformed lengths, unknown opcodes, non-finite values, image limits, stale handles, unbalanced clips and excess work. A rejected update leaves the old pixels usable. Drawing an imitation OK button beyond the top of the guest cannot touch the host's row or answer a review.
2. We [froze SDL and Firefox Canvas](../../experiments/graphics/results/frozen.sha256) before giving a separate author agent the public kit and the form example. The author built [an apple harvest chart](../../experiments/graphics/chart/) without access to the host or display implementations. A click on each of seven bars and the corresponding list button yielded identical [selection, batch and image](../../experiments/graphics/results/chart-trace.json). The [before](../../experiments/graphics/results/before.sha256) and [after](../../experiments/graphics/results/after.sha256) digests match. Rust formatting later moved assertion locations embedded in Wasm. The rebuilt packages have different signatures. Their [new baseline](../../experiments/graphics/results/rebuild-before.sha256) matches [the repeat](../../experiments/graphics/results/rebuild-after.sha256). The renderers remained frozen.
3. An independent agent implemented [a third renderer](../../experiments/graphics/gtk/check.py) from the recording contract and fixtures. GTK 4.24.1 reproduced both images exactly, retained the image through Spanish caption changes, exposed the description and traversed the companions in order at enlarged size and high contrast. Translation strings are test data. Private Broadway used the test accessibility backend. [SDL's dummy window](../../experiments/graphics/displays/) mapped a rotated 450 × 800 viewport correctly, lost focus at review and remained unfocused when raised. Require a fresh focus event. The embedded GTK trial keeps the controls and image in one focus order. The participant trial used this layout.
4. The [independent V8 host](../../experiments/graphics/compat/) verified signatures and feature refusal, reopened Wasm on every turn and compared every state byte and batch digest with the resident Rust guest. It also refused a modified package. SDL, Canvas and GTK are displays of one Rust host. SDL and Firefox take validated recordings, never guest-supplied scripts. The [full replay](../../experiments/graphics/results/sequence.txt) compared all nine valley and eighteen chart images, including the pause and bar boundaries. Firefox reported missing font configuration and a nested namespace warning inside the offline launcher. Pixel and DOM checks passed.
5. The [live GTK test](../../experiments/graphics/check_live.py) drove both signed packages on private pipes. Pointer and companion selection agreed in two letterboxed viewports. Keyboard focus traversed the companion buttons in order. Save hid the surface and focused Cancel. A stale reply could not keep a snapshot. Both Cancel and Keep restored the same pixels and returned focus to the save control. Broadway supplied no after-paint timestamp. GTK did provide those timestamps on the participant’s desktop.

## Live desktop trial

On 25 December 2026 one participant ran the map and harvest chart and reported that both felt fast. Keyboard and mouse input felt responsive. They saw no flicker or other visual artifacts. All four [build digests](../../experiments/graphics/results/live-gtk.sha256) matched the files used for the replay.

The map received 74 pan inputs, four mill button activations and six picture presses. The drawing area changed from 940 × 1706 to 2848 × 1573 GTK units. Picture presses changed the selection at both sizes. The chart received six picture presses at the wider size. Replaying those 90 inputs through the same host without animation ticks reproduced every change, unchanged picture and missing frame. The first map press landed in the empty margin above the map. Holding the camera at its travel limits accounted for 28 unchanged pan inputs.

| Window | Inputs | Timed changes | Median to GTK after-paint | Longest timed change |
| --- | ---: | ---: | ---: | ---: |
| Map | 84 | 29 | 6.89 ms | 15.05 ms |
| Chart | 6 | 5 | 4.25 ms | 4.98 ms |

The [summary](../../experiments/graphics/results/live-gtk.json) counts only pictures that remained current until GTK signalled after-paint. On the moving map, a newer picture replaced 25 of the 54 changed pictures before that signal. A new picture can carry the same selection forward. The timings exclude those replacements and measure from the application callback. A camera would be needed to time the physical press through the first visible change.

The trial supports keeping the software renderer for these examples. Neither focus log shows entry into Save review. The [private test](../../experiments/graphics/check_live.py) covers that transition. Later builds log each Cancel and Keep decision and the focus control on entry and return. The [trial guide](../../experiments/graphics/physical-display.md) explains how to pair camera annotations with selections. The trial closed with [two observations deferred](../../plans/graphical-applications.md#physical-display-follow-up). We collected neither participant feedback on review focus and assistive technology nor camera timings.

## Lifetime and loss

The [lifetime comparison](../../experiments/graphics/results/lifetime.json) interleaved 240 updates per population. With 500 figures, median and p95 were 24.6 and 42.7 µs for a new instance per turn, 11.0 and 15.7 µs for a resident one. The fresh path restored and returned 28 bytes each turn. The resident one returned state once at the end. Every batch and final snapshot agreed. This models the step policy in one Wasmtime process, excluding WIT lifting, worker isolation, process startup and the production JSON pipe. Keep those boundaries intact. A larger world or measured IPC cost could change the choice.

The [engine](../../experiments/graphics/src/engine.rs) accepts no imports, caps the module at 1 MiB, memory at 16 MiB, state at 16 KiB, and arms two million fuel units and a 50 ms watchdog per execution turn. Tests stop a non-yielding start under each limit. The [session tests](../../experiments/graphics/tests/session.rs) replace five obsolete pictures in a single slot while handling key release synchronously. Host decisions bypass that slot. The drawing session has no service, network or purchase operation. The separate delivery trial opens its own circuits. Existing accepted work remains with its [provider](../architecture/host-interface.md#optional-presentation-and-jobs).

A simulated phone rotation during touch clears held input, pending pixels, elapsed debt and sound. The host rechecks the release and creates a fresh asset handle while retaining the live world. One hour asleep followed by 17 ms advances one tick. A four-voice in-memory mixer tests mute, volume, stop and a 100 ms limit per voice. Gamepad remapping uses synthetic button indices. Neither test opens hardware. The [idle samples](../../experiments/graphics/results/idle.json) saw zero host-thread scheduling events over one second each for the static map, chart, paused game and background game. These counters exclude the Python window and operating system.

The host binds input to one release, instance, persona, context and focus generation. A separate in-memory slot holds only the last approved versioned state and pause flag with ownership metadata. Declining a later save leaves the first copy intact. After instance loss a new instance recovered it under the same release, persona and context. Foreign personas and contexts failed. The [V8 recovery check](../../experiments/graphics/compat/recovery.cjs) independently restored the exact bytes at event 3 after declining a second save at event 8. The first decision ticket could not be reused. The [comparison programs and packages](../../experiments/graphics/results/recovery-before.sha256) kept [the same digests](../../experiments/graphics/results/recovery-after.sha256) across this additional check. The exercise stops at that host boundary. Durable save providers, a production signing interface and a persistent worker would each need a separate decision.

The installed offline checks passed for isolation, media, graphical presentation, activity, files, compatibility, releases, distribution and architecture. They run with the experiment tree absent under [ADR 0071](../decisions/0071-ordinary-checks.md).

## The same map from two sources

Jo opened a link to the game. Lee followed a curator's recommendation. The [delivery report](../../experiments/graphics/results/distribution.json) shows the same signed release and exact IDS asset document on both routes. A separate author built the [Wasm guest](../../experiments/graphics/river/) against the trial kit. The [publisher](../../experiments/graphics/delivery/) signs the guest package reference and catalog reference with a disposable identity. The release uses `trial/game/1`. Production application admission and the WIT contract stay unchanged.

| Before the first move | Bytes per reader |
| --- | ---: |
| Signed game package | 21,511 |
| Opening valley and mill texture | 1,768 |
| Total opening payload | 23,279 |
| Archive objects for that payload | 33,080 |
| Deferred chapter, photo, music, film and cue | 797,152 |

The Archive count includes encrypted blocks and Merkle nodes. It excludes IDS metadata, circuit traffic and the later direct read. Jo's other device served Lee's opening map. The trial runs the actual services and circuits inside one process. Each supplier accepted zero-price orders. The roles have separate test keys. These figures say nothing about physical network speed.

The [host](../../experiments/graphics/src/bin/distribution.rs) pinned the opening set and started the game offline. It then passed an exact IDS address to a fresh guest. Only after the guest returned a read request did the host open another circuit. The [broker](../../experiments/graphics/src/resources.rs) returned 1,024 bytes and then 488. A separate request returned a sprite handle. The host rejected a byte read against the image, a changed grant and late results after cancellation. The same game logic built with a run-length decoder loaded a 756-byte map in one turn. The host never parsed a terrain cell.

Clicking at (470, 285) selected the watermill. Both readers saved the same five bytes, `[1,2,0,0,80]`. Their later chapter downloads each stopped after the root block. Each reader chose a different second supplier and reused the verified root. Reopening the save produced exactly the original picture through a fresh handle. The [disk test](../../experiments/graphics/delivery/full.sh) also reopened the previous selection and save after an actual out-of-space failure on a private filesystem. Rolling back the pack selection and offloading the game left the editor's own map pin readable.

## A programme and a game on two hosts

[Try the two signed packages](../../experiments/graphics/README.md#try-the-game-and-friday-programme). The independent Firefox host and Linux Wasmtime host matched all four state snapshots, four picture hashes and [65 media commands](../../experiments/graphics/browser/linux.json). Both refused the drawing requirement on a text host before disclosing the selection. The [typed export](../../experiments/graphics/src/media.rs) kept accessible descriptions and captions. Replaying it in Firefox created no player or resource request.

In the automated [Firefox trial](../../experiments/graphics/browser/), selecting a table left the interview playing. Only the reservation button requested review. Leaving the view retained Stop when the host had allowed background audio. A separate trial withheld that permission and stopped playback on departure. A simulated interruption removed the player, rejected its late event and recreated the picture at portrait width. The browser used local reviewed bytes, native codecs and synthetic input.

One participant tried `millford.html` and reported enjoying the audio and video, the image in the inventory and the playback controls.

The [Linux comparison](../../experiments/graphics/media/) used separate confined decoders and host-owned SDL dummy devices. The guest received events and handles. The game reopened Jo’s encrypted pins after the delivery service exited and the host discarded the staged files. The game’s photograph, music, cue and film came from those pins. The club used local media. Both guests received the same playback events after native and keyboard pause and resume in Firefox. The trial refused each session with a grant one byte short. With the full reservation, all three runs showed 100 pictures and 192,000 samples with identical decoded hashes, no dropped pictures and no empty refills. Maximum picture lag against the virtual audio clock was 18.667 ms. [Recorded timings](../../experiments/graphics/media/results.json) put the first picture at 13.609–16.258 ms and audio resume at 13.609–16.261 ms after Play. Starting a preloaded cue took 10–35 µs. Stop through process exit took 52.309–65.189 ms. Physical display and speaker latency are outside those intervals.

The alternative decoder arrived as 4,812,408 passive bytes through IDS and Archive. The installation checked it against a local build and required separate approval for the decoder and its matching pinned presenter. Both guests ran unchanged with dav1d, rav1d-safe and dav1d again. After a decoder crash, each running guest received a loss event, rejected a late event on the old handle and stopped a fresh session. The tests also withdrew an active installation and rejected substitution. The guest had no way to select a binary or place a delivery order. Linux ran the media sessions in sequence. The browser preview can overlap a cue with a track.

## Give the editor the map texture

The editor asked for 1,440,000 bytes for an export. The [allocator](../../crates/trust-app-runtime/src/resources/) refused while the game held the only 800 × 450 RGBA texture. The host cleared it, returned its charge and let the synthetic editor overwrite the same buffer. The mill stayed selected. The host refused to allocate another picture until the editor closed.

The [shared media trial](../../experiments/graphics/media/README.md#share-the-map-texture) used the actual payload lengths. Its 539,587,401-byte pool covered two 256 MiB helper address-space limits, two 637,358-byte film copies, the texture and 1,773 bytes for the opening map, sprite and save data. A separate 823,459-byte storage charge covered the game, catalog and seven packs. The host reserved two helper slots, one 64 KiB transfer at a time, four seconds of sound, 100 film frames at 320 × 180 and two map paints. The guest received no service activation.

In the [recorded run](../../experiments/graphics/results/shared-media.json) the driver killed the game process during playback and stopped both helpers in 62.979 ms. A fresh process reopened Jo’s save without staging files or a supplier. This time handing over the texture took 0.379 ms and returning it through repaint and hash comparison took 2.212 ms. Both timings include the control pipe. Every pixel, the five saved bytes and all seven pack digests matched the installation trace.

The SDL dummy device presented 100 pictures with zero empty audio refills. The largest observed queue after a refill held 160 ms of sound. Peak picture lag against the virtual audio clock was 18.667 ms. The decoder’s peak resident size sampled at startup was 6,708 KiB and the presenter’s sampled at three seconds was 7,872 KiB. The pool counts enforceable helper limits and selected buffers. Wasmtime, interpreter overhead, cache internals and temporary verification work remain outside it. This shows buffer reuse inside one host. It establishes no system-wide RAM or hardware latency guarantee.

With `--choose`, scripted answers tested lending and resuming with different publisher names and with both applications labelled River Studio. A tick delivered during the loan left the game paused. A tick after resumption moved it forward. We also exercised waiting, cancelling the export and leaving the game paused. Cut Room is a single simulated frame writer. Publisher labels are examples. These runs test control behavior and preserve separate allocations by release.

In a participant exercise the first description of the memory shortage suggested closing other applications. The release identifiers did not clarify the choice. We presented the consequences in terms of the game, the picture and the export. The participant chose **Cancel the export and keep playing** both times, including when the publisher names matched. Replaying those choices advanced the mill and left the save intact. The lending and resumption observations above come from the scripted runs.
