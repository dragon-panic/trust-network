# Change the decoder while keeping the film

The [Linux trial](playback.py) plays the same four-second [WebM fixture](../../../tests/media/short.sh) with dav1d, installs a reviewed rav1d-safe build, withdraws it during playback, and restores dav1d. Both use Opus for sound. The guest can require `video-webm/1`. Only the installation can select a decoder or presenter. The [sandbox decision](../../../docs/decisions/0060-application-sandbox.md) and the installed binaries stay unchanged.

## Run the comparison

Use the [Linux media prerequisites](../../../tests/application-runtime/media/README.md), GNU patch, util-linux prlimit, Python 3.11 or newer and the offline Cargo caches for [delivery](../delivery/) and media. For the guest run add the libogg development headers and the [graphics build prerequisites](../README.md#build-and-check). Run from the checkout root with assertions enabled. The Python commands build their own helpers under `target/graphics-media` and use temporary installations and SDL dummy devices.

```sh
cargo build --release --locked --offline --manifest-path experiments/graphics/Cargo.toml --target-dir target/graphics --bin programme
python3 -B experiments/graphics/media/guests.py --network
```

The guest trial publishes the alternative decoder to a disposable IDS, authorizes a reader and buys verified Archive blocks at zero price through the [delivery trial](../delivery/src/main.rs). These services run in process. The trial uses only pipes and local files. It also installs the game for Jo, downloads the optional packs and exits the delivery process. After removing Jo’s staging files the driver reopens the encrypted pins for the game, map, mill and all four media items. The host reads each media pin only on grant. The club still uses local fixtures. Omit `--network` for local fixtures and a locally supplied replacement decoder. The extra transfer exercises access, integrity and delivery accounting. It does not measure a network link.

For just the film, run `python3 -B experiments/graphics/media/playback.py --network` or omit `--network` for the local comparison. This smaller check needs neither the signed packages nor libogg.

## What the two guests do

The [driver](guests.py) runs the same [settlement](../fixtures/river.pkg) and [Friday programme](../fixtures/club.pkg) at each stage. The [Rust process](../src/bin/programme.rs) checks exact packages and signatures, tries text-only admission, runs the import-free guests in Wasmtime, paints a selection and dispatches the [media events](../kit/media.rs). It waits for one acknowledgement after each turn. Wasmtime runs in the trial process without the production application worker policy. Use only the reviewed fixtures.

The Python harness accepts four named media operations. Each proposal gets a separate scripted answer. On grant, the host resolves the approved name, checks the signed hash and starts one presentation. A refusal opens nothing. Only the slot, event and local handle reach Wasm. The handle expires on end or stop and a late Started event then fails. A reservation yields a review proposal. There is no service dispatch or purchase. Every stage must match [the browser comparison trace](../browser/linux.json) for package and frame digests, selection and commands. The driver also compares failures, decoded media hashes and caption sequences across stages.

| Capability | Linux exercise and limits |
| --- | --- |
| `image-png/1` | Run the installed decoder in PNG mode. Validate the fixed RGB plane and dimensions up to 960 × 720. Pass the used rectangle in a sealed file to the SDL presenter and wait for Displayed. |
| `audio-opus/1` | Preload the interview or music. Play at zero gain, wait for 50 ms of queue consumption, pause, restore half gain and resume. Use the queue to collect the interview captions. |
| `video-webm/1` | Play the 320 × 180 AV1 and Opus fixture, pause, resume, collect captions against whole-second reports, then stop. The separate timing run plays to completion. |
| `cue-opus/1` | Preload up to 100 ms of sound, start at half gain and wait for the queue to drain. |

The [audio-only decoder](audio.c) installs the same Linux decoder policy before acknowledging readiness. It accepts one reviewed Ogg serial-zero stream of at most 128 KiB. It checks mono Opus at 48 kHz with 20 ms packets and trims 312 leading samples and the signed fixture's final padding. The [test device](sound.c) accepts at most eight seconds of raw 16-bit mono PCM and uses a dummy SDL stream. The C helpers are built locally from reviewed source. Only the WebM decoder travels through IDS and Archive. Audio-only and photo decoding finish before presentation. A single application grant covers each pair of helpers from loading the asset to closing the session.

The harness checks caption timing and content without painting subtitles. It runs the four media sessions in sequence. It does not demonstrate concurrent mixing, background playback, hardware audio focus or a human response. Ready-to-play timing starts after preloading and ends at the device acknowledgement. Grant-to-play includes local reading, verification and helper startup. Neither measures acoustic onset.

## Share the map texture

From the checkout root, with the graphics, delivery and Linux media prerequisites above, run

```sh
python3 -B experiments/graphics/media/shared.py
python3 -B experiments/graphics/media/shared.py --choose
```

Use `--choose` for the participant exercise. Cut Room has an export waiting. Try to finish it and return to River with the same watermill selected. Repeat when both programs have the same publisher. The publisher names and Cut Room’s single export frame are synthetic. Cut Room writes no output file. The game runs its real Wasm turns and the four-second clip plays on virtual devices. Each exercise starts from Jo’s temporary offline save.

The [driver](shared.py) builds the optional [host](../src/bin/shared-media.rs) with the [runtime allocator](../../../crates/trust-app-runtime/src/resources/). It delivers the reviewed River game, discards Jo’s staging files and starts from encrypted pins. The editor’s first request fails while the game holds the only picture buffer. On a decision to lend it, a separate scripted approval starts the film. A 64 KiB window carries one chunk at a time to the test harness. The guest gets only a handle. After the presenter reports playback, the host pauses River and lets the editor use the picture buffer.

Without `--choose` the driver runs two checks unattended.

1. Lose the game while the editor owns the buffer. The driver observes process exit, stops the player and checks that the decoder is gone.
2. Reopen the same installation. Hold the editor buffer for 250 ms during playback. The game keeps its live world and cannot charge a second texture. Release the editor, compare the repainted pixels, finish playback and check the seven pack hashes and the saved selection against the original installation.

Look for `STOPPED` in the first run and `state` equal to `[1, 2, 0, 0, 80]` in the second. Compare [one run](../results/shared-media.json) and [its limits](../../../docs/experiments/graphical-applications.md#give-the-editor-the-map-texture). The driver uses the graphics trial’s in-process Wasmtime host and the separately confined Linux decoder. It exercises no installed guest interface.

## What can run

- The installer compares the received bytes against a separate local build of the reviewed source. Scripted installation approval covers the pair. A digest mismatch, denied approval or withdrawn decoder leaves the candidate inactive. Try only these fixtures in a disposable checkout.
- The [presenter](../../../runtime/tn-app/linux/media/src/present.rs) embeds the approved decoder digest. Each decoder change therefore requires its own local presenter build. The host checks the presenter and runs the open descriptor. The presenter does the same for the decoder. Substituting the other reviewed binary under either filename fails before playback.
- For film playback the trusted host seals the approved bytes in memory. The presenter opens them after readiness and the play command. The decoder receives the stream over a pipe after [process confinement](../../../runtime/tn-app/linux/policy.c). It has neither a file argument nor an environment. The driver checks its separate session, no effective capabilities, no new privileges and additional seccomp filter. All supplier dealings finish outside both helpers.
- Each operation reserves two 256 MiB address-space limits. The presenter inherits a hard limit through prlimit and the decoder sets its own. The guest WebM trial adds 1 MiB for the source and 1 MiB for the sealed stream. The standalone timing probe reserves twice the known film length. PNG adds a 1 MiB input allowance, the fixed decoded plane, a working copy and a sealed copy. Ogg adds a 128 KiB input allowance and two eight-second PCM buffers even for a short cue. All three guest allowances include one extra byte to detect oversized inputs. Each profile refuses a grant one byte short before creating either process and retries at the exact limit. The driver checks release after every session. The reservation excludes interpreter overhead, cache internals and test comparison buffers.
- The scripted checks cover unsupported format, a malformed track, seek, pause, resume, stop, window close, killing the decoder while playing, fresh playback and withdrawing an active installation. Withdrawal stops its session. A repeated approval for the same withdrawn digest fails. The withdrawal list lasts for the trial process.
- After the shared trace, the driver starts a fresh film in each live guest. It kills the decoder, waits for the presenter to report failure and delivers Lost. A new grant supplies a different handle. The guest refuses a late Started for the lost session and accepts Started and Stop for the replacement. Compare the nine additional commands under `loss_trial` in the results.

## Read the measurements

The [raw decode check](../../../tests/application-runtime/media/verify.py) compares the timestamp of each 40 ms pair and hashes all 100 pictures and 192,000 samples separately. This unpaced comparison buffers the decoded film. The [instrumented presenter](observe.patch) times a separate real-time playback from accepting Play to the first completed SDL picture and to resuming the primed audio device. The observer build only adds measurements in a temporary source copy. Its hash can change with the toolchain and build directory.

A refill that finds an empty audio queue after launch counts once. The largest picture lag compares the consumed audio bytes when each frame was due with its intended time at 96 bytes per millisecond. A frame counts when SDL presents it. Stop measures from the command through process exit and the decoder cleanup check. The dummy devices cannot measure screen or speaker latency, hardware underruns or physical synchronization. The host samples peak RSS at the first play report for the decoder and the third second for the presenter.

For a separate check of trimming, compare the audio-only `pcm` hashes in [the results](results.json) to the reference decoder on the three reviewed inputs.

```sh
for name in music interview cue; do
    ffmpeg -nostdin -v error -c:a libopus -i "experiments/graphics/assets/$name.opus" -f s16le - | sha256sum
done
```

## One transfer on 25 December 2026

The [recorded run](results.json) used Linux 7.2.11 x86-64 on an AMD Ryzen AI 7 350 with Rust 1.99.1, SDL 3.4.18, FFmpeg 9.0.2, dav1d 1.5.4 and Opus 1.6.1. The alternative executable was 4,812,408 bytes. The supplier delivered 4,981,428 bytes of blocks at zero charge. Both decoders returned the same video and audio hashes, controls and failures. Each run presented 100 frames with no empty refills and a maximum picture lag of 18.667 ms.

| Decoder | First picture (ms) | Audio resumed (ms) | Stop (ms) | Decoder peak at start (KiB) |
| --- | ---: | ---: | ---: | ---: |
| dav1d | 13.609 | 13.609 | 53.645 | 6,648 |
| rav1d-safe | 15.194 | 15.196 | 52.309 | 9,456 |
| dav1d restored | 16.258 | 16.261 | 65.189 | 6,620 |

Both guests matched the reference trace at all three stages, including 32 commands for the game and 33 for the club. The six 90 ms cues took 3.206–6.373 ms from grant through the SDL play acknowledgement. With the clip already queued, that interval fell to 10–35 µs. The three audio-only PCM hashes matched FFmpeg with libopus, including the final trim.
