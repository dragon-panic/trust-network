# A restricted WebM screening

The [runner walkthrough](../../../docs/applications/tn-app.md#play-a-trusted-local-film) builds a desktop player. The Linux [decoder and presenter](../../../applications/tn-app/linux/media/) have their own Cargo workspace. Use Rust 1.89 or newer, a C compiler, Python 3.11+, pkg-config, the development files for libseccomp, dav1d, Opus, libpng 1.6, libturbojpeg with the tj3 API and TJPARAM_MAXMEMORY, and SDL3, and FFmpeg with libaom, libdav1d and libopus. Cache the dependencies once with network access.

```sh
cargo fetch --locked --manifest-path applications/tn-app/linux/media/Cargo.toml
```

## Check both decoders and the presenter

From the repository root, with all three dependency caches ready, run the unattended trial. It uses temporary trusted films. The desktop build rejects the dummy devices. Only the separate `headless` build accepts them. No commands display a window on the operator's desktop or send sound to speakers.

```sh
python3 -B tests/sandbox/build_spec.py --apps
"$HOME/.local/bin/tn-ipc-test" apps isolation media
```

The [policy probes](../isolation.py) require the installed launcher. On a checkout without that launcher, use the [offline IPC instructions](../../../tests/sandbox/README.md). The media checks alone can also run with `python3 experiments/local-applications/media/test.py` on Linux. They use pipes, procfs and SDL dummy drivers. The script builds the test pair in `target/tn-media/release`, the desktop pair in `target/tn-media/desktop/release` and a comparison decoder in `target/tn-media/compare/release`. Repeat individual checks after building.

```sh
trial=experiments/local-applications/media
python3 "$trial/verify.py" > target/media-results.json
python3 "$trial/presentation.py"
python3 -B "$trial/desktop.py" target/tn-media/release
cargo fmt --manifest-path applications/tn-app/linux/media/Cargo.toml --all --check
cargo clippy --manifest-path applications/tn-app/linux/media/Cargo.toml --locked --offline --all-features --all-targets -- -D warnings
```

- [verify.py](verify.py) generates and times the short and long trusted fixtures, samples decoder memory after initialization, compares unpaced decode times and hashes, checks every timestamp and tries malformed streams. Its reference and test buffers can hold the whole decoded film. The player uses bounded queues.
- [presentation.py](presentation.py) checks readiness before reading, pause, resume, early window close, lost input, process cleanup, malformed output and recovery. A test-only control posts an SDL window close event. The test checks the desktop build with unavailable devices before exercising the headless build.
- [desktop.py](desktop.py) drives the signed guest with two local entries through the actual line and keyboard interfaces. It replaces a selected file, kills the component worker during playback, checks process cleanup and plays again.

The [desktop exercise](desktop.py) runs the signed Player and Screenings packages. It watches separate input files, withholds permission to list and to play, then checks playback of the second item, pause, resume, seek, stop and replay. The [offline exercise](../offline.py) runs the same checks against a verified membership cache.

## Private process interface

For a sealed recording, the host first runs the pinned decoder with `--duration` and the same three pipes. It waits for `TNL1` after confinement before sending the approved bytes. The decoder scans the packet times, checks the final trim and returns one byte for the duration in whole seconds. The host requires a successful exit, a value from 1 to 40 and no extra output. This pass opens no devices. Playback still decodes and validates the packets.

The host starts an installed sibling `tn-present` for one authorized selection. The presenter starts `tn-decode` with an empty environment, three pipes and no file arguments. The decoder moves the audio pipe to descriptor 3, closes stderr, installs the [media policy](../../../applications/tn-app/linux/policy.c), initializes codecs and sends `TND1` on its video pipe. The presenter checks the display and audio device and reports `READY`. Only the host's `g` command admits media. Pause, resume and cancellation use `p`, `r` and `q`. Closing the control pipe also cancels. The presenter reports whole seconds with `PLAYING` and `PAUSED`, then `ENDED`, `CLOSED` or `FAILED` as appropriate.

[The decoder](../../../applications/tn-app/linux/media/src/main.rs) emits a little-endian unsigned 32-bit millisecond timestamp before each fixed block on both pipes. Each 40 ms pair contains one 86,400-byte, planar 320 × 180 YUV420p video picture and 1,920 mono signed 16-bit little-endian audio samples at 48 kHz. The [presenter](../../../applications/tn-app/linux/media/src/present.rs) checks both timestamps against the expected frame number. It rejects partial data, surplus output, abnormal exit and two seconds without progress. Its three queued pictures and one partial pair are independent of movie size. Pausing stops the audio clock and stops feeding and draining the decoder. Stop drops all queued output and reaps the decoder.

The [demuxer](../../../applications/tn-app/linux/media/src/webm.rs) handles the narrow streaming WebM fixture profile. It reads definite clusters, one unlaced packet per block, one frame per video packet and 20 ms Opus packets with a 312-sample pre-skip and a final 648-sample trim. It has no external track, attachment, playlist, subtitle, font or URL resolution. Stereo, variable timing, arbitrary WebM files and general seeking are outside this trial. Keep inputs restricted to trusted development material. See [measurements and limits](../../../docs/experiments/local-applications.md#local-media-trial).

## Installed source

With `--screenings DIR`, the [host](../../../applications/tn-app/src/media.rs) starts its trusted sibling `tn-source DIR list` once. A three-second deadline and an 8 KiB limit bound the JSON array of one to nine descriptions. Each gives a label, duration in seconds, segment length in seconds, expiry in Unix seconds, a 64-digit hexadecimal revision and the fixed profile name. The host passes only the display rows with opaque references to the guest. Keep both the installation and directory under local control.

After approval and device checks, the presenter runs `tn-source DIR play SLOT REVISION START` with an empty environment and reads a single stream from stdout. The slot is one-based. The start is the preceding segment boundary in whole seconds. The presenter discards any remaining prefix to the requested time. Each stream is limited to 64 MiB. Seeking closes the old stream. An error or missing block stops playback. This cache adapter has no paid delivery or remote retry.

The [cache-only example](../../../tests/fixtures/tn-source.rs) reads the public attachment and viewer pin from the root. Each numbered directory holds a signed edition, pass, private share and encrypted blocks. Playback uses the indexed writer’s output checkpoints in the same directory. They record delivery to a pipe and can run ahead of the viewer. Do not use them as watch history. The [offline test](../README.md#check-the-offline-screening) prepares a fresh isolated library for each run.

The separate [live exercise](../README.md#check-a-live-screening) uses `--screening-service DIR` and the trusted sibling `tn-screen`. Selection has a ten-second deadline. Slot zero identifies an approved live stream. The presenter starts the source only after device readiness. [Admission, disclosure and spending](../../../docs/decisions/0062-screening-approval.md) stay outside the decoder.
